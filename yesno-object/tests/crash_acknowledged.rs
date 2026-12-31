#![cfg(feature = "wal")]
//! Take over while a group is paused on either side of its one commit point.
use object_store::{memory::InMemory, path::Path};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use tokio::sync::Notify;
use yesno_blob::{Kv, ObjectKv};
use yesno_object::{
    wal::{Change::*, GroupOptions},
    Error, Repository,
};

struct Gate {
    kv: ObjectKv,
    roots: AtomicUsize,
    pause: AtomicUsize,
    entered: Notify,
    release: Notify,
}
#[async_trait::async_trait]
impl Kv for Gate {
    async fn get(&self, key: &str) -> std::io::Result<Option<Vec<u8>>> {
        self.kv.get(key).await
    }
    async fn compare_exchange(
        &self,
        key: &str,
        old: Option<Vec<u8>>,
        next: Vec<u8>,
    ) -> std::io::Result<bool> {
        let pause = if key.starts_with("wal-root/") {
            self.roots.fetch_add(1, Ordering::SeqCst);
            self.pause.swap(0, Ordering::SeqCst)
        } else {
            0
        };
        if pause == 1 {
            self.entered.notify_one();
            self.release.notified().await;
            return Err(std::io::Error::other("before CAS"));
        }
        let ok = self.kv.compare_exchange(key, old, next).await?;
        if pause == 2 {
            self.entered.notify_one();
            self.release.notified().await;
            return Err(std::io::Error::other("after CAS"));
        }
        Ok(ok)
    }
}
fn setup() -> (Repository, Arc<Gate>, tempfile::TempDir) {
    let store = Arc::new(InMemory::new());
    let repo = Repository::new(store.clone(), Path::from("data"), "db".into());
    let gate = Arc::new(Gate {
        kv: ObjectKv::new(store, Path::from("kv")),
        roots: 0.into(),
        pause: 0.into(),
        entered: Notify::new(),
        release: Notify::new(),
    });
    (repo, gate, tempfile::tempdir().unwrap())
}

#[tokio::test(start_paused = true)]
async fn no_ack_before_root_and_takeover_observes_whole_groups() {
    for side in [1, 2] {
        let (repo, gate, work) = setup();
        let writer = repo
            .create_writer(1, 4, gate.clone(), work.path())
            .await
            .unwrap();
        let g = writer
            .grouped(GroupOptions {
                max_requests: 2,
                queue_capacity: 1,
                ..Default::default()
            })
            .unwrap();
        let batch = |n| (0..64).map(|k| Insert(k, n)).collect();
        let (a, b) = tokio::join!(biased; g.commit(batch(1)),g.commit(batch(2)));
        assert_eq!((a.unwrap(), b.unwrap()), (1, 1));
        assert_eq!(gate.roots.load(Ordering::SeqCst), 2);
        gate.pause.store(side, Ordering::SeqCst);
        let mut active =
            std::pin::pin!(async { tokio::join!(biased; g.commit(batch(3)),g.commit(batch(4))) });
        tokio::select! {
            _ = &mut active => panic!("early acknowledgment"),
            _ = gate.entered.notified() => {}
        }
        let mut queued = std::pin::pin!(g.commit(batch(5)));
        assert!(futures::poll!(&mut queued).is_pending());
        let mut blocked = std::pin::pin!(g.flush());
        assert!(futures::poll!(&mut blocked).is_pending());
        let next = repo
            .recover_writer(2, gate.clone(), work.path())
            .await
            .unwrap();
        let s = next.snapshot().unwrap();
        for k in 0..64 {
            for n in 1..=5 {
                assert_eq!(s.contains(k, n).unwrap(), n <= 2 || (side == 2 && n <= 4));
            }
        }
        gate.release.notify_one();
        let (a, b) = active.await;
        assert!(Arc::ptr_eq(&a.unwrap_err(), &b.unwrap_err()));
        assert!(matches!(&*queued.await.unwrap_err(), Error::Closed));
        assert!(matches!(&*blocked.await.unwrap_err(), Error::Closed));
    }
}

#[tokio::test(start_paused = true)]
async fn deadline_bytes_cancellation_and_barriers() {
    use tokio::time::{Duration, Instant};
    let (repo, gate, work) = setup();
    let writer = repo
        .create_writer(1, 2, gate.clone(), work.path())
        .await
        .unwrap();
    let g = writer
        .grouped(GroupOptions {
            max_bytes: 34,
            ..Default::default()
        })
        .unwrap();
    let start = Instant::now();
    assert!(g.commit(vec![Remove(0, u64::MAX)]).await.is_err());
    assert_eq!(g.commit(vec![Insert(1, 1)]).await.unwrap(), 1);
    assert_eq!(start.elapsed(), Duration::from_millis(5));
    let start = Instant::now();
    let (a, b) = tokio::join!(biased;g.commit(vec![Remove(1,1)]),g.commit(vec![Insert(1,1)]));
    assert_eq!((a.unwrap(), b.unwrap()), (2, 2));
    assert_eq!(start.elapsed(), Duration::ZERO);
    {
        let mut cancelled = std::pin::pin!(g.commit(vec![Delete(1)]));
        assert!(futures::poll!(&mut cancelled).is_pending());
    }
    let (a, f, b, p) = tokio::join!(biased;
        g.commit(vec![Insert(1,2)]),g.flush(),g.commit(vec![Insert(1,3)]),g.publish());
    assert_eq!(
        (a.unwrap(), f.unwrap(), b.unwrap(), p.unwrap().version),
        (3, 3, 4, 4)
    );
    assert_eq!(start.elapsed(), Duration::ZERO);
    let s = g.snapshot().await.unwrap();
    assert!(!s.contains(1, 1).unwrap());
    assert!(s.contains(1, 2).unwrap() && s.contains(1, 3).unwrap());
    g.checkpoint_wal().await.unwrap();
    let (last, stop) = tokio::join!(biased;g.commit(vec![Insert(1,4)]),g.shutdown());
    assert_eq!(last.unwrap(), 5);
    drop(stop.unwrap());
    assert!(g.flush().await.is_err());
    let db = repo.recover_writer(2, gate, work.path()).await.unwrap();
    assert_eq!(db.snapshot().unwrap().cardinality(1).unwrap(), 3);
}

#[tokio::test(start_paused = true)]
async fn byte_budget_releases_cancelled_waiters_and_drains_in_order() {
    let (repo, gate, work) = setup();
    let g = repo
        .create_writer(1, 1, gate.clone(), work.path())
        .await
        .unwrap()
        .grouped(GroupOptions {
            queue_bytes: 17,
            queue_capacity: 4,
            max_requests: 1,
            ..Default::default()
        })
        .unwrap();
    gate.pause.store(2, Ordering::SeqCst);
    let mut active = std::pin::pin!(g.commit(vec![Insert(1, 1)]));
    tokio::select! {_=&mut active=>panic!("early ack"),_=gate.entered.notified()=>{}}
    let mut admitted = std::pin::pin!(g.commit(vec![Insert(1, 2)]));
    assert!(futures::poll!(&mut admitted).is_pending());
    {
        let mut waiting = std::pin::pin!(g.commit(vec![Insert(1, 3)]));
        assert!(futures::poll!(&mut waiting).is_pending());
    }
    gate.release.notify_one();
    assert_eq!(active.await.unwrap(), 1);
    assert_eq!(admitted.await.unwrap(), 2);
    assert_eq!(g.commit(vec![Insert(1, 4)]).await.unwrap(), 3);
    assert!(!g.snapshot().await.unwrap().contains(1, 3).unwrap());
}

#[tokio::test(start_paused = true)]
async fn direct_groups_recover_checkpoint_and_fence_stale_uploads() {
    use futures::TryStreamExt;
    use object_store::{ObjectStore, ObjectStoreExt};
    let store = Arc::new(InMemory::new());
    let repo = Repository::new(store.clone(), Path::from("data"), "id".into());
    let work = tempfile::tempdir().unwrap();
    let g = repo
        .create_object_writer(1, 4, work.path())
        .await
        .unwrap()
        .grouped(Default::default())
        .unwrap();
    let batch = |n| (0..64).map(|k| Insert(k, n)).collect();
    let (a, b) = tokio::join!(g.commit(batch(1)), g.commit(batch(2)));
    assert_eq!((a.unwrap(), b.unwrap()), (1, 1));
    let prefix = Path::from("data/wal-direct-v1");
    let initial = store
        .list(Some(&prefix))
        .try_collect::<Vec<_>>()
        .await
        .unwrap();
    assert_eq!(initial.len(), 4);
    assert_eq!(
        store
            .list(Some(&Path::from("wal/control-v1")))
            .try_collect::<Vec<_>>()
            .await
            .unwrap()
            .len(),
        1
    );
    let other = Arc::new(ObjectKv::new(store.clone(), Path::from("wal/control-v1")));
    assert!(repo.recover_writer(2, other, work.path()).await.is_err());
    assert_eq!(repo.term().await.unwrap(), 1);
    let next = repo
        .recover_object_writer(2, work.path())
        .await
        .unwrap()
        .grouped(Default::default())
        .unwrap();
    assert!(g.commit(batch(3)).await.is_err());
    next.checkpoint_wal().await.unwrap();
    for meta in initial {
        store.delete(&meta.location).await.unwrap();
    }
    next.commit(batch(4)).await.unwrap();
    drop(next.shutdown().await.unwrap());
    let db = repo.recover_object_writer(3, work.path()).await.unwrap();
    let snapshot = db.snapshot().unwrap();
    for k in 0..64 {
        for n in 1..=4 {
            assert_eq!(snapshot.contains(k, n).unwrap(), n != 3);
        }
    }
}
