#![cfg(feature = "wal")]
//! The direct object writer and its readers against a real S3 bucket. Run by
//! the AWS gate. Any S3 service with conditional writes can stand in, through
//! AWS_ENDPOINT and the other variables AmazonS3Builder reads.
use object_store::{aws::AmazonS3Builder, path::Path, prefix::PrefixStore};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use yesno_object::{wal::Change::*, Error, Repository};

#[tokio::test]
#[ignore = "requires a disposable S3 bucket in YESNO_TEST_S3_BUCKET"]
async fn s3_object_writer() {
    let bucket = std::env::var("YESNO_TEST_S3_BUCKET").unwrap();
    let s3 = AmazonS3Builder::from_env()
        .with_bucket_name(bucket)
        .build()
        .unwrap();
    // Each run has its own prefix, so the bucket can serve several runs.
    let store = Arc::new(PrefixStore::new(
        s3,
        format!("direct-{}", uuid::Uuid::new_v4()),
    ));
    let repo = Repository::new(store, Path::from("data"), "s3".into());
    let work = tempfile::tempdir().unwrap();
    let batch = |n| (0..64).map(|k| Insert(k, n)).collect::<Vec<_>>();
    let g = repo
        .create_object_writer(1, 4, work.path())
        .await
        .unwrap()
        .grouped(Default::default())
        .unwrap();
    g.commit(batch(0)).await.unwrap();
    g.publish().await.unwrap();
    let reader = repo.refreshing(Duration::from_secs(1)).await.unwrap();
    let (mut commits, mut lags) = (vec![], vec![]);
    for n in 1..=20 {
        let sent = Instant::now();
        let version = g.commit(batch(n)).await.unwrap();
        let acknowledged = Instant::now();
        commits.push(acknowledged - sent);
        g.publish().await.unwrap();
        let view = loop {
            let view = reader.snapshot().await.unwrap();
            if view.version() >= version {
                break view;
            }
            assert!(acknowledged.elapsed() < Duration::from_secs(30));
            tokio::time::sleep(Duration::from_millis(20)).await;
        };
        assert!(view.contains(63, n).await.unwrap());
        lags.push(acknowledged.elapsed());
        if n % 5 == 0 {
            g.checkpoint_wal().await.unwrap();
            let sweep = g.mark_wal().await.unwrap();
            sweep.reclaim().await.unwrap();
        }
    }
    // Observations only. One writer and one reader on the same host.
    for (name, times) in [("commit", &mut commits), ("freshness", &mut lags)] {
        times.sort();
        println!("S3 {name} median {:?} max {:?}", times[10], times[19]);
    }
    // Segments after the last base have to be replayed by the successor.
    g.commit(batch(21)).await.unwrap();
    let mut next = repo.recover_object_writer(2, work.path()).await.unwrap();
    assert!(matches!(
        *g.commit(batch(99)).await.unwrap_err(),
        Error::Stale
    ));
    next.commit(&batch(22)).await.unwrap();
    next.checkpoint_wal().await.unwrap();
    let sweep = next.mark_wal().await.unwrap();
    assert!(sweep.candidates() > 0);
    sweep.reclaim().await.unwrap();
    drop(next);
    let mut last = repo.recover_object_writer(3, work.path()).await.unwrap();
    last.publish().await.unwrap();
    let view = repo.reader().await.unwrap().snapshot();
    for k in 0..64 {
        let found: Vec<_> = view.load(k).await.unwrap().iter().collect();
        assert_eq!(found, (0..=22).collect::<Vec<_>>());
    }
}

/// Commit, publish, checkpoint, sweep and read at the same time on a database
/// of about 26 MiB. The reader checks one marker of every version it observes.
/// YESNO_TEST_SOAK_SECS sets the duration. Everything shares one thread, so
/// hashing for a checkpoint can delay commits.
#[tokio::test]
#[ignore = "requires a disposable S3 bucket in YESNO_TEST_S3_BUCKET"]
async fn s3_sustained_writer() {
    const KEYS: u64 = 8000;
    const MARKERS: u64 = 8;
    let soak: u64 = std::env::var("YESNO_TEST_SOAK_SECS").map_or(10, |v| v.parse().unwrap());
    let bucket = std::env::var("YESNO_TEST_S3_BUCKET").unwrap();
    let prefix = format!("soak-{}", uuid::Uuid::new_v4());
    // Separate clients and caches for the writer and the reader.
    let open = || {
        let s3 = AmazonS3Builder::from_env()
            .with_bucket_name(&bucket)
            .build()
            .unwrap();
        let store = Arc::new(PrefixStore::new(s3, prefix.clone()));
        Repository::new(store, Path::from("data"), "soak".into())
    };
    let (repo, remote) = (open(), open());
    let work = tempfile::tempdir().unwrap();
    let g = repo
        .create_object_writer(1, 4, work.path())
        .await
        .unwrap()
        .grouped(Default::default())
        .unwrap();
    // Four chunks of 400 values per key.
    let seed = |k| {
        let values = (0..1600u64).map(|i| i / 400 * 65536 + i % 400 * 5 + k % 5);
        Store(k, yesno_core::OrdSet::from_iter_unsorted(values))
    };
    let mut version = 0;
    for lo in (0..KEYS).step_by(500) {
        version = g.commit((lo..lo + 500).map(seed).collect()).await.unwrap();
    }
    let seeded = version;
    let first = g.publish().await.unwrap();
    println!(
        "S3 soak seeded {} payload and {} metadata bytes",
        first.bytes, first.metadata_bytes
    );
    let started = Instant::now();
    let running = || started.elapsed() < Duration::from_secs(soak);
    // Acknowledgment time of each version after the seed.
    let acks = std::sync::Mutex::new(Vec::<Instant>::new());
    // Whether a checkpoint is running, to tell commits beside one apart.
    let busy = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering::SeqCst;

    let writer = async {
        let (mut idle, mut beside) = (vec![], vec![]);
        for n in 1.. {
            if !running() {
                break;
            }
            // Spread changes over the database, plus a marker for the reader.
            let mut batch = vec![Insert(KEYS + n % MARKERS, n)];
            batch.extend((0..16).map(|i| Insert((n * 97 + i * 499) % KEYS, 60000 + n % 5000)));
            let during = busy.load(SeqCst);
            let sent = Instant::now();
            assert_eq!(g.commit(batch).await.unwrap(), seeded + n);
            let done = Instant::now();
            acks.lock().unwrap().push(done);
            if during || busy.load(SeqCst) {
                beside.push(done - sent);
            } else {
                idle.push(done - sent);
            }
        }
        (idle, beside)
    };
    let publisher = async {
        let (mut times, mut bytes, mut scanned) = (vec![], 0, 0);
        while running() {
            let next = tokio::time::Instant::now() + Duration::from_secs(1);
            let sent = Instant::now();
            let p = g.publish().await.unwrap();
            times.push(sent.elapsed());
            bytes += p.bytes + p.metadata_bytes;
            scanned = scanned.max(p.scanned);
            tokio::time::sleep_until(next).await;
        }
        (times, bytes, scanned)
    };
    let maintainer = async {
        let (mut times, mut swept) = (vec![], 0);
        while running() {
            busy.store(true, SeqCst);
            let sent = Instant::now();
            // List while the image is still uploading.
            let (base, sweep) = tokio::join!(g.checkpoint_wal(), g.mark_wal());
            base.unwrap();
            times.push(sent.elapsed());
            busy.store(false, SeqCst);
            swept += sweep.unwrap().reclaim().await.unwrap();
            tokio::time::sleep(Duration::from_secs(4)).await;
        }
        (times, swept)
    };
    let observer = async {
        let reader = remote.refreshing(Duration::from_secs(1)).await.unwrap();
        let (mut seen, mut lags) = (seeded, vec![]);
        while running() {
            let view = reader.snapshot().await.unwrap();
            if view.version() > seen {
                let n = view.version() - seeded;
                assert!(view.contains(KEYS + n % MARKERS, n).await.unwrap());
                // Charge the oldest commit that this view reveals.
                let index = (seen - seeded) as usize;
                // A view can precede the bookkeeping of its own commit.
                let oldest = acks.lock().unwrap().get(index).copied();
                lags.extend(oldest.map(|at| at.elapsed()));
                seen = view.version();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        lags
    };
    let ((idle, beside), (published, bytes, scanned), (bases, swept), lags) =
        tokio::join!(writer, publisher, maintainer, observer);
    let count = (idle.len() + beside.len()) as u64;
    for (name, mut times) in [
        ("commit without checkpoint", idle),
        ("commit beside checkpoint", beside),
        ("publish", published.clone()),
        ("checkpoint", bases),
        ("oldest commit to verified read", lags),
    ] {
        assert!(!times.is_empty(), "{name}");
        times.sort();
        let at = |p: usize| times[(times.len() * p).div_ceil(100).max(1) - 1];
        println!(
            "S3 soak {name}: n {} p50 {:?} p99 {:?} max {:?}",
            times.len(),
            at(50),
            at(99),
            at(100)
        );
    }
    println!(
        "S3 soak {count} commits in {soak} s, {} bytes per publication, at most {scanned} chunks read, {swept} objects swept",
        bytes / published.len() as u64
    );
    // Later publications must follow the change, not the 32,000 chunks.
    assert!(scanned < 16_000);
    g.mark_wal().await.unwrap().reclaim().await.unwrap();
    // Take over without a shutdown, from only what the sweeps have kept.
    let resumed = Instant::now();
    let mut next = remote.recover_object_writer(2, work.path()).await.unwrap();
    println!("S3 soak recovered after {:?}", resumed.elapsed());
    let state = next.snapshot().unwrap();
    assert_eq!(state.version(), seeded + count);
    assert_eq!(
        state.keys().unwrap().len() as u64,
        KEYS + MARKERS.min(count)
    );
    for m in 0..MARKERS {
        let expected = (1..=count).filter(|n| n % MARKERS == m);
        assert!(state.load(KEYS + m).unwrap().iter().eq(expected));
    }
    let mut expected = std::collections::BTreeMap::<u64, std::collections::BTreeSet<u64>>::new();
    for n in 1..=count {
        for i in 0..16 {
            let set = expected.entry((n * 97 + i * 499) % KEYS).or_default();
            set.insert(60000 + n % 5000);
        }
    }
    for k in 0..KEYS {
        let extra = expected.get(&k).map_or(0, |s| s.len() as u64);
        assert_eq!(state.cardinality(k).unwrap(), 1600 + extra);
    }
    next.publish().await.unwrap();
    let view = repo.reader().await.unwrap().snapshot();
    assert!(view.keys().eq(state.keys().unwrap()));
    for k in (0..KEYS).step_by(400).chain(KEYS..KEYS + MARKERS) {
        assert_eq!(view.load(k).await.unwrap(), state.load(k).unwrap());
    }
}
