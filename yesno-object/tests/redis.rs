#![cfg(feature = "redis")]
//! The Redis gate interrupts a writer by hard restart or primary promotion.
use futures::TryStreamExt;
use object_store::{
    aws::AmazonS3Builder, local::LocalFileSystem, memory::InMemory, path::Path,
    prefix::PrefixStore, ObjectStore, ObjectStoreExt,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use yesno_blob::RedisKv;
use yesno_object::{wal::Change::*, Repository};

fn seconds(name: &str) -> Option<Duration> {
    let value = std::env::var(name).ok()?;
    Some(Duration::from_secs(value.parse().unwrap()))
}

async fn connect() -> Arc<RedisKv> {
    if std::env::var("YESNO_REDIS_MODE").as_deref() == Ok("memorydb") {
        let url = std::env::var("YESNO_TEST_MEMORYDB").unwrap();
        let ns = std::env::var("YESNO_TEST_NAMESPACE").unwrap();
        // A managed failover can refuse connections for a while. Retry only
        // the open, never a write, and only when the caller sets a bound.
        let started = Instant::now();
        let limit = seconds("YESNO_TEST_REOPEN_SECS").unwrap_or_default();
        // Print what changes over time, to tell a slow failover from slow DNS
        // or a stale node. The harness shows this output after the fact.
        let host = url.rsplit_once(':').map_or(url.as_str(), |(host, _)| host);
        let host = host.rsplit(['/', '@']).next().unwrap().to_owned();
        let (mut last, mut tries) = (String::new(), 0);
        loop {
            tries += 1;
            let mut addresses = tokio::net::lookup_host((host.as_str(), 6379))
                .await
                .map_or(vec![], |a| a.map(|a| a.ip().to_string()).collect());
            addresses.sort();
            match RedisKv::connect_memorydb(&url, &ns).await {
                Ok(kv) => {
                    println!(
                        "MemoryDB opened after {:?} on try {tries}, endpoint {addresses:?}",
                        started.elapsed()
                    );
                    return Arc::new(kv);
                }
                Err(e) if started.elapsed() >= limit => panic!("MemoryDB unavailable: {e}"),
                Err(e) => {
                    let state = format!("endpoint {addresses:?}: {e}");
                    if state != last {
                        println!(
                            "MemoryDB try {tries} ended at {:?}, {state}",
                            started.elapsed()
                        );
                        last = state;
                    }
                    tokio::time::sleep(Duration::from_millis(250)).await
                }
            }
        }
    }
    let url = std::env::var("YESNO_TEST_REDIS").unwrap();
    let kv = if std::env::var("YESNO_REDIS_MODE").as_deref() == Ok("lua") {
        RedisKv::connect_with_lua(&url, "writer").await
    } else {
        RedisKv::connect(&url, "writer").await
    };
    Arc::new(kv.unwrap())
}
/// Real S3 when the AWS gate names a bucket, else memory. The namespace keeps
/// runs apart, because the paths inside a repository are fixed.
fn object_store(namespace: &str) -> Arc<dyn ObjectStore> {
    match std::env::var("YESNO_TEST_S3_BUCKET") {
        Ok(bucket) => {
            let s3 = AmazonS3Builder::from_env()
                .with_bucket_name(bucket)
                .build()
                .unwrap();
            Arc::new(PrefixStore::new(s3, namespace))
        }
        Err(_) => Arc::new(InMemory::new()),
    }
}
/// Shared by the two phases of an interruption. Memory needs a transfer.
fn interrupted_store() -> (Arc<dyn ObjectStore>, bool) {
    let namespace = std::env::var("YESNO_TEST_NAMESPACE").unwrap_or_default();
    let durable = std::env::var("YESNO_TEST_S3_BUCKET").is_ok();
    assert!(!durable || !namespace.is_empty());
    (object_store(&namespace), durable)
}
fn repository(store: Arc<dyn ObjectStore>) -> Repository {
    Repository::new(store, Path::from("data"), "redis".into())
}

// Only Redis is interrupted. Carry the independent object store to the
// second process without copying the writer workspace or any KV values.
// LocalFileSystem lacks conditional updates, so use it only for transfer.
fn transfer_store() -> LocalFileSystem {
    let dir = format!("{}.objects", std::env::var("YESNO_TEST_ACKS").unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    LocalFileSystem::new_with_prefix(dir).unwrap()
}

async fn copy_objects(from: &dyn ObjectStore, to: &dyn ObjectStore) {
    let mut objects = from.list(None);
    while let Some(meta) = objects.try_next().await.unwrap() {
        let path = meta.location;
        let data = from.get(&path).await.unwrap().bytes().await.unwrap();
        to.put(&path, data.into()).await.unwrap();
    }
}

#[tokio::test]
#[ignore = "first phase of the disposable Redis gate"]
async fn before_restart() {
    let (store, durable) = interrupted_store();
    let repo = repository(store.clone());
    let work = tempfile::tempdir().unwrap();
    let g = repo
        .create_writer(1, 4, connect().await, work.path())
        .await
        .unwrap()
        .grouped(Default::default())
        .unwrap();
    let batch = |n| (0..64).map(|k| Insert(k, n)).collect();
    let (a, b) = tokio::join!(g.commit(batch(1)), g.commit(batch(2)));
    assert_eq!((a.unwrap(), b.unwrap()), (1, 1));
    g.checkpoint_wal().await.unwrap();
    let mut writer = g.shutdown().await.unwrap();
    // Only the offloaded segments contain this value. Marker groups below
    // add a new binary tail after the base and the immutable segments.
    writer.commit(&[Insert(0, 5)]).await.unwrap();
    writer.offload().await.unwrap();
    let path = std::env::var("YESNO_TEST_ACKS").unwrap();
    // Select a known committed segment before the interrupted group can
    // leave an unreferenced upload behind.
    let segment = store
        .list(Some(&Path::from("data/wal-tail-v1")))
        .try_next()
        .await
        .unwrap()
        .unwrap();
    std::fs::write(format!("{path}.segment"), segment.location.as_ref()).unwrap();
    let g = writer.grouped(Default::default()).unwrap();
    // Interrupt after the first marker. Each marker covers two submissions
    // in one group. At most one unacknowledged group may have reached Redis.
    // A live failover takes longer to arrive than a local kill, so it sets
    // a time limit instead of the default group count.
    let started = Instant::now();
    let limit = seconds("YESNO_TEST_WRITE_SECS");
    for n in 1u64.. {
        if limit.map_or(n > 1024, |limit| started.elapsed() >= limit) {
            break;
        }
        let part = |start| (start..start + 32u64).map(|key| Insert(key, n)).collect();
        match tokio::join!(g.commit(part(64)), g.commit(part(96))) {
            (Ok(a), Ok(b)) => {
                assert_eq!((a, b), (n + 2, n + 2));
                std::fs::write(&path, n.to_string()).unwrap();
            }
            (Err(a), Err(b)) => {
                assert!(matches!(*a, yesno_object::Error::Unknown));
                assert!(Arc::ptr_eq(&a, &b));
                assert!(matches!(
                    *g.commit(vec![Insert(0, 999)]).await.unwrap_err(),
                    yesno_object::Error::Closed
                ));
                if !durable {
                    copy_objects(store.as_ref(), &transfer_store()).await;
                }
                return;
            }
            other => panic!("split group result {other:?}"),
        }
    }
    panic!("Redis was never interrupted");
}

#[tokio::test]
#[ignore = "second phase of the disposable Redis gate"]
async fn after_restart() {
    let (store, durable) = interrupted_store();
    let repo = repository(store.clone());
    if !durable {
        copy_objects(&transfer_store(), store.as_ref()).await;
    }
    let work = tempfile::tempdir().unwrap();
    assert!(store
        .list(Some(&Path::from("data/wal-base-v1")))
        .try_next()
        .await
        .unwrap()
        .is_some());
    // Negative control. The base and binary tail cannot bridge a missing
    // immutable segment. A failed recovery already consumed its fencing term.
    let path = std::env::var("YESNO_TEST_ACKS").unwrap();
    let segment = Path::from(std::fs::read_to_string(format!("{path}.segment")).unwrap());
    let bytes = store.get(&segment).await.unwrap().bytes().await.unwrap();
    store.delete(&segment).await.unwrap();
    assert!(matches!(
        repo.recover_writer(2, connect().await, work.path()).await,
        Err(yesno_object::Error::Blob(yesno_blob::Error::Object(
            object_store::Error::NotFound { .. }
        )))
    ));
    store.put(&segment, bytes.into()).await.unwrap();
    let mut writer = repo
        .recover_writer(3, connect().await, work.path())
        .await
        .unwrap();
    let s = writer.snapshot().unwrap();
    for k in 0..64 {
        assert!(s.contains(k, 1).unwrap() && s.contains(k, 2).unwrap());
    }
    let ack: u64 = std::fs::read_to_string(path).unwrap().parse().unwrap();
    let recovered = s.cardinality(64).unwrap();
    assert!(ack > 0);
    assert!(s.contains(0, 5).unwrap());
    assert_eq!(s.version(), recovered + 2);
    assert!(recovered == ack || recovered == ack + 1);
    for k in 64..128 {
        assert_eq!(s.cardinality(k).unwrap(), recovered);
        for n in 1..=recovered {
            assert!(s.contains(k, n).unwrap());
        }
    }
    println!("Redis restart recovered {recovered} marker batches after {ack} replies");
    drop(s);
    writer.offload().await.unwrap();
    writer.commit(&[Remove(1, 2), Insert(0, 3)]).await.unwrap();
    let fresh = tempfile::tempdir().unwrap();
    let mut next = repo
        .recover_writer(4, connect().await, fresh.path())
        .await
        .unwrap();
    assert!(matches!(
        writer.commit(&[Insert(1, 99)]).await,
        Err(yesno_object::Error::Stale)
    ));
    next.checkpoint_wal().await.unwrap();
    next.commit(&[Insert(1, 4)]).await.unwrap();
    drop(next);
    let replay = tempfile::tempdir().unwrap();
    let mut w = repo
        .recover_writer(5, connect().await, replay.path())
        .await
        .unwrap();
    let s = w.snapshot().unwrap();
    assert_eq!(s.cardinality(1).unwrap(), 2);
    assert!(s.contains(1, 1).unwrap() && s.contains(1, 4).unwrap());
    assert!(s.contains(0, 3).unwrap());
    w.publish().await.unwrap();
    drop(w);
    let reader = repo.reader().await.unwrap();
    let published = reader.snapshot();
    for k in 0..128 {
        let actual = published.load(k).await.unwrap();
        assert_eq!(actual, s.load(k).unwrap());
        let expected = match k {
            0 => vec![1, 2, 3, 5],
            1 => vec![1, 4],
            2..=63 => vec![1, 2],
            _ => (1..=recovered).collect(),
        };
        assert_eq!(actual.iter().collect::<Vec<_>>(), expected);
    }
}

#[tokio::test]
#[ignore = "requires the disposable Redis gate with scripting enabled"]
async fn redis_cross_mode_takeover() {
    let url = std::env::var("YESNO_TEST_REDIS").unwrap();
    let work = tempfile::tempdir().unwrap();
    let repo = repository(object_store("cross-mode"));
    let native = || RedisKv::connect(&url, "cross-mode");
    let mut first = repo
        .create_writer(1, 2, Arc::new(native().await.unwrap()), work.path())
        .await
        .unwrap();
    first.commit(&[Insert(2, 1)]).await.unwrap();
    let lua = RedisKv::connect_with_lua(&url, "cross-mode").await.unwrap();
    let mut second = repo
        .recover_writer(2, Arc::new(lua), work.path())
        .await
        .unwrap();
    assert!(matches!(
        first.commit(&[Insert(2, 99)]).await,
        Err(yesno_object::Error::Stale)
    ));
    second.commit(&[Insert(2, 2)]).await.unwrap();
    let third = repo
        .recover_writer(3, Arc::new(native().await.unwrap()), work.path())
        .await
        .unwrap();
    assert!(matches!(
        second.commit(&[Insert(2, 100)]).await,
        Err(yesno_object::Error::Stale)
    ));
    assert_eq!(
        third
            .snapshot()
            .unwrap()
            .load(2)
            .unwrap()
            .iter()
            .collect::<Vec<_>>(),
        vec![1, 2]
    );
}

/// Set the memory limit over a separate connection.
fn limit_memory(bytes: u64) {
    use std::io::{BufRead, Write};
    let url = std::env::var("YESNO_TEST_REDIS").unwrap();
    let mut conn = std::net::TcpStream::connect(url.strip_prefix("redis://").unwrap()).unwrap();
    write!(conn, "CONFIG SET maxmemory {bytes}\r\n").unwrap();
    let mut reply = String::new();
    let mut conn = std::io::BufReader::new(conn);
    conn.read_line(&mut reply).unwrap();
    assert_eq!(reply, "+OK\r\n");
}

/// Redis still accepts DEL when full, but not SET or APPEND. A group must
/// never lose its tail without also replacing the root that refers to it.
#[tokio::test]
#[ignore = "changes the memory limit of the disposable Redis gate"]
async fn redis_full_memory_refuses_whole_groups() {
    // The gate runs other fixtures in the same Redis namespace.
    let store = object_store("full-memory");
    let repo = Repository::new(store, Path::from("data"), "full-memory".into());
    let work = tempfile::tempdir().unwrap();
    let batch = |n| (0..64).map(|k| Insert(k, n)).collect::<Vec<_>>();
    let mut w = repo
        .create_writer(1, 4, connect().await, work.path())
        .await
        .unwrap();
    let mut term = 1;
    for (n, offload) in [(1, false), (2, true)] {
        w.commit(&batch(n)).await.unwrap();
        limit_memory(1);
        let result = if offload {
            // Deletes every tail and replaces the root.
            w.offload().await
        } else {
            w.commit(&batch(99)).await.map(|_| ())
        };
        // Redis lets a script finish if its first write was a DEL, so a Lua
        // offload can succeed as a whole. Recovery below proves it was whole.
        let lua = std::env::var("YESNO_REDIS_MODE").as_deref() == Ok("lua");
        match result {
            Ok(()) => assert!(offload && lua),
            Err(e) => assert!(matches!(e, yesno_object::Error::Unknown)),
        }
        // Takeover needs memory as well. It must fail without any damage.
        term += 1;
        let full = repo.recover_writer(term, connect().await, work.path());
        assert!(full.await.is_err());
        limit_memory(0);
        term += 1;
        w = repo
            .recover_writer(term, connect().await, work.path())
            .await
            .unwrap();
        let s = w.snapshot().unwrap();
        for k in 0..64 {
            let values: Vec<_> = s.load(k).unwrap().iter().collect();
            assert_eq!(values, (1..=n).collect::<Vec<_>>());
        }
    }
    w.offload().await.unwrap();
}

#[tokio::test]
#[ignore = "requires a dedicated single-Region AWS MemoryDB test cluster"]
async fn memorydb_group_takeover() {
    let url = std::env::var("YESNO_TEST_MEMORYDB").unwrap();
    let namespace = format!("test-{}", uuid::Uuid::new_v4());
    let connect = || RedisKv::connect_memorydb(&url, &namespace);
    let repo = repository(object_store(&namespace));
    let work = tempfile::tempdir().unwrap();
    let first = repo
        .create_writer(1, 4, Arc::new(connect().await.unwrap()), work.path())
        .await
        .unwrap()
        .grouped(Default::default())
        .unwrap();
    let (a, b) = tokio::join!(
        first.commit(vec![Insert(1, 7)]),
        first.commit(vec![Insert(2, 8)])
    );
    a.unwrap();
    b.unwrap();
    let next = repo
        .recover_writer(2, Arc::new(connect().await.unwrap()), work.path())
        .await
        .unwrap();
    assert!(matches!(
        *first.commit(vec![Insert(1, 9)]).await.unwrap_err(),
        yesno_object::Error::Stale
    ));
    let snapshot = next.snapshot().unwrap();
    assert!(snapshot.contains(1, 7).unwrap());
    assert!(snapshot.contains(2, 8).unwrap());
    assert!(!snapshot.contains(1, 9).unwrap());
}
