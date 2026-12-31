#![cfg(feature = "wal")]
//! Hold a recovery image halfway through its upload while the writer works on.
//! Whatever happens beside it, recovery must find every acknowledged commit.
use async_trait::async_trait;
use futures::{stream::BoxStream, TryStreamExt};
use object_store::{memory::InMemory, path::Path, *};
use std::{
    collections::BTreeSet,
    fmt,
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Arc, Mutex,
    },
    time::Duration,
};
use tokio::{sync::watch, time::timeout};
use yesno_blob::{
    Capabilities, CommitReceipt, Condition, FileKv, Kv, Mutation, Transaction, TransactionOutcome,
};
use yesno_object::{
    wal::{Change, Change::*, GroupCommit, RemoteDb},
    Repository,
};

const LONG: Duration = Duration::from_secs(20);
const SHORT: Duration = Duration::from_millis(100);

/// Keep base uploads waiting after they are stored, or fail them.
#[derive(Debug)]
struct Gate {
    inner: InMemory,
    open: watch::Sender<bool>,
    fail: AtomicBool,
    stored: Mutex<BTreeSet<Path>>,
}
impl fmt::Display for Gate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "gate")
    }
}
#[async_trait]
impl ObjectStore for Gate {
    async fn put_opts(&self, p: &Path, d: PutPayload, o: PutOptions) -> Result<PutResult> {
        let base = p.as_ref().starts_with("data/wal-base-v1/");
        if base && self.fail.load(SeqCst) {
            return Err(Error::Generic {
                store: "gate",
                source: "base unavailable".into(),
            });
        }
        let result = self.inner.put_opts(p, d, o).await?;
        if base {
            self.stored.lock().unwrap().insert(p.clone());
            self.open.subscribe().wait_for(|v| *v).await.unwrap();
        }
        Ok(result)
    }
    async fn put_multipart_opts(
        &self,
        p: &Path,
        o: PutMultipartOptions,
    ) -> Result<Box<dyn MultipartUpload>> {
        self.inner.put_multipart_opts(p, o).await
    }
    async fn get_opts(&self, p: &Path, o: GetOptions) -> Result<GetResult> {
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

#[derive(Default)]
struct AtomicKv(Mutex<std::collections::HashMap<String, Vec<u8>>>);
#[async_trait]
impl Kv for AtomicKv {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            transactions: true,
            ..Default::default()
        }
    }
    async fn get(&self, k: &str) -> std::io::Result<Option<Vec<u8>>> {
        Ok(self.0.lock().unwrap().get(k).cloned())
    }
    async fn compare_exchange(
        &self,
        k: &str,
        old: Option<Vec<u8>>,
        v: Vec<u8>,
    ) -> std::io::Result<bool> {
        let mut m = self.0.lock().unwrap();
        let same = m.get(k) == old.as_ref();
        if same {
            m.insert(k.into(), v);
        }
        Ok(same)
    }
    async fn transact(&self, tx: Transaction) -> std::io::Result<TransactionOutcome> {
        tx.validate()?;
        let mut m = self.0.lock().unwrap();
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
        Ok(TransactionOutcome::Applied(CommitReceipt::durable()))
    }
}

struct Setup {
    gate: Arc<Gate>,
    repo: Repository,
    kv: Option<Arc<dyn Kv>>,
    work: tempfile::TempDir,
}
impl Setup {
    fn new(mode: &str) -> Self {
        let gate = Arc::new(Gate {
            inner: InMemory::new(),
            open: watch::Sender::new(true),
            fail: AtomicBool::new(false),
            stored: Default::default(),
        });
        let work = tempfile::tempdir().unwrap();
        Self {
            repo: Repository::new(gate.clone(), Path::from("data"), "db".into()),
            gate,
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
    async fn create(&self) -> RemoteDb {
        let dir = self.work.path();
        match &self.kv {
            None => self.repo.create_object_writer(1, 4, dir).await,
            Some(kv) => self.repo.create_writer(1, 4, kv.clone(), dir).await,
        }
        .unwrap()
    }
    async fn recover(&self, term: u32) -> RemoteDb {
        let dir = self.work.path();
        match &self.kv {
            None => self.repo.recover_object_writer(term, dir).await,
            Some(kv) => self.repo.recover_writer(term, kv.clone(), dir).await,
        }
        .unwrap()
    }
    fn gate(&self, open: bool) {
        self.gate.open.send_replace(open);
    }
    fn stored(&self) -> BTreeSet<Path> {
        self.gate.stored.lock().unwrap().clone()
    }
    /// Close the gate, then start a checkpoint and wait until it is stuck.
    async fn stuck(&self, g: &GroupCommit) -> tokio::task::JoinHandle<()> {
        self.gate(false);
        let (g, before) = (g.clone(), self.stored().len());
        let task = tokio::spawn(async move { g.checkpoint_wal().await.unwrap() });
        timeout(LONG, async {
            while self.stored().len() == before {
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
        })
        .await
        .unwrap();
        task
    }
    /// Directories are the only JSON objects among the bases.
    async fn directories(&self) -> usize {
        let mut n = 0;
        let prefix = Path::from("data/wal-base-v1");
        let items: Vec<_> = self.gate.list(Some(&prefix)).try_collect().await.unwrap();
        for item in items {
            let data = self.gate.get(&item.location).await.unwrap();
            n += usize::from(data.bytes().await.unwrap()[0] == b'{');
        }
        n
    }
}
fn batch(n: u64) -> Vec<Change> {
    (0..64).map(|k| Insert(k, n)).collect()
}
fn verify(db: &RemoteDb, last: u64) {
    let s = db.snapshot().unwrap();
    for k in 0..64 {
        let found: Vec<_> = s.load(k).unwrap().iter().collect();
        assert_eq!(found, (1..=last).collect::<Vec<_>>());
    }
}
async fn commit(g: &GroupCommit, n: u64) {
    timeout(LONG, g.commit(batch(n))).await.unwrap().unwrap();
}

async fn works_beside_an_upload(mode: &str) {
    let t = Setup::new(mode);
    let g = t.create().await.grouped(Default::default()).unwrap();
    commit(&g, 1).await;
    g.checkpoint_wal().await.unwrap();
    commit(&g, 2).await;
    let base = t.stuck(&g).await;
    for n in 3..=5 {
        commit(&g, n).await;
    }
    g.publish().await.unwrap();
    // The upload is unfinished, so no root references what it has stored.
    let sweep = g.mark_wal().await.unwrap();
    commit(&g, 6).await;
    assert!(!base.is_finished());
    sweep.reclaim().await.unwrap();
    t.gate(true);
    timeout(LONG, base).await.unwrap().unwrap();
    // Recovery starts from the image and replays commits 3 to 6.
    drop(g.shutdown().await.unwrap());
    let w = t.recover(2).await;
    verify(&w, 6);

    // Requests during a checkpoint need a newer base, and share it.
    let g = w.grouped(Default::default()).unwrap();
    commit(&g, 7).await;
    let before = t.directories().await;
    let base = t.stuck(&g).await;
    commit(&g, 8).await;
    let more: Vec<_> = (0..3)
        .map(|_| {
            let g = g.clone();
            tokio::spawn(async move { g.checkpoint_wal().await.unwrap() })
        })
        .collect();
    commit(&g, 9).await;
    tokio::time::sleep(SHORT).await;
    t.gate(true);
    timeout(LONG, async {
        base.await.unwrap();
        for task in more {
            task.await.unwrap();
        }
    })
    .await
    .unwrap();
    assert_eq!(t.directories().await - before, 2 * 4);
    g.mark_wal().await.unwrap().reclaim().await.unwrap();
    assert_eq!(t.directories().await, 4);
    drop(g.shutdown().await.unwrap());
    verify(&t.recover(3).await, 9);
}
#[tokio::test]
async fn direct_commits_continue_beside_an_upload() {
    works_beside_an_upload("direct").await;
}
#[tokio::test]
async fn transactional_commits_continue_beside_an_upload() {
    works_beside_an_upload("transactional").await;
}
#[tokio::test]
async fn single_key_commits_continue_beside_an_upload() {
    works_beside_an_upload("single-key").await;
}

#[tokio::test]
async fn failed_upload_is_reported_and_leaves_the_writer_usable() {
    let t = Setup::new("direct");
    let g = t.create().await.grouped(Default::default()).unwrap();
    commit(&g, 1).await;
    g.checkpoint_wal().await.unwrap();
    commit(&g, 2).await;
    t.gate.fail.store(true, SeqCst);
    assert!(g.checkpoint_wal().await.is_err());
    commit(&g, 3).await;
    t.gate.fail.store(false, SeqCst);
    // Whatever the failed attempt left behind is garbage by now.
    g.checkpoint_wal().await.unwrap();
    g.mark_wal().await.unwrap().reclaim().await.unwrap();
    assert_eq!(t.directories().await, 4);
    commit(&g, 4).await;
    drop(g.shutdown().await.unwrap());
    verify(&t.recover(2).await, 4);
}

#[tokio::test]
async fn shutdown_and_dropped_handles_finish_a_running_upload() {
    let t = Setup::new("direct");
    let g = t.create().await.grouped(Default::default()).unwrap();
    commit(&g, 1).await;
    let base = t.stuck(&g).await;
    commit(&g, 2).await;
    let mut stop = Box::pin(g.shutdown());
    assert!(timeout(SHORT, &mut stop).await.is_err());
    t.gate(true);
    let w = timeout(LONG, stop).await.unwrap().unwrap();
    base.await.unwrap();
    verify(&w, 2);
    drop(w);
    let g = t.recover(2).await.grouped(Default::default()).unwrap();
    let base = t.stuck(&g).await;
    commit(&g, 3).await;
    drop(g);
    t.gate(true);
    timeout(LONG, base).await.unwrap().unwrap();
    verify(&t.recover(3).await, 3);
}

#[tokio::test]
async fn full_log_directory_waits_for_the_upload_at_twice_the_target() {
    let t = Setup::new("direct");
    let mut w = t.create().await;
    // Every batch adds one object per shard.
    w.set_object_checkpoint_target(16.try_into().unwrap());
    let g = w.grouped(Default::default()).unwrap();
    t.gate(false);
    let mut done = 0;
    let mut last = loop {
        let (g, n) = (g.clone(), done + 1);
        let mut task = tokio::spawn(async move { g.commit(batch(n)).await.unwrap() });
        // Generous, because a slow commit must not look like a blocked one.
        if timeout(Duration::from_secs(2), &mut task).await.is_err() {
            break task;
        }
        done += 1;
        assert!(done < 12);
    };
    assert!(done >= 6, "stopped after {done}");
    assert!(!t.stored().is_empty());
    t.gate(true);
    timeout(LONG, &mut last).await.unwrap().unwrap();
    drop(g.shutdown().await.unwrap());
    verify(&t.recover(2).await, done + 1);
}

/// An acknowledged commit survives a crash at any point of the upload.
#[tokio::test]
async fn takeover_during_an_upload_fences_its_installation() {
    let t = Setup::new("direct");
    let g = t.create().await.grouped(Default::default()).unwrap();
    commit(&g, 1).await;
    g.checkpoint_wal().await.unwrap();
    commit(&g, 2).await;
    t.gate(false);
    let old = g.clone();
    let base = tokio::spawn(async move { old.checkpoint_wal().await });
    let before = t.stored().len();
    while t.stored().len() == before {
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    commit(&g, 3).await;
    let mut next = t.recover(2).await;
    verify(&next, 3);
    next.commit(&batch(4)).await.unwrap();
    t.gate(true);
    assert!(timeout(LONG, base).await.unwrap().unwrap().is_err());
    next.checkpoint_wal().await.unwrap();
    next.mark_wal().await.unwrap().reclaim().await.unwrap();
    drop(next);
    verify(&t.recover(3).await, 4);
}
