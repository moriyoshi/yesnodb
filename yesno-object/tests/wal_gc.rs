#![cfg(feature = "wal")]
//! Sweep retired recovery objects and recover from only what is left.
use futures::TryStreamExt;
use object_store::{memory::InMemory, path::Path, ObjectStore, ObjectStoreExt};
use std::{
    collections::BTreeSet,
    path::Path as LocalPath,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
use tokio::sync::Notify;
use yesno_blob::{
    Capabilities, CommitReceipt, Condition, FileKv, Kv, Mutation, Transaction, TransactionOutcome,
};
use yesno_object::{
    wal::{Change::*, RemoteDb},
    Error, Repository, Result,
};

/// A transactional KV that can stop after installing a root.
#[derive(Default)]
struct AtomicKv {
    data: Mutex<std::collections::HashMap<String, Vec<u8>>>,
    pause: AtomicBool,
    entered: Notify,
    release: Notify,
}
#[async_trait::async_trait]
impl Kv for AtomicKv {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            transactions: true,
            ..Default::default()
        }
    }
    async fn get(&self, k: &str) -> std::io::Result<Option<Vec<u8>>> {
        Ok(self.data.lock().unwrap().get(k).cloned())
    }
    async fn compare_exchange(
        &self,
        k: &str,
        old: Option<Vec<u8>>,
        v: Vec<u8>,
    ) -> std::io::Result<bool> {
        let mut m = self.data.lock().unwrap();
        if m.get(k) != old.as_ref() {
            return Ok(false);
        }
        m.insert(k.into(), v);
        Ok(true)
    }
    async fn transact(&self, tx: Transaction) -> std::io::Result<TransactionOutcome> {
        tx.validate()?;
        {
            let mut m = self.data.lock().unwrap();
            if !tx.conditions.iter().all(|c| match c {
                Condition::Missing(k) => !m.contains_key(k),
                Condition::Exists(k) => m.contains_key(k),
                Condition::LengthEquals(k, n) => m.get(k).is_some_and(|v| v.len() as u64 == *n),
                Condition::ValueEquals(k, v) => m.get(k) == Some(v),
            }) {
                return Ok(TransactionOutcome::Conflict);
            }
            for op in tx.mutations {
                match op {
                    Mutation::Put(k, v) => drop(m.insert(k, v)),
                    Mutation::Delete(k) => drop(m.remove(&k)),
                    Mutation::Append(k, v) => m.entry(k).or_default().extend(v),
                }
            }
        }
        if self.pause.swap(false, Ordering::SeqCst) {
            self.entered.notify_one();
            self.release.notified().await;
        }
        Ok(TransactionOutcome::Applied(CommitReceipt::durable()))
    }
}

struct Setup {
    store: Arc<InMemory>,
    repo: Repository,
    kv: Option<Arc<dyn Kv>>,
    work: tempfile::TempDir,
}
impl Setup {
    fn new(mode: &str) -> Self {
        let store = Arc::new(InMemory::new());
        let work = tempfile::tempdir().unwrap();
        Self {
            repo: Repository::new(store.clone(), Path::from("data"), "db".into()),
            store,
            kv: match mode {
                "direct" => None,
                "transactional" => Some(Arc::new(AtomicKv::default())),
                _ => {
                    let dir = work.path().join("kv");
                    std::fs::create_dir(&dir).unwrap();
                    Some(Arc::new(FileKv::new(dir)))
                }
            },
            work,
        }
    }
    fn dir(&self) -> &LocalPath {
        self.work.path()
    }
    async fn create(&self) -> RemoteDb {
        match &self.kv {
            None => self.repo.create_object_writer(1, 4, self.dir()).await,
            Some(kv) => self.repo.create_writer(1, 4, kv.clone(), self.dir()).await,
        }
        .unwrap()
    }
    async fn recover(&self, term: u32) -> Result<RemoteDb> {
        match &self.kv {
            None => self.repo.recover_object_writer(term, self.dir()).await,
            Some(kv) => self.repo.recover_writer(term, kv.clone(), self.dir()).await,
        }
    }
    async fn objects(&self) -> BTreeSet<Path> {
        let mut found = BTreeSet::new();
        for name in [
            "wal-base-v1",
            "wal-direct-v1",
            "wal-tail-v1",
            "wal-segment-v1",
        ] {
            let prefix = Path::from(format!("data/{name}"));
            let items: Vec<_> = self.store.list(Some(&prefix)).try_collect().await.unwrap();
            found.extend(items.into_iter().map(|m| m.location));
        }
        found
    }
}
fn batch(n: u64) -> Vec<yesno_object::wal::Change> {
    (0..64).map(|k| Insert(k, n)).collect()
}
fn verify(db: &RemoteDb, expected: &[u64]) {
    let s = db.snapshot().unwrap();
    for k in 0..64 {
        assert_eq!(s.load(k).unwrap().iter().collect::<Vec<_>>(), expected);
    }
}

/// Run the modes as separate tests so that they execute in parallel.
#[tokio::test]
async fn direct_recovers_after_reclaiming_retired_objects() {
    recovers_after_reclaim("direct").await;
}
#[tokio::test]
async fn transactional_recovers_after_reclaiming_retired_objects() {
    recovers_after_reclaim("transactional").await;
}
#[tokio::test]
async fn single_key_recovers_after_reclaiming_retired_objects() {
    recovers_after_reclaim("single-key").await;
}

async fn recovers_after_reclaim(mode: &str) {
    let t = Setup::new(mode);
    let mut w = t.create().await;
    assert_eq!(w.mark_wal().await.unwrap().candidates(), 0, "{mode}");
    for n in 1..=3 {
        w.commit(&batch(n)).await.unwrap();
        w.offload().await.unwrap();
        w.checkpoint_wal().await.unwrap();
    }
    // Live segments beyond the last base must survive as well.
    w.commit(&batch(4)).await.unwrap();
    w.offload().await.unwrap();
    // Neither an abandoned upload nor a foreign name may confuse the pass.
    let orphan = Path::from(format!("data/wal-base-v1/{}", uuid::Uuid::new_v4()));
    let foreign = Path::from("data/wal-base-v1/notes");
    for path in [&orphan, &foreign] {
        t.store.put(path, "x".into()).await.unwrap();
    }
    w.publish().await.unwrap();
    let before = t.objects().await;
    let sweep = w.mark_wal().await.unwrap();
    // Commits, another base and takeover may all precede deletion.
    w.commit(&batch(5)).await.unwrap();
    w.checkpoint_wal().await.unwrap();
    let mut w = t.recover(2).await.unwrap();
    assert_eq!(sweep.reclaim().await.unwrap(), sweep.candidates());
    assert_eq!(sweep.reclaim().await.unwrap(), sweep.candidates());
    let after = t.objects().await;
    assert!(!after.contains(&orphan) && after.contains(&foreign));
    assert_eq!(before.difference(&after).count(), sweep.candidates());
    assert!(sweep.candidates() > 1);
    w.commit(&batch(6)).await.unwrap();
    // A second pass drops the base retired after the first listing. Only
    // the live set and the foreign object remain, so nothing leaks.
    let second = w.mark_wal().await.unwrap();
    assert!(second.candidates() > 0);
    second.reclaim().await.unwrap();
    assert_eq!(w.mark_wal().await.unwrap().candidates(), 0);
    drop(w);
    verify(&t.recover(3).await.unwrap(), &[1, 2, 3, 4, 5, 6]);
    let reader = t.repo.reader().await.unwrap().snapshot();
    assert_eq!(reader.load(63).await.unwrap().len(), 4);
    // Negative control. Every object that was kept is really needed.
    let mut term = 4;
    for path in t.objects().await {
        if path == foreign {
            continue;
        }
        let bytes = t.store.get(&path).await.unwrap().bytes().await.unwrap();
        t.store.delete(&path).await.unwrap();
        assert!(t.recover(term).await.is_err(), "{mode} {path}");
        t.store.put(&path, bytes.into()).await.unwrap();
        term += 1;
    }
}

#[tokio::test]
async fn stale_writer_cannot_mark_and_a_paused_mark_spares_the_successor() {
    let mut t = Setup::new("transactional");
    let kv = Arc::new(AtomicKv::default());
    t.kv = Some(kv.clone());
    let mut old = t.create().await;
    old.commit(&batch(1)).await.unwrap();
    old.checkpoint_wal().await.unwrap();
    old.commit(&batch(2)).await.unwrap();
    old.checkpoint_wal().await.unwrap();
    // Pause just after the ownership check. A successor now takes over and
    // replaces everything. The old plan must not name any of its objects.
    kv.pause.store(true, Ordering::SeqCst);
    let mut marking = Box::pin(old.mark_wal());
    tokio::select! {
        _ = &mut marking => panic!("mark finished without the ownership check"),
        _ = kv.entered.notified() => {}
    }
    let mut next = t.recover(2).await.unwrap();
    next.commit(&batch(3)).await.unwrap();
    next.checkpoint_wal().await.unwrap();
    next.commit(&batch(4)).await.unwrap();
    next.offload().await.unwrap();
    kv.release.notify_one();
    let sweep = marking.await.unwrap();
    assert!(sweep.candidates() > 0);
    sweep.reclaim().await.unwrap();
    let live = t.objects().await;
    // A complete pass by the fenced writer sees live objects missing from
    // its own root, and must be refused.
    assert!(matches!(old.mark_wal().await, Err(Error::Stale)));
    assert_eq!(t.objects().await, live);
    drop(next);
    verify(&t.recover(3).await.unwrap(), &[1, 2, 3, 4]);
}

#[tokio::test]
async fn damaged_base_directory_stops_the_pass_without_stopping_the_writer() {
    let t = Setup::new("direct");
    let mut w = t.create().await;
    w.commit(&batch(1)).await.unwrap();
    w.checkpoint_wal().await.unwrap();
    for path in t.objects().await {
        t.store.put(&path, "damaged".into()).await.unwrap();
    }
    assert!(matches!(w.mark_wal().await, Err(Error::Invalid)));
    // A new base from the healthy local copy repairs recovery and the sweep.
    w.commit(&batch(2)).await.unwrap();
    w.checkpoint_wal().await.unwrap();
    w.mark_wal().await.unwrap().reclaim().await.unwrap();
    drop(w);
    verify(&t.recover(2).await.unwrap(), &[1, 2]);
}

#[tokio::test]
async fn grouped_mark_runs_between_concurrent_commits_and_checkpoints() {
    let t = Setup::new("direct");
    let g = t.create().await.grouped(Default::default()).unwrap();
    for n in 1..=8 {
        let (a, b, c, d) = tokio::join!(
            g.commit(batch(n)),
            g.mark_wal(),
            g.checkpoint_wal(),
            g.mark_wal()
        );
        a.unwrap();
        c.unwrap();
        b.unwrap().reclaim().await.unwrap();
        d.unwrap().reclaim().await.unwrap();
    }
    g.mark_wal().await.unwrap().reclaim().await.unwrap();
    // One base with one directory and its slabs per shard. No growth.
    let kept = t.objects().await.len();
    g.checkpoint_wal().await.unwrap();
    g.mark_wal().await.unwrap().reclaim().await.unwrap();
    assert_eq!(t.objects().await.len(), kept);
    drop(g.shutdown().await.unwrap());
    assert!(matches!(*g.mark_wal().await.err().unwrap(), Error::Closed));
    verify(&t.recover(2).await.unwrap(), &(1..=8).collect::<Vec<_>>());
}

/// Bytes per object of the native bases.
async fn slabs(t: &Setup) -> std::collections::BTreeMap<Path, u64> {
    let prefix = Path::from("data/wal-base-v1");
    let items: Vec<_> = t.store.list(Some(&prefix)).try_collect().await.unwrap();
    items.into_iter().map(|m| (m.location, m.size)).collect()
}
/// Allocated bytes of the shard files, whatever their length.
fn allocated(dir: &LocalPath) -> u64 {
    use std::os::unix::fs::MetadataExt;
    let entries = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
    entries
        .map(|p| match p.extension() {
            _ if p.is_dir() => allocated(&p),
            Some(x) if x == "yno" => p.metadata().unwrap().blocks() * 512,
            _ => 0,
        })
        .sum()
}
/// Bitmap containers of 8 KiB each, so that 250 keys fill several slabs.
fn bulk(keys: std::ops::Range<u64>) -> Vec<yesno_object::wal::Change> {
    keys.map(|k| {
        let values = (0..8 * 65536).step_by(3).map(|v| v + k % 3);
        Store(k, yesno_core::OrdSet::from_iter_unsorted(values))
    })
    .collect()
}

#[tokio::test]
async fn bases_share_unchanged_slabs_and_leave_out_punched_ones() {
    let t = Setup::new("direct");
    // One shard gives many slabs from little data.
    let mut w = t.repo.create_object_writer(1, 1, t.dir()).await.unwrap();
    for lo in (0..250).step_by(50) {
        w.commit(&bulk(lo..lo + 50)).await.unwrap();
    }
    w.checkpoint_wal().await.unwrap();
    let first = slabs(&t).await;
    let full: u64 = first.values().sum();
    assert!(full > 12 << 20);
    // One change rewrites a small part, and a sweep must keep what is shared.
    w.commit(&[Insert(249, 1 << 40)]).await.unwrap();
    w.checkpoint_wal().await.unwrap();
    let second = slabs(&t).await;
    let added = second.iter().filter(|(p, _)| !first.contains_key(p));
    assert!(added.map(|(_, n)| n).sum::<u64>() < full / 3);
    // Marked before the next base exists, deleted after it.
    let sweep = w.mark_wal().await.unwrap();
    assert!(sweep.candidates() > 0);
    w.checkpoint_wal().await.unwrap();
    sweep.reclaim().await.unwrap();
    let mut w = t.recover(2).await.unwrap();
    assert_eq!(w.snapshot().unwrap().keys().unwrap().len(), 250);

    // Emptied slabs are punched after a few checkpoints, and leave the image.
    w.commit(&(20..250).map(Delete).collect::<Vec<_>>())
        .await
        .unwrap();
    for n in 0..5 {
        w.checkpoint_wal().await.unwrap();
        w.commit(&[Insert(0, (1 << 41) + n)]).await.unwrap();
    }
    w.checkpoint_wal().await.unwrap();
    w.mark_wal().await.unwrap().reclaim().await.unwrap();
    let small: u64 = slabs(&t).await.values().sum();
    assert!(small < full / 3, "{small} of {full}");
    let expected = w.snapshot().unwrap();
    // Restoration leaves the holes unallocated and loses no content.
    let fresh = tempfile::tempdir().unwrap();
    let mut next = t.repo.recover_object_writer(3, fresh.path()).await.unwrap();
    assert!(allocated(fresh.path()) < full / 3);
    // The restored file is usable for writing into the holes again.
    next.commit(&bulk(1000..1100)).await.unwrap();
    next.checkpoint_wal().await.unwrap();
    next.mark_wal().await.unwrap().reclaim().await.unwrap();
    drop(next);
    let last = t.recover(4).await.unwrap().snapshot().unwrap();
    let keys: Vec<_> = (0..20).chain(1000..1100).collect();
    assert_eq!(last.keys().unwrap(), keys);
    for k in 0..20 {
        assert_eq!(last.load(k).unwrap(), expected.load(k).unwrap());
    }
    for k in 1000..1100 {
        assert_eq!(last.cardinality(k).unwrap(), (8u64 * 65536).div_ceil(3));
    }
}

#[tokio::test]
async fn next_base_replaces_deleted_and_truncated_slabs() {
    let t = Setup::new("direct");
    let mut w = t.create().await;
    w.commit(&batch(1)).await.unwrap();
    w.checkpoint_wal().await.unwrap();
    // Directories start with a brace. Leave them intact, so that the new base
    // sees matching digests and has to notice the objects themselves.
    let mut damaged = 0;
    for path in slabs(&t).await.into_keys() {
        let bytes = t.store.get(&path).await.unwrap().bytes().await.unwrap();
        if bytes[0] == b'{' {
            continue;
        }
        damaged += 1;
        if damaged % 2 == 0 {
            t.store.delete(&path).await.unwrap();
        } else {
            t.store.put(&path, bytes.slice(1..).into()).await.unwrap();
        }
    }
    assert!(damaged >= 8);
    w.checkpoint_wal().await.unwrap();
    drop(w);
    verify(&t.recover(2).await.unwrap(), &[1]);
}

/// Records in the file KV, without its lock files.
fn records(t: &Setup) -> usize {
    std::fs::read_dir(t.dir().join("kv"))
        .unwrap()
        .filter(|e| e.as_ref().unwrap().path().extension().is_none())
        .count()
}

#[tokio::test]
async fn single_key_takeovers_leave_no_streams_behind() {
    let t = Setup::new("single-key");
    // Another database with the same contents in the same bucket and KV.
    let other = Repository::new(t.store.clone(), Path::from("other"), "other".into());
    let kv = t.kv.clone().unwrap();
    let mut twin = other
        .create_writer(1, 4, kv.clone(), t.dir())
        .await
        .unwrap();
    let mut w = t.create().await;
    for db in [&mut twin, &mut w] {
        db.commit(&batch(1)).await.unwrap();
        db.offload().await.unwrap();
    }
    drop(twin);
    // One root and four streams for each database.
    assert_eq!(records(&t), 10);
    let mut w = t.recover(2).await.unwrap();
    assert_eq!(records(&t), 14);
    let early = w.mark_wal().await.unwrap();
    assert_eq!(early.candidates(), 4);
    w.commit(&batch(2)).await.unwrap();
    w.offload().await.unwrap();

    // Stop a takeover halfway. It has made some of the streams it announced.
    let last = t.objects().await.pop_last().unwrap();
    let bytes = t.store.get(&last).await.unwrap().bytes().await.unwrap();
    t.store.delete(&last).await.unwrap();
    assert!(t.recover(3).await.is_err());
    t.store.put(&last, bytes.into()).await.unwrap();
    assert!(records(&t) > 14);
    // The old plan stays valid for the successor and never names its streams.
    let mut w = t.recover(4).await.unwrap();
    assert_eq!(early.reclaim().await.unwrap(), 4);
    let sweep = w.mark_wal().await.unwrap();
    sweep.reclaim().await.unwrap();
    assert_eq!(records(&t), 10);
    assert_eq!(w.mark_wal().await.unwrap().candidates(), 0);
    w.commit(&batch(3)).await.unwrap();
    w.checkpoint_wal().await.unwrap();
    w.mark_wal().await.unwrap().reclaim().await.unwrap();
    drop(w);
    verify(&t.recover(5).await.unwrap(), &[1, 2, 3]);
    verify(&other.recover_writer(2, kv, t.dir()).await.unwrap(), &[1]);
}

/// Holds back one stream update after its caller has seen an error.
struct Late {
    kv: FileKv,
    armed: AtomicBool,
    #[allow(clippy::type_complexity)]
    held: Mutex<Option<(String, Option<Vec<u8>>, Vec<u8>)>>,
}
#[async_trait::async_trait]
impl Kv for Late {
    async fn get(&self, k: &str) -> std::io::Result<Option<Vec<u8>>> {
        self.kv.get(k).await
    }
    async fn delete(&self, k: &str) -> std::io::Result<()> {
        self.kv.delete(k).await
    }
    async fn compare_exchange(
        &self,
        k: &str,
        old: Option<Vec<u8>>,
        v: Vec<u8>,
    ) -> std::io::Result<bool> {
        if k.starts_with("blob/") && self.armed.swap(false, Ordering::SeqCst) {
            *self.held.lock().unwrap() = Some((k.into(), old, v));
            return Err(std::io::Error::other("no reply yet"));
        }
        self.kv.compare_exchange(k, old, v).await
    }
}

#[tokio::test]
async fn late_offload_cannot_revive_a_marked_segment() {
    let mut t = Setup::new("single-key");
    let kv = Arc::new(Late {
        kv: FileKv::new(t.dir().join("kv")),
        armed: false.into(),
        held: Default::default(),
    });
    t.kv = Some(kv.clone());
    let mut w = t.create().await;
    w.commit(&batch(1)).await.unwrap();
    kv.armed.store(true, Ordering::SeqCst);
    assert!(w.offload().await.is_err());
    let sweep = w.mark_wal().await.unwrap();
    assert_eq!(sweep.candidates(), 1);
    let (key, old, new) = kv.held.lock().unwrap().take().unwrap();
    assert!(!kv.kv.compare_exchange(&key, old, new).await.unwrap());
    sweep.reclaim().await.unwrap();
    w.offload().await.unwrap();
    drop(w);
    verify(&t.recover(2).await.unwrap(), &[1]);
}
