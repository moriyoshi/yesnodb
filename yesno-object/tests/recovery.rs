#![cfg(feature = "wal")]
use object_store::{memory::InMemory, path::Path};
use std::sync::Arc;
use yesno_blob::FileKv;
use yesno_object::{wal::Change::*, Repository};

#[tokio::test]
async fn writer_loss_and_takeover_preserve_all_shards() {
    let work = tempfile::tempdir().unwrap();
    let kvdir = tempfile::tempdir().unwrap();
    let kv = || Arc::new(FileKv::new(kvdir.path()));
    let repo = Repository::new(Arc::new(InMemory::new()), Path::from("test"), "db".into());
    let mut a = repo.create_writer(1, 4, kv(), work.path()).await.unwrap();
    let changes: Vec<_> = (0..128).map(|k| Insert(k, k + 1)).collect();
    a.commit(&changes).await.unwrap();
    a.publish().await.unwrap();
    a.offload().await.unwrap();
    let version = a.commit(&[Remove(0, 1), Insert(10, 42)]).await.unwrap();
    drop(a);
    let mut b = repo.recover_writer(2, kv(), work.path()).await.unwrap();
    let s = b.snapshot().unwrap();
    assert_eq!(s.version(), version);
    for k in 0..128 {
        assert_eq!(s.contains(k, k + 1).unwrap(), k != 0);
    }
    assert!(s.contains(10, 42).unwrap());
    assert!(!repo
        .reader()
        .await
        .unwrap()
        .snapshot()
        .contains(10, 42)
        .await
        .unwrap());
    b.commit(&[Delete(10)]).await.unwrap();
    let mut c = repo.recover_writer(3, kv(), work.path()).await.unwrap();
    assert!(b.commit(&[Insert(10, 1)]).await.is_err());
    assert!(b.snapshot().is_err());
    c.publish().await.unwrap();
    assert_eq!(repo.reader().await.unwrap().snapshot().cardinality(10), 0);
}

#[tokio::test]
async fn native_base_plus_new_wal_survives_reopen_and_another_commit() {
    let work = tempfile::tempdir().unwrap();
    let kvdir = tempfile::tempdir().unwrap();
    let kv = || Arc::new(FileKv::new(kvdir.path()));
    let repo = Repository::new(Arc::new(InMemory::new()), Path::from("base"), "base".into());
    let mut a = repo.create_writer(1, 2, kv(), work.path()).await.unwrap();
    assert!(a.commit(&[Insert(1, u64::MAX)]).await.is_err());
    a.commit(&(0..6000).map(|i| Insert(7, i * 5)).collect::<Vec<_>>())
        .await
        .unwrap();
    a.checkpoint_wal().await.unwrap();
    a.commit(&[Remove(7, 5), Insert(8, 99)]).await.unwrap();
    drop(a);
    let mut b = repo.recover_writer(2, kv(), work.path()).await.unwrap();
    let s = b.snapshot().unwrap();
    assert_eq!(s.cardinality(7).unwrap(), 5999);
    assert!(!s.contains(7, 5).unwrap());
    assert!(s.contains(8, 99).unwrap());
    drop(s);
    b.commit(&[Insert(7, 5)]).await.unwrap();
    b.checkpoint_wal().await.unwrap();
    drop(b);
    let c = repo.recover_writer(3, kv(), work.path()).await.unwrap();
    assert_eq!(c.snapshot().unwrap().cardinality(7).unwrap(), 6000);
}

struct Fault {
    kv: FileKv,
    failure: std::sync::atomic::AtomicU8,
}
#[async_trait::async_trait]
impl yesno_blob::Kv for Fault {
    async fn get(&self, key: &str) -> std::io::Result<Option<Vec<u8>>> {
        self.kv.get(key).await
    }
    async fn compare_exchange(
        &self,
        key: &str,
        old: Option<Vec<u8>>,
        next: Vec<u8>,
    ) -> std::io::Result<bool> {
        use std::sync::atomic::Ordering;
        let fault = if key.starts_with("wal-root/") {
            self.failure.swap(0, Ordering::SeqCst)
        } else {
            0
        };
        if fault == 1 {
            return Err(std::io::Error::other("crash before commit point"));
        }
        let ok = self.kv.compare_exchange(key, old, next).await?;
        if fault == 2 {
            return Err(std::io::Error::other("reply lost"));
        }
        Ok(ok)
    }
}

#[tokio::test]
async fn unacknowledged_suffix_is_cut_and_lost_reply_is_resolved() {
    use std::sync::atomic::{AtomicU8, Ordering};
    let work = tempfile::tempdir().unwrap();
    let kv = Arc::new(Fault {
        kv: FileKv::new(work.path()),
        failure: AtomicU8::new(0),
    });
    let store = Arc::new(InMemory::new());
    let repo = Repository::new(store.clone(), Path::from("correct"), "id".into());
    let mut w = repo
        .create_writer(1, 4, kv.clone(), work.path())
        .await
        .unwrap();
    let wrong = Repository::new(store, Path::from("wrong"), "id".into());
    assert!(wrong
        .recover_writer(2, kv.clone(), work.path())
        .await
        .is_err());
    kv.failure.store(2, Ordering::SeqCst);
    w.commit(&(0..64).map(|i| Insert(i, 1)).collect::<Vec<_>>())
        .await
        .unwrap();
    let delayed = w.prepare_publication().unwrap();
    kv.failure.store(1, Ordering::SeqCst);
    assert!(w
        .commit(&(0..64).map(|i| Insert(i, 2)).collect::<Vec<_>>())
        .await
        .is_err());
    assert!(w.snapshot().is_err());
    delayed.await.unwrap();
    drop(w);
    let mut next = repo.recover_writer(2, kv, work.path()).await.unwrap();
    next.commit(&[Insert(0, 3)]).await.unwrap();
    let snap = next.snapshot().unwrap();
    for i in 0..64 {
        assert!(snap.contains(i, 1).unwrap());
        assert!(!snap.contains(i, 2).unwrap());
    }
}
