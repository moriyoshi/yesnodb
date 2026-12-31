#![cfg(feature = "wal")]
//! Test the capability-selected WAL independently of the Redis adapter.
use object_store::{memory::InMemory, path::Path};
use std::{
    collections::HashMap,
    io,
    sync::{Arc, Mutex},
};
use yesno_blob::{
    Capabilities, CommitReceipt, Condition, Kv, Mutation, Transaction, TransactionOutcome,
};
use yesno_object::{wal::Change::*, Error, Repository};

#[derive(Default)]
struct Memory {
    data: HashMap<String, Vec<u8>>,
    commits: usize,
    fault: Option<(usize, bool)>,
    disabled: bool,
}
#[derive(Default)]
struct AtomicKv(Mutex<Memory>);

#[async_trait::async_trait]
impl Kv for AtomicKv {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            transactions: !self.0.lock().unwrap().disabled,
            ..Default::default()
        }
    }
    async fn get(&self, k: &str) -> io::Result<Option<Vec<u8>>> {
        Ok(self.0.lock().unwrap().data.get(k).cloned())
    }
    async fn compare_exchange(
        &self,
        k: &str,
        old: Option<Vec<u8>>,
        v: Vec<u8>,
    ) -> io::Result<bool> {
        let mut m = self.0.lock().unwrap();
        if m.data.get(k) != old.as_ref() {
            return Ok(false);
        }
        m.data.insert(k.to_string(), v);
        Ok(true)
    }
    async fn transact(&self, tx: Transaction) -> io::Result<TransactionOutcome> {
        tx.validate()?;
        let mut m = self.0.lock().unwrap();
        if !tx.conditions.iter().all(|cond| match cond {
            Condition::Missing(k) => !m.data.contains_key(k),
            Condition::Exists(k) => m.data.contains_key(k),
            Condition::LengthEquals(k, n) => m.data.get(k).is_some_and(|v| v.len() as u64 == *n),
            Condition::ValueEquals(k, v) => m.data.get(k) == Some(v),
        }) {
            return Ok(TransactionOutcome::Conflict);
        }
        m.commits += 1;
        let fault = m.fault.filter(|(n, _)| *n == m.commits);
        if let Some((_, false)) = fault {
            return Err(io::Error::other("before publication"));
        }
        for op in tx.mutations {
            match op {
                Mutation::Put(k, v) => {
                    m.data.insert(k, v);
                }
                Mutation::Delete(k) => {
                    m.data.remove(&k);
                }
                Mutation::Append(k, v) => m.data.entry(k).or_default().extend(v),
            }
        }
        Ok(TransactionOutcome::Applied(CommitReceipt::new(
            async move {
                if fault.is_some() {
                    Err(io::Error::other("durability unknown"))
                } else {
                    Ok(())
                }
            },
        )))
    }
}

#[tokio::test]
async fn one_transaction_per_commit_and_no_ack_on_failed_sync() {
    for op in ["commit", "offload", "before_base", "checkpoint"] {
        for after in [false, true] {
            let work = tempfile::tempdir().unwrap();
            let repo = Repository::new(Arc::new(InMemory::new()), Path::from("data"), "db".into());
            let kv = Arc::new(AtomicKv::default());
            let mut w = repo
                .create_writer(1, 4, kv.clone(), work.path())
                .await
                .unwrap();
            let batch = |n| (0..64).map(|k| Insert(k, n)).collect::<Vec<_>>();
            w.commit(&batch(1)).await.unwrap();
            {
                let mut m = kv.0.lock().unwrap();
                assert_eq!(m.commits, 1);
                assert_eq!(m.data.keys().filter(|k| k.starts_with("tail/")).count(), 4);
                m.fault = Some((if op == "checkpoint" { 3 } else { 2 }, after));
            }
            let result = match op {
                "commit" => w.commit(&batch(2)).await.map(|_| ()),
                "offload" => w.offload().await,
                _ => w.checkpoint_wal().await,
            };
            assert!(matches!(result, Err(Error::Unknown)));
            assert!(w.snapshot().is_err());
            let tails =
                kv.0.lock()
                    .unwrap()
                    .data
                    .keys()
                    .filter(|k| k.starts_with("tail/"))
                    .count();
            assert_eq!(
                tails,
                if after && matches!(op, "offload" | "checkpoint") {
                    0
                } else {
                    4
                }
            );
            let mut next = repo
                .recover_writer(2, kv.clone(), work.path())
                .await
                .unwrap();
            next.commit(&batch(3)).await.unwrap();
            drop(next);
            let third = repo.recover_writer(3, kv, work.path()).await.unwrap();
            let s = third.snapshot().unwrap();
            for k in 0..64 {
                assert!(s.contains(k, 1).unwrap() && s.contains(k, 3).unwrap());
                assert_eq!(s.contains(k, 2).unwrap(), after && op == "commit");
            }
        }
    }
}

#[tokio::test]
async fn unsupported_takeover_preserves_term_and_corrupt_tail_fails_closed() {
    let work = tempfile::tempdir().unwrap();
    let repo = Repository::new(Arc::new(InMemory::new()), Path::from("data"), "db".into());
    let kv = Arc::new(AtomicKv::default());
    let mut w = repo
        .create_writer(1, 1, kv.clone(), work.path())
        .await
        .unwrap();
    kv.0.lock().unwrap().disabled = true;
    assert!(repo
        .recover_writer(2, kv.clone(), work.path())
        .await
        .is_err());
    assert_eq!(repo.term().await.unwrap(), 1);
    kv.0.lock().unwrap().disabled = false;
    w.commit(&[Insert(1, 1)]).await.unwrap();
    kv.0.lock()
        .unwrap()
        .data
        .iter_mut()
        .find(|(k, _)| k.starts_with("tail/"))
        .unwrap()
        .1[0] ^= 1;
    assert!(matches!(
        repo.recover_writer(2, kv, work.path()).await,
        Err(Error::Blob(yesno_blob::Error::Corrupt))
    ));
}

#[tokio::test]
async fn large_transaction_spills_to_verified_objects() {
    let work = tempfile::tempdir().unwrap();
    let repo = Repository::new(Arc::new(InMemory::new()), Path::from("data"), "db".into());
    let kv = Arc::new(AtomicKv::default());
    let mut w = repo
        .create_writer(1, 1, kv.clone(), work.path())
        .await
        .unwrap();
    w.commit(&[Insert(8, 42)]).await.unwrap();
    let vals: Vec<_> = (0..40u64)
        .flat_map(|p| (0..5000).map(move |i| p * 65536 + i * 5))
        .collect();
    w.commit(&[Store(7, yesno_core::OrdSet::from_sorted_slice(&vals))])
        .await
        .unwrap();
    assert!(!kv
        .0
        .lock()
        .unwrap()
        .data
        .keys()
        .any(|k| k.starts_with("tail/")));
    let next = repo.recover_writer(2, kv, work.path()).await.unwrap();
    let snapshot = next.snapshot().unwrap();
    assert!(snapshot.contains(8, 42).unwrap());
    assert_eq!(snapshot.load(7).unwrap().iter().collect::<Vec<_>>(), vals);
}

#[tokio::test]
async fn trimmed_binary_tail_preserves_absolute_offsets() {
    use yesno_blob::KvLog;
    let kv = AtomicKv::default();
    let store = InMemory::new();
    let prefix = Path::from("wal-test");
    let mut log = KvLog::default();
    for (offset, chunk, floor) in [
        (0, b"abcdefgh".to_vec(), None),
        (8, vec![], Some(3)),
        (8, b"ijkl".to_vec(), None),
    ] {
        let mut tx = Transaction::default();
        if let Some(n) = floor {
            log.advance_floor(&mut tx, n).unwrap();
        } else {
            log.stage(&mut tx, &store, &prefix, offset, chunk, 64)
                .await
                .unwrap();
        }
        let TransactionOutcome::Applied(r) = kv.transact(tx).await.unwrap() else {
            panic!()
        };
        kv.sync(r).await.unwrap();
        log = serde_json::from_slice(&serde_json::to_vec(&log).unwrap()).unwrap();
        let mut restored = vec![];
        log.restore(&kv, &store, &prefix, &mut restored)
            .await
            .unwrap();
        let range = log.bounds();
        assert_eq!(
            restored,
            &b"abcdefghijkl"[range.start as usize..range.end as usize]
        );
    }
    assert_eq!(log.bounds(), 3..12);
}
