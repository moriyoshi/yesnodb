//! State machine oracle and failures at the KV/object handoff.
use async_trait::async_trait;
use futures::{stream::BoxStream, TryStreamExt};
use object_store::{
    memory::InMemory, path::Path, CopyOptions, GetOptions, GetResult, ListResult, MultipartUpload,
    ObjectMeta, ObjectStore, ObjectStoreExt, PutMultipartOptions, PutOptions, PutPayload,
    PutResult,
};
use std::{
    collections::HashMap,
    io,
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc, Mutex,
    },
};
use yesno_blob::{Blob, Error, FileKv, Kv};
use yesno_core::wal::{RecType, Record, Scanner};

#[derive(Default)]
struct Memory {
    data: Mutex<HashMap<String, Vec<u8>>>,
    fail: AtomicU8,
}
#[async_trait]
impl Kv for Memory {
    async fn get(&self, key: &str) -> io::Result<Option<Vec<u8>>> {
        Ok(self.data.lock().unwrap().get(key).cloned())
    }
    async fn compare_exchange(
        &self,
        key: &str,
        expected: Option<Vec<u8>>,
        next: Vec<u8>,
    ) -> io::Result<bool> {
        let fault = self.fail.swap(0, Ordering::SeqCst);
        if fault == 3 {
            // Let a second writer take over between immutable PUT and publication.
            tokio::task::yield_now().await;
        }
        let mut data = self.data.lock().unwrap();
        if data.get(key) != expected.as_ref() {
            return Ok(false);
        }
        if fault == 1 {
            return Err(io::Error::other("before publish"));
        }
        data.insert(key.to_owned(), next);
        if fault == 2 {
            return Err(io::Error::other("lost response"));
        }
        Ok(true)
    }
}

fn segments() -> Path {
    Path::from("db/segments")
}

/// Stores something else than it was given, without reporting an error.
#[derive(Debug)]
struct Damaging(InMemory);
impl std::fmt::Display for Damaging {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("damaging")
    }
}
#[async_trait]
impl ObjectStore for Damaging {
    async fn put_opts(
        &self,
        p: &Path,
        _: PutPayload,
        o: PutOptions,
    ) -> object_store::Result<PutResult> {
        self.0.put_opts(p, "bad".into(), o).await
    }
    async fn get_opts(&self, p: &Path, o: GetOptions) -> object_store::Result<GetResult> {
        self.0.get_opts(p, o).await
    }
    async fn put_multipart_opts(
        &self,
        p: &Path,
        o: PutMultipartOptions,
    ) -> object_store::Result<Box<dyn MultipartUpload>> {
        self.0.put_multipart_opts(p, o).await
    }
    fn delete_stream(
        &self,
        paths: BoxStream<'static, object_store::Result<Path>>,
    ) -> BoxStream<'static, object_store::Result<Path>> {
        self.0.delete_stream(paths)
    }
    fn list(&self, p: Option<&Path>) -> BoxStream<'static, object_store::Result<ObjectMeta>> {
        self.0.list(p)
    }
    async fn list_with_delimiter(&self, p: Option<&Path>) -> object_store::Result<ListResult> {
        self.0.list_with_delimiter(p).await
    }
    async fn copy_opts(&self, a: &Path, b: &Path, o: CopyOptions) -> object_store::Result<()> {
        self.0.copy_opts(a, b, o).await
    }
}

#[tokio::test]
async fn damaged_upload_never_replaces_the_tail() {
    let store = Arc::new(Damaging(InMemory::new()));
    let b = Blob::new(Arc::new(Memory::default()), store, segments(), "s");
    b.create(0, 8).await.unwrap();
    let w = b.acquire(0).await.unwrap();
    w.append(1, 0, b"abc").await.unwrap();
    assert!(matches!(w.offload().await, Err(Error::Corrupt)));
    assert_eq!(b.bounds().await.unwrap().offloaded_end, 0);
    assert_eq!(b.read_range(0..3).await.unwrap(), b"abc");
}

#[tokio::test]
async fn settling_lists_live_segments_and_outdates_earlier_updates() {
    let kv = Arc::new(Memory::default());
    let store = Arc::new(InMemory::new());
    let b = Blob::new(kv.clone(), store.clone(), segments(), "s");
    b.create(0, 8).await.unwrap();
    let w = b.acquire(0).await.unwrap();
    // Equal bytes still get separate objects.
    for n in 0..2 {
        w.append(n, 3 * n, b"abc").await.unwrap();
        w.offload().await.unwrap();
    }
    w.advance_floor(3).await.unwrap();
    let (key, old) = {
        let data = kv.data.lock().unwrap();
        let (key, old) = data.iter().next().unwrap();
        (key.clone(), old.clone())
    };
    let names = w.settle().await.unwrap();
    assert_eq!(names.len(), 1);
    let stored: Vec<_> = store.list(None).try_collect().await.unwrap();
    assert_eq!(stored.len(), 2);
    assert!(stored
        .iter()
        .any(|m| m.location == segments().join(names[0].as_str())));
    let late = kv.compare_exchange(&key, Some(old), b"late".to_vec());
    assert!(!late.await.unwrap());
    b.acquire(1).await.unwrap();
    assert!(matches!(w.settle().await, Err(Error::Fenced)));
}

#[tokio::test]
async fn deletion_is_durable_and_repeatable() {
    let dir = tempfile::tempdir().unwrap();
    let file = || FileKv::new(dir.path());
    let objects = Arc::new(InMemory::new());
    let remote = || yesno_blob::ObjectKv::new(objects.clone(), Path::from("kv"));
    let stores: [[Box<dyn Kv>; 2]; 2] = [
        [Box::new(file()), Box::new(file())],
        [Box::new(remote()), Box::new(remote())],
    ];
    for [a, b] in stores {
        a.delete("k").await.unwrap();
        assert!(a.compare_exchange("k", None, vec![1]).await.unwrap());
        assert!(a.compare_exchange("other", None, vec![2]).await.unwrap());
        b.delete("k").await.unwrap();
        b.delete("k").await.unwrap();
        assert_eq!(a.get("k").await.unwrap(), None);
        assert_eq!(a.get("other").await.unwrap(), Some(vec![2]));
        assert!(!a
            .compare_exchange("k", Some(vec![1]), vec![3])
            .await
            .unwrap());
    }
}

#[tokio::test]
async fn ranges_match_a_byte_vector_across_segments_and_recovery_cuts() {
    let blob = Blob::new(
        Arc::new(Memory::default()),
        Arc::new(InMemory::new()),
        segments(),
        "main",
    );
    let base = u64::MAX - 1000;
    blob.create(base, 40).await.unwrap();
    let w = blob.acquire(0).await.unwrap();
    let mut oracle = vec![];
    // Odd lengths and byte-granular cuts cross segment boundaries and the KV tail.
    for (id, n) in [3, 7, 1, 16, 5, 9, 8].into_iter().enumerate() {
        let bytes: Vec<_> = (0..n).map(|i| i + id as u8).collect();
        w.append(id as u64, base + oracle.len() as u64, &bytes)
            .await
            .unwrap();
        oracle.extend(bytes);
        if id % 2 == 1 {
            w.offload().await.unwrap();
        }
    }
    w.advance_floor(base + 2).await.unwrap();
    assert!(matches!(
        blob.read_range(base..base + 3).await,
        Err(Error::Range)
    ));
    w.seal().await.unwrap();
    assert!(matches!(w.append(9, base, b"x").await, Err(Error::Sealed)));
    for cut in 2..=oracle.len() {
        let end = base + cut as u64;
        for start in 2..=cut {
            assert_eq!(
                blob.read_range(base + start as u64..end).await.unwrap(),
                oracle[start..cut]
            );
        }
        let child = blob.fork_prefix(&cut.to_string(), end).await.unwrap();
        let cw = child.acquire(0).await.unwrap();
        cw.append(1, end, b"new").await.unwrap();
        cw.offload().await.unwrap();
        assert_eq!(
            child.read_range(base + 2..end + 3).await.unwrap(),
            [&oracle[2..cut], b"new"].concat()
        );
    }
    assert_eq!(
        blob.read_range(base + 2..base + oracle.len() as u64)
            .await
            .unwrap(),
        oracle[2..]
    );
}

#[tokio::test]
async fn handoff_survives_both_sides_of_a_failed_transaction() {
    let kv = Arc::new(Memory::default());
    let objects = Arc::new(InMemory::new());
    let b = Blob::new(kv.clone(), objects.clone(), segments(), "faults");
    b.create(10, 3).await.unwrap();
    let w = b.acquire(0).await.unwrap();
    kv.fail.store(2, Ordering::SeqCst);
    assert!(matches!(w.append(1, 10, b"abc").await, Err(Error::Kv(_))));
    let next = b.acquire(1).await.unwrap();
    assert!(matches!(w.append(2, 13, b"d").await, Err(Error::Fenced)));
    assert_eq!(next.append(1, 10, b"abc").await.unwrap(), 10..13);
    assert!(matches!(
        next.append(1, 10, b"xyz").await,
        Err(Error::Retry)
    ));
    assert!(matches!(
        next.append(2, 10, b"abc").await,
        Err(Error::Offset)
    ));
    assert!(matches!(next.append(2, 13, b"d").await, Err(Error::Full)));
    assert!(matches!(next.advance_floor(11).await, Err(Error::Range)));
    kv.fail.store(1, Ordering::SeqCst);
    assert!(matches!(next.offload().await, Err(Error::Kv(_))));
    assert_eq!(b.bounds().await.unwrap().offloaded_end, 10);
    assert_eq!(b.read_range(10..13).await.unwrap(), b"abc");
    kv.fail.store(2, Ordering::SeqCst);
    assert!(matches!(next.offload().await, Err(Error::Kv(_))));
    assert_eq!(next.offload().await.unwrap(), 13);
    assert_eq!(next.append(1, 10, b"abc").await.unwrap(), 10..13);
    // The failed and the lost offload each left an object with the same bytes.
    let stored: Vec<_> = objects.list(None).try_collect().await.unwrap();
    assert_eq!(stored.len(), 2);
    for item in stored {
        objects.put(&item.location, "bad".into()).await.unwrap();
    }
    assert!(matches!(b.read_range(11..12).await, Err(Error::Corrupt)));
    // A new segment never reuses the damaged one.
    next.append(2, 13, b"abc").await.unwrap();
    next.offload().await.unwrap();
    assert_eq!(b.read_range(13..16).await.unwrap(), b"abc");
}

#[tokio::test]
async fn reopen_preserves_wal_frames_across_a_split_header() {
    let dir = tempfile::tempdir().unwrap();
    let objects = Arc::new(InMemory::new());
    let open = || {
        Blob::new(
            Arc::new(FileKv::new(dir.path())),
            objects.clone(),
            segments(),
            "shard",
        )
    };
    let mut bytes = vec![];
    for i in 0..3 {
        bytes.extend(
            Record::new(
                RecType::ChunkDelta,
                900 + bytes.len() as u64,
                i + 1,
                1,
                vec![i as u8; 9],
            )
            .encode(),
        );
    }
    let end = 900 + bytes.len() as u64;
    {
        let b = open();
        b.create(900, 256).await.unwrap();
        let w = b.acquire(0).await.unwrap();
        w.append(1, 900, &bytes[..13]).await.unwrap();
        w.offload().await.unwrap();
        w.append(2, 913, &bytes[13..]).await.unwrap();
    }
    let b = open();
    let replay = b.read_range(900..end).await.unwrap();
    assert_eq!(replay, bytes);
    let mut scan = Scanner::new(&replay, 900);
    assert_eq!(
        scan.by_ref().collect::<Result<Vec<_>, _>>().unwrap().len(),
        3
    );
    assert_eq!(scan.stopped_at(), end);
    let other = open();
    let (x, y) = tokio::join!(b.acquire(1), other.acquire(1));
    assert_ne!(x.is_ok(), y.is_ok());
}

#[tokio::test]
async fn end_never_wraps() {
    let b = Blob::new(
        Arc::new(Memory::default()),
        Arc::new(InMemory::new()),
        segments(),
        "max",
    );
    b.create(u64::MAX, 1).await.unwrap();
    let w = b.acquire(0).await.unwrap();
    assert!(w.append(1, u64::MAX, b"").await.unwrap().is_empty());
    assert!(matches!(
        w.append(2, u64::MAX, b"x").await,
        Err(Error::Range)
    ));
}

#[tokio::test]
async fn kv_damage_is_detected_before_replaying_the_tail() {
    let kv = Arc::new(Memory::default());
    let b = Blob::new(kv.clone(), Arc::new(InMemory::new()), segments(), "bad");
    b.create(0, 12).await.unwrap();
    b.acquire(0)
        .await
        .unwrap()
        .append(1, 0, b"abc")
        .await
        .unwrap();
    kv.data.lock().unwrap().values_mut().next().unwrap()[0] ^= 1;
    assert!(matches!(b.read_range(0..1).await, Err(Error::Corrupt)));
}

#[tokio::test]
async fn takeover_during_upload_cannot_publish_the_old_directory() {
    let kv = Arc::new(Memory::default());
    let b = Blob::new(kv.clone(), Arc::new(InMemory::new()), segments(), "race");
    b.create(0, 64).await.unwrap();
    let w = b.acquire(0).await.unwrap();
    w.append(1, 0, b"old").await.unwrap();
    kv.fail.store(3, Ordering::SeqCst);
    let (stale, owner) = tokio::join!(biased; w.offload(),b.acquire(1));
    assert!(matches!(stale, Err(Error::Conflict)));
    assert_eq!(b.bounds().await.unwrap().offloaded_end, 0);
    let owner = owner.unwrap();
    owner.append(2, 3, b"new").await.unwrap();
    owner.offload().await.unwrap();
    assert_eq!(b.read_range(0..6).await.unwrap(), b"oldnew");
}

#[tokio::test]
async fn remote_kv_enforces_compare_exchange_across_handles() {
    let objects = Arc::new(InMemory::new());
    let open = || yesno_blob::ObjectKv::new(objects.clone(), Path::from("kv"));
    assert!(open().compare_exchange("k", None, vec![1]).await.unwrap());
    assert!(!open().compare_exchange("k", None, vec![2]).await.unwrap());
    assert!(open()
        .compare_exchange("k", Some(vec![1]), vec![3])
        .await
        .unwrap());
    assert!(!open()
        .compare_exchange("k", Some(vec![1]), vec![4])
        .await
        .unwrap());
    assert_eq!(open().get("k").await.unwrap(), Some(vec![3]));
}

#[tokio::test]
async fn direct_object_ranges_trim_fork_and_corruption() {
    use futures::TryStreamExt;
    use object_store::{memory::InMemory, ObjectStore, ObjectStoreExt};
    use yesno_blob::ObjectLog;
    let store = InMemory::new();
    let prefix = object_store::path::Path::from("test");
    let mut log = ObjectLog::default();
    for (i, chunk) in b"abcdefghijk".chunks(3).enumerate() {
        log.append(&store, &prefix, 3 * i as u64, chunk.to_vec())
            .await
            .unwrap();
    }
    let mut fork: ObjectLog = serde_json::from_slice(&serde_json::to_vec(&log).unwrap()).unwrap();
    fork.advance_floor(2).unwrap();
    assert!(fork.append(&store, &prefix, 10, vec![1]).await.is_err());
    fork.append(&store, &prefix, 11, b"abc".to_vec())
        .await
        .unwrap();
    assert_eq!(log.bounds(), 0..11);
    for start in 2..=14 {
        for end in start..=14 {
            let mut out = vec![];
            fork.copy_range(&store, &prefix, start..end, &mut out)
                .await
                .unwrap();
            assert_eq!(out, &b"abcdefghijkabc"[start as usize..end as usize]);
        }
    }
    assert!(fork
        .copy_range(&store, &prefix, 1..2, &mut vec![])
        .await
        .is_err());
    let damaged = store.list(None).try_collect::<Vec<_>>().await.unwrap();
    for damaged in damaged {
        store.put(&damaged.location, "bad".into()).await.unwrap();
    }
    assert!(log
        .copy_range(&store, &prefix, 0..11, &mut vec![])
        .await
        .is_err());
}

#[tokio::test]
async fn cas_only_adapters_never_emulate_atomic_transactions() {
    use yesno_blob::{Condition::*, Mutation::*, Transaction, TransactionOutcome::*};
    let dir = tempfile::tempdir().unwrap();
    let stores: Vec<Arc<dyn Kv>> = vec![
        Arc::new(FileKv::new(dir.path())),
        Arc::new(yesno_blob::ObjectKv::new(
            Arc::new(InMemory::new()),
            Path::from("k"),
        )),
    ];
    for kv in stores {
        assert!(!kv.capabilities().transactions);
        let put = || Transaction {
            conditions: vec![Missing("a".into())],
            mutations: vec![Put("a".into(), vec![0, 255, 1])],
        };
        let Applied(receipt) = kv.transact(put()).await.unwrap() else {
            panic!()
        };
        kv.sync(receipt).await.unwrap();
        assert!(matches!(kv.transact(put()).await.unwrap(), Conflict));
        let mut tx = put();
        tx.conditions = vec![ValueEquals("a".into(), vec![0, 255, 1])];
        tx.mutations = vec![Put("a".into(), vec![]), Append("b".into(), vec![3])];
        assert!(matches!(kv.transact(tx).await, Err(e) if e.kind()==io::ErrorKind::Unsupported));
        assert_eq!(
            kv.get_many(&["a".into(), "b".into()]).await.unwrap(),
            vec![Some(vec![0, 255, 1]), None]
        );
        assert_eq!(kv.len("a").await.unwrap(), Some(3));
        assert_eq!(
            kv.get_range("a", 1..u64::MAX).await.unwrap(),
            Some(vec![255, 1])
        );
        assert_eq!(kv.get_range("b", 0..0).await.unwrap(), None);
    }
}
