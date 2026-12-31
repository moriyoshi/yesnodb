#![cfg(feature = "wal")]
//! Publications that read only the recorded changes. The engine's own snapshot
//! is the oracle, because a missed change would be a silently wrong reader.
use async_trait::async_trait;
use futures::stream::BoxStream;
use object_store::{memory::InMemory, path::Path, *};
use std::{
    fmt,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
        Arc,
    },
};
use yesno_core::{OrdSet, Snapshot};
use yesno_object::{
    wal::{Change, Change::*, RemoteDb},
    Repository, View,
};

/// Count reads and fail the next HEAD update on request.
#[derive(Debug, Default)]
struct Meter {
    inner: InMemory,
    gets: AtomicUsize,
    fail_head: AtomicBool,
}
impl fmt::Display for Meter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "meter")
    }
}
#[async_trait]
impl ObjectStore for Meter {
    async fn put_opts(&self, p: &Path, d: PutPayload, o: PutOptions) -> Result<PutResult> {
        if p.filename() == Some("HEAD") && self.fail_head.swap(false, SeqCst) {
            return Err(Error::Generic {
                store: "meter",
                source: "before HEAD".into(),
            });
        }
        self.inner.put_opts(p, d, o).await
    }
    async fn put_multipart_opts(
        &self,
        p: &Path,
        o: PutMultipartOptions,
    ) -> Result<Box<dyn MultipartUpload>> {
        self.inner.put_multipart_opts(p, o).await
    }
    async fn get_opts(&self, p: &Path, o: GetOptions) -> Result<GetResult> {
        self.gets.fetch_add(1, SeqCst);
        self.inner.get_opts(p, o).await
    }
    fn delete_stream(
        &self,
        l: BoxStream<'static, Result<Path>>,
    ) -> BoxStream<'static, Result<Path>> {
        self.inner.delete_stream(l)
    }
    fn list(&self, p: Option<&Path>) -> BoxStream<'static, Result<ObjectMeta>> {
        self.inner.list(p)
    }
    async fn list_with_delimiter(&self, p: Option<&Path>) -> Result<ListResult> {
        self.inner.list_with_delimiter(p).await
    }
    async fn copy_opts(&self, a: &Path, b: &Path, o: CopyOptions) -> Result<()> {
        self.inner.copy_opts(a, b, o).await
    }
}

struct Setup {
    store: Arc<Meter>,
    repo: Repository,
    work: tempfile::TempDir,
}
impl Setup {
    fn new() -> Self {
        let store = Arc::new(Meter::default());
        Self {
            repo: Repository::new(store.clone(), Path::from("data"), "db".into()),
            store,
            work: tempfile::tempdir().unwrap(),
        }
    }
    async fn create(&self) -> RemoteDb {
        self.repo
            .create_object_writer(1, 4, self.work.path())
            .await
            .unwrap()
    }
}

async fn matches(view: &View, expected: &Snapshot) {
    assert_eq!(view.version(), expected.version());
    let keys = expected.keys().unwrap();
    assert!(view.keys().eq(keys.iter().copied()));
    for key in keys {
        let set = expected.load(key).unwrap();
        assert_eq!(view.cardinality(key), set.len());
        assert_eq!(view.load(key).await.unwrap(), set);
    }
}

#[tokio::test]
async fn random_changes_reach_new_and_refreshing_readers() {
    let t = Setup::new();
    let mut w = t.create().await;
    // More chunks than fit one page, across keys and within key 0.
    let seed: Vec<_> = (0..600)
        .map(|i| Insert(0, i * 65536))
        .chain((1..600).map(|k| Insert(k, k)))
        .collect();
    w.commit(&seed).await.unwrap();
    w.publish().await.unwrap();
    let mut reader = t.repo.reader().await.unwrap();
    let mut state = 11u64;
    let mut random = move |n: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % n
    };
    for round in 0..60 {
        for _ in 0..1 + random(3) {
            let changes: Vec<Change> = (0..1 + random(6))
                .map(|_| {
                    let key = random(610);
                    let value = random(700) * 65536 + random(3);
                    match random(12) {
                        0 => Delete(key),
                        1 => Store(key, OrdSet::from_iter_unsorted([value, 7, 1 << 40])),
                        2 => Store(key, OrdSet::default()),
                        3..6 => Remove(key, if key == 0 { value } else { key }),
                        _ => Insert(if random(3) == 0 { 0 } else { key }, value),
                    }
                })
                .collect();
            w.commit(&changes).await.unwrap();
        }
        // Re-encoding and trimming the native files changes no content.
        if round % 20 == 10 {
            w.checkpoint_wal().await.unwrap();
        }
        let expected = w.snapshot().unwrap();
        let stats = w.publish().await.unwrap();
        assert!(stats.scanned < 1200 && stats.version == expected.version());
        assert!(reader.refresh().await.unwrap());
        if round % 6 == 0 {
            matches(&reader.snapshot(), &expected).await;
            matches(&t.repo.reader().await.unwrap().snapshot(), &expected).await;
        }
    }
    // An independent full scan finds nothing but the last change to upload.
    // A commit that was never published makes the successor scan everything.
    w.commit(&[Insert(5, 5)]).await.unwrap();
    let expected = w.snapshot().unwrap();
    drop(w);
    let mut next = t
        .repo
        .recover_object_writer(2, t.work.path())
        .await
        .unwrap();
    let scan = next.publish().await.unwrap();
    assert_eq!(scan.version, expected.version());
    assert!(scan.bytes < 100);
    matches(&t.repo.reader().await.unwrap().snapshot(), &expected).await;
    let mut chunks = 0;
    for key in expected.keys().unwrap() {
        chunks += expected.load(key).unwrap().chunks().count() as u64;
    }
    assert_eq!(scan.scanned, chunks);
}

#[tokio::test]
async fn cost_follows_the_change_and_not_the_database() {
    let t = Setup::new();
    let mut w = t.create().await;
    let seed: Vec<_> = (0..5000).map(|k| Insert(k, k)).collect();
    w.commit(&seed).await.unwrap();
    let first = w.publish().await.unwrap();
    assert_eq!(first.scanned, 5000);
    let mut reader = t.repo.reader().await.unwrap();
    w.commit(&[Insert(2500, 1)]).await.unwrap();
    let one = w.publish().await.unwrap();
    assert_eq!((one.scanned, one.segments), (1, 1));
    assert!(one.metadata_bytes * 10 < first.metadata_bytes);
    // HEAD, the root and the single changed page.
    t.store.gets.store(0, SeqCst);
    assert!(reader.refresh().await.unwrap());
    assert_eq!(t.store.gets.load(SeqCst), 3);
    // Nothing changed, so there is a new root and nothing else.
    let none = w.publish().await.unwrap();
    assert_eq!((none.scanned, none.segments, none.bytes), (0, 0, 0));
    t.store.gets.store(0, SeqCst);
    assert!(reader.refresh().await.unwrap());
    assert_eq!(t.store.gets.load(SeqCst), 2);
    matches(&reader.snapshot(), &w.snapshot().unwrap()).await;
}

#[tokio::test]
async fn failed_and_delayed_publications_lose_no_change() {
    let t = Setup::new();
    let mut w = t.create().await;
    // Unrelated keys make a full scan stand out in the counts below.
    let mut seed: Vec<_> = (100..200).map(|k| Insert(k, k)).collect();
    seed.extend([Insert(1, 1), Insert(2, 2)]);
    w.commit(&seed).await.unwrap();
    w.publish().await.unwrap();
    // A failed publication must leave its changes for the next one.
    w.commit(&[Insert(3, 3)]).await.unwrap();
    t.store.fail_head.store(true, SeqCst);
    assert!(w.publish().await.is_err());
    w.commit(&[Delete(1)]).await.unwrap();
    // Capture now, but let later commits happen before the upload starts. The
    // record then holds changes that this snapshot does not contain.
    let captured = w.snapshot().unwrap();
    let delayed = w.prepare_publication().unwrap();
    w.commit(&[Insert(2, 20), Insert(4, 4), Remove(3, 3)])
        .await
        .unwrap();
    assert_eq!(delayed.await.unwrap().scanned, 2);
    let view = t.repo.reader().await.unwrap().snapshot();
    matches(&view, &captured).await;
    let last = w.publish().await.unwrap();
    assert_eq!(last.scanned, 2);
    let view = t.repo.reader().await.unwrap().snapshot();
    matches(&view, &w.snapshot().unwrap()).await;
    // A replaced key changes again while its publication is still waiting.
    w.commit(&[Delete(2)]).await.unwrap();
    let captured = w.snapshot().unwrap();
    let delayed = w.prepare_publication().unwrap();
    w.commit(&[Insert(2, 200)]).await.unwrap();
    delayed.await.unwrap();
    let view = t.repo.reader().await.unwrap().snapshot();
    matches(&view, &captured).await;
    assert_eq!(w.publish().await.unwrap().scanned, 1);
    let view = t.repo.reader().await.unwrap().snapshot();
    matches(&view, &w.snapshot().unwrap()).await;
    // A compaction covers everything as well, and the record continues.
    w.commit(&[Insert(5, 5)]).await.unwrap();
    w.compact().await.unwrap();
    w.commit(&[Insert(6, 6)]).await.unwrap();
    assert_eq!(w.publish().await.unwrap().scanned, 1);
    let view = t.repo.reader().await.unwrap().snapshot();
    matches(&view, &w.snapshot().unwrap()).await;
}

#[tokio::test]
async fn takeover_scans_once_for_commits_that_were_never_published() {
    let t = Setup::new();
    let mut w = t.create().await;
    w.commit(&(0..300).map(|k| Insert(k, 1)).collect::<Vec<_>>())
        .await
        .unwrap();
    w.publish().await.unwrap();
    w.commit(&[Insert(7, 70), Delete(8)]).await.unwrap();
    drop(w);
    let mut next = t
        .repo
        .recover_object_writer(2, t.work.path())
        .await
        .unwrap();
    next.commit(&[Insert(9, 90)]).await.unwrap();
    // Every key but the deleted one.
    assert_eq!(next.publish().await.unwrap().scanned, 299);
    let view = t.repo.reader().await.unwrap().snapshot();
    matches(&view, &next.snapshot().unwrap()).await;
    next.commit(&[Insert(10, 100)]).await.unwrap();
    assert_eq!(next.publish().await.unwrap().scanned, 1);
}
