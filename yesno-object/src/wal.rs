//! Optional remote commit boundary above the native WAL. A private local Db
//! generates the original WAL bytes. Per-shard blob appends are provisional
//! until a single conditional root update publishes all offsets. Recovery
//! replays from the latest verified native base or from zero before the first
//! base. Checkpoint readers access neither KV nor the WAL root.
//!
//! GroupCommit merges queued submissions before applying a native batch.
//! Once local mutation starts, a failed or cancelled RemoteDb commit poisons
//! the local copy because it may contain unacknowledged bytes. Reopen in a higher
//! term and inspect the recovered version before deciding whether to retry.
use super::*;
use std::{fs, io::Write, path::Path as LocalPath};
use yesno_blob::{
    Blob, Condition, Kv, KvLog, Mutation, ObjectKv, ObjectLog, Transaction, TransactionOutcome,
    Writer,
};
use yesno_core::{
    checkpoint::CheckpointPolicy,
    wal::{log_bounds, read_log_range},
    Db, DbOptions,
};

/// A single batch may contain mutations across any number of shards.
pub enum Change {
    /// Add an ordinal.
    Insert(u64, u64),
    /// Remove an ordinal.
    Remove(u64, u64),
    /// Remove an entire key.
    Delete(u64),
    /// Replace one key with a complete set.
    Store(u64, yesno_core::OrdSet),
}

#[derive(Serialize, Deserialize)]
struct Cut {
    name: String,
    end: u64,
    base: Option<base::Image>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    direct: Option<ObjectLog>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    transactional: Option<KvLog>,
}
#[derive(Serialize, Deserialize)]
struct Root {
    database: String,
    prefix: String,
    term: u32,
    owner: String,
    version: u64,
    manifest: Vec<u8>,
    cuts: Vec<Cut>,
    // Every single-key stream that may still have a record, live or retired.
    // Names go in before the streams exist, so a failed takeover leaves none
    // behind unlisted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    streams: Vec<String>,
    // Legacy KV roots used just the key in HEAD. Never change that encoding
    // in a read/compare cycle against a previously persisted root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    identity: Option<String>,
}
impl Root {
    fn transactional(&self) -> bool {
        self.identity
            .as_deref()
            .is_some_and(|v| v.starts_with("transactional/"))
    }

    fn encode(&self) -> Result<Vec<u8>> {
        let mut bytes = vec![0; 32];
        serde_json::to_writer(&mut bytes, self)?;
        let (check, payload) = bytes.split_at_mut(32);
        check.copy_from_slice(&Sha256::digest(payload));
        Ok(bytes)
    }
    fn decode(bytes: &[u8]) -> Result<Self> {
        let (check, payload) = bytes.split_at_checked(32).ok_or(Error::Invalid)?;
        if check != &Sha256::digest(payload)[..] {
            return Err(Error::Invalid);
        }
        Ok(serde_json::from_slice(payload)?)
    }
}

/// An embedded writer with a fenced root over native WAL streams.
pub struct RemoteDb {
    db: Db,
    dir: tempfile::TempDir,
    repo: Repository,
    publisher: Arc<tokio::sync::Mutex<Publisher>>,
    kv: Arc<dyn Kv>,
    key: String,
    root: Root,
    writers: Vec<Option<Writer>>,
    healthy: bool,
    checkpoint_target: usize,
    // Shared with prepared publications, which outlive a borrow of the writer.
    changes: Arc<std::sync::Mutex<changes::Changes>>,
    // Local checkpoint triggers, see [base].
    policy: CheckpointPolicy,
    checkpointed: std::time::Instant,
    files: Arc<tokio::sync::Mutex<()>>,
    uploading: base::Names,
}

/// Turn off the engine's own triggers. Its checkpoints would block a commit
/// while a base capture holds the files.
fn manual() -> CheckpointPolicy {
    CheckpointPolicy {
        dirty_bytes: usize::MAX,
        max_dirty_bytes: usize::MAX,
        wal_bytes: u64::MAX,
        interval_secs: u64::MAX,
        ..Default::default()
    }
}

// Split large batches at arbitrary byte offsets. Recovery reconstructs exactly
// the original byte stream before the native record scanner sees it.
const TAIL: usize = 256 * 1024;
fn wal_path(dir: &LocalPath, i: usize) -> std::path::PathBuf {
    dir.join(format!("shard-{i:04}.wal"))
}

mod base;
mod gc;
mod group;
pub use gc::WalSweep;
pub use group::{GroupCommit, GroupOptions, GroupResult};

// A capability-forwarding wrapper must also forward the actual operation.
// Contradictory conditions guarantee a conflict without creating probe data.
async fn check_transactions(kv: &dyn Kv) -> Result<()> {
    let key = format!("probe/{}", Uuid::new_v4());
    let tx = Transaction {
        conditions: vec![
            Condition::Missing(key.clone()),
            Condition::Exists(key.clone()),
        ],
        mutations: vec![
            Mutation::Append(key.clone(), vec![0]),
            Mutation::Put(format!("{key}/2"), vec![1]),
        ],
    };
    if !matches!(kv.transact(tx).await?, TransactionOutcome::Conflict) {
        return Err(Error::UnsafeProvider);
    }
    Ok(())
}

impl Repository {
    fn stream(&self, kv: &Arc<dyn Kv>, name: &str) -> Blob {
        let prefix = self.root.clone().join("wal-segment-v1");
        Blob::new(kv.clone(), self.store.clone(), prefix, name)
    }
    fn wal_key(&self) -> String {
        format!("wal-root/{}", hash(self.database.as_bytes()))
    }

    /// Create a new WAL-backed database. Use a dedicated, durable KV namespace.
    /// Work directories are disposable children of the supplied existing path.
    pub async fn create_writer(
        &self,
        term: u32,
        shards: usize,
        kv: Arc<dyn Kv>,
        work: &LocalPath,
    ) -> Result<RemoteDb> {
        self.create_remote(term, shards, kv, work, false).await
    }

    // Only the single root uses conditional replacement. No byte tail,
    // receipts or per-shard KV record exists in direct mode.
    fn object_root(&self) -> Arc<dyn Kv> {
        Arc::new(ObjectKv::new(
            self.store.clone(),
            Path::from("wal/control-v1"),
        ))
    }

    /// Create a writer that stores WAL bytes directly in immutable objects.
    /// Reserve wal/control-v1 outside the database prefix.
    pub async fn create_object_writer(
        &self,
        term: u32,
        shards: usize,
        work: &LocalPath,
    ) -> Result<RemoteDb> {
        self.create_remote(term, shards, self.object_root(), work, true)
            .await
    }

    async fn create_remote(
        &self,
        term: u32,
        shards: usize,
        kv: Arc<dyn Kv>,
        work: &LocalPath,
        direct: bool,
    ) -> Result<RemoteDb> {
        if self.root.as_ref().is_empty()
            || self.root.as_ref() == "wal"
            || self.root.as_ref().starts_with("wal/")
            || shards == 0
            || shards > 1024
        {
            return Err(Error::Invalid);
        }
        kv.check().await?;
        self.check_provider().await?;
        let key = self.wal_key();
        if kv.get(&key).await?.is_some() || !matches!(self.head().await, Err(Error::Empty)) {
            return Err(Error::Stale);
        }
        let dir = tempfile::tempdir_in(work)?;
        let db = Db::open_with(
            dir.path(),
            DbOptions {
                shards,
                policy: manual(),
                ..Default::default()
            },
        )?;
        let native = !direct && kv.capabilities().transactions;
        if native {
            check_transactions(kv.as_ref()).await?;
        }
        let kind = if direct {
            "object"
        } else if native {
            "transactional"
        } else {
            "kv"
        };
        let identity = format!("{kind}/{}", Uuid::new_v4());
        let mut root = Root {
            identity: Some(identity.clone()),
            database: self.database.clone(),
            prefix: self.root.to_string(),
            term,
            owner: Uuid::new_v4().to_string(),
            version: 0,
            manifest: fs::read(dir.path().join("MANIFEST"))?,
            cuts: vec![],
            streams: vec![],
        };
        let mut writers = vec![];
        for _ in 0..shards {
            let name = Uuid::new_v4().to_string();
            writers.push(if direct || native {
                None
            } else {
                let blob = self.stream(&kv, &name);
                root.streams.push(name.clone());
                blob.create(0, TAIL as u64).await?;
                Some(blob.acquire(0).await?)
            });
            root.cuts.push(Cut {
                name,
                end: 0,
                base: None,
                direct: direct.then(ObjectLog::default),
                transactional: native.then(KvLog::default),
            });
        }

        if !kv.compare_exchange(&key, None, root.encode()?).await? {
            return Err(Error::Stale);
        }
        let publisher = self.claim(term, Some(identity)).await?;
        Ok(RemoteDb {
            db,
            dir,
            repo: self.clone(),
            publisher: Arc::new(tokio::sync::Mutex::new(publisher)),
            kv,
            key,
            root,
            writers,
            healthy: true,
            checkpoint_target: 1024.max(shards * 16),
            changes: Arc::new(std::sync::Mutex::new(changes::Changes::new(0))),
            policy: Default::default(),
            checkpointed: std::time::Instant::now(),
            files: Default::default(),
            uploading: Default::default(),
        })
    }

    /// Claim publication first, fence old commit acknowledgments, then branch
    /// every shard at the last atomic cut. Partial uploads are never replayed.
    pub async fn recover_writer(
        &self,
        term: u32,
        kv: Arc<dyn Kv>,
        work: &LocalPath,
    ) -> Result<RemoteDb> {
        self.recover_remote(term, kv, work, false).await
    }

    /// Take over a direct object writer, replaying only the committed directory.
    pub async fn recover_object_writer(&self, term: u32, work: &LocalPath) -> Result<RemoteDb> {
        self.recover_remote(term, self.object_root(), work, true)
            .await
    }

    async fn recover_remote(
        &self,
        term: u32,
        kv: Arc<dyn Kv>,
        work: &LocalPath,
        direct: bool,
    ) -> Result<RemoteDb> {
        kv.check().await?;
        self.check_provider().await?;
        let key = self.wal_key();
        let before = Root::decode(&kv.get(&key).await?.ok_or(Error::Invalid)?)?;
        if before.prefix != self.root.as_ref()
            || before.database != self.database
            || before.term >= term
        {
            return Err(Error::Stale);
        }
        let identity = before.identity.clone().unwrap_or_else(|| key.clone());
        let native = before.transactional();
        if native {
            if direct || !kv.capabilities().transactions {
                return Err(Error::Stale);
            }
            check_transactions(kv.as_ref()).await?;
        }
        if before.cuts.is_empty()
            || before
                .cuts
                .iter()
                .any(|c| c.transactional.is_some() != native)
            || identity.starts_with("object/") != direct
            || before.cuts.iter().any(|cut| cut.direct.is_some() != direct)
        {
            return Err(Error::Stale);
        }
        let publisher = self.claim(term, Some(identity)).await?;
        let single = !direct && !native;
        let children: Vec<_> = before
            .cuts
            .iter()
            .map(|_| Uuid::new_v4().to_string())
            .collect();
        // An old commit may win between reading the root and acquiring it.
        // Retry only while this handle still owns publication.
        let (mut root, claim) = loop {
            let old = kv.get(&key).await?.ok_or(Error::Invalid)?;
            let mut root = Root::decode(&old)?;
            if root.identity != before.identity
                || root.term >= term
                || root.database != self.database
                || root.prefix != self.root.as_ref()
                || root.cuts.len() != children.len()
                || root.version < publisher.head.version
                || self.head().await?.0.owner != publisher.head.owner
            {
                return Err(Error::Stale);
            }
            root.term = term;
            root.owner = publisher.head.owner.clone();
            if single {
                root.streams.extend_from_slice(&children);
            }
            let claim = root.encode()?;
            if kv.compare_exchange(&key, Some(old), claim.clone()).await? {
                break (root, claim);
            }
        };
        let dir = tempfile::tempdir_in(work)?;
        fs::write(dir.path().join("MANIFEST"), &root.manifest)?;
        let mut writers = vec![];
        for (i, (cut, name)) in root.cuts.iter_mut().zip(children).enumerate() {
            let mut file = fs::File::create(wal_path(dir.path(), i))?;
            let mut at = if let Some(image) = &cut.base {
                image.restore(self, dir.path(), i).await?;
                image.lsn
            } else {
                0
            };
            if at > cut.end {
                return Err(Error::Invalid);
            }
            if let Some(log) = &cut.direct {
                if log.bounds() != (at..cut.end) {
                    return Err(Error::Invalid);
                }
                log.copy_range(
                    self.store.as_ref(),
                    &self.root.clone().join("wal-direct-v1"),
                    at..cut.end,
                    &mut file,
                )
                .await?;
                writers.push(None);
                continue;
            }
            if let Some(log) = &mut cut.transactional {
                if log.bounds() != (at..cut.end) {
                    return Err(Error::Invalid);
                }
                log.restore(
                    kv.as_ref(),
                    self.store.as_ref(),
                    &self.root.clone().join("wal-tail-v1"),
                    &mut file,
                )
                .await?;
                writers.push(None);
                continue;
            }
            let blob = self.stream(&kv, &cut.name);
            let bounds = blob.bounds().await?;
            if !bounds.sealed {
                blob.acquire(bounds.epoch).await?.seal().await?;
            }
            let child = blob.fork_prefix(&name, cut.end).await?;
            while at < cut.end {
                let end = at.saturating_add(TAIL as u64).min(cut.end);
                file.write_all(&child.read_range(at..end).await?)?;
                at = end;
            }
            writers.push(Some(child.acquire(0).await?));
            cut.name = name;
        }
        let db = Db::open_with(
            dir.path(),
            DbOptions {
                policy: manual(),
                ..Default::default()
            },
        )?;
        if db.visible() != root.version || db.shard_count() != root.cuts.len() {
            return Err(Error::Invalid);
        }
        for (i, cut) in root.cuts.iter().enumerate() {
            // Opening a native writer adds one EpochFence. Its start must
            // match the restored cut, or recovery dropped part of the log.
            let path = wal_path(dir.path(), i);
            let (_, end) = log_bounds(&path, 0)?;
            let frame = yesno_core::wal::Record::framed_len(8);
            if end.checked_sub(cut.end) != Some(frame as u64) {
                return Err(Error::Invalid);
            }
            let suffix = read_log_range(&path, 0, cut.end, frame)?;
            let Some((record, len)) = yesno_core::wal::Record::decode(&suffix, cut.end)? else {
                return Err(Error::Invalid);
            };
            if len != frame || record.rtype != yesno_core::wal::RecType::EpochFence {
                return Err(Error::Invalid);
            }
        }
        if !kv
            .compare_exchange(&key, Some(claim), root.encode()?)
            .await?
        {
            return Err(Error::Stale);
        }
        let shards = root.cuts.len();
        let version = root.version;
        Ok(RemoteDb {
            db,
            dir,
            repo: self.clone(),
            publisher: Arc::new(tokio::sync::Mutex::new(publisher)),
            kv,
            key,
            root,
            writers,
            healthy: true,
            checkpoint_target: 1024.max(shards * 16),
            changes: Arc::new(std::sync::Mutex::new(changes::Changes::new(version))),
            policy: Default::default(),
            checkpointed: std::time::Instant::now(),
            files: Default::default(),
            uploading: Default::default(),
        })
    }
}

impl RemoteDb {
    fn ready(&self) -> Result<()> {
        if self.healthy {
            Ok(())
        } else {
            Err(Error::Unknown)
        }
    }
    /// Read this handle's acknowledged state. An idle writer can be stale
    /// after takeover until its next commit detects the fence.
    pub fn snapshot(&self) -> Result<Snapshot> {
        self.ready()?;
        Ok(self.db.snapshot()?)
    }
    /// Start the next direct or transactional commit with a checkpoint when the total
    /// directory reaches this many objects. Defaults to max(1024, 16 * shards).
    /// This local scheduling option must be set again after recovery.
    pub fn set_object_checkpoint_target(&mut self, target: std::num::NonZeroUsize) {
        self.checkpoint_target = target.get();
    }

    /// Commit one atomic batch. Treat any error as an uncertain outcome.
    pub async fn commit(&mut self, changes: &[Change]) -> Result<u64> {
        self.ready()?;
        // Bound the direct directory between commits. A single large group
        // may temporarily overshoot this target. Never drop a live reference.
        if self.objects() >= self.checkpoint_target {
            self.checkpoint_wal().await?;
        }
        self.commit_batch(changes).await
    }
    /// Log objects that the root references.
    fn objects(&self) -> usize {
        self.root
            .cuts
            .iter()
            .map(|c| {
                c.direct.as_ref().map_or(0, ObjectLog::objects)
                    + c.transactional.as_ref().map_or(0, KvLog::objects)
            })
            .sum()
    }
    async fn commit_batch(&mut self, changes: &[Change]) -> Result<u64> {
        self.ready()?;
        if changes
            .iter()
            .any(|c| matches!(c, Change::Insert(_, u64::MAX) | Change::Remove(_, u64::MAX)))
        {
            return Err(Error::Invalid);
        }
        self.enforce_policy().await?;
        self.healthy = false;
        let old = self.root.encode()?;
        let mut batch = self.db.batch();
        for change in changes {
            match *change {
                Change::Insert(k, v) => batch.insert(k, v),
                Change::Remove(k, v) => batch.remove(k, v),
                Change::Delete(k) => batch.delete_key(k),
                Change::Store(k, ref set) => batch.store_set(k, set),
            };
        }
        for (i, cut) in self.root.cuts.iter().enumerate() {
            self.db.retention_floor().observe(i as u32, cut.end);
        }
        batch.commit()?;
        // Before any snapshot can see it. Taking one needs this borrow back.
        self.changes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .record(self.db.visible(), changes);
        let tx = self.upload_logs().await?;
        self.root.version = self.db.visible();
        self.install(old, tx).await?;
        Ok(self.root.version)
    }
    async fn upload_logs(&mut self) -> Result<Transaction> {
        if self.root.transactional() {
            return self.stage_tails(false).await;
        }
        use futures::StreamExt;
        let dir = self.dir.path();
        let store = self.repo.store.as_ref();
        let prefix = &self.repo.root.clone().join("wal-direct-v1");
        // Bounded parallel writes prepare independent shards. Only install
        // publishes the cut, so an interrupted fan-out never advances it.
        let jobs: Vec<_> = self
            .root
            .cuts
            .iter_mut()
            .zip(&self.writers)
            .enumerate()
            .map(|(i, (cut, writer))| async move {
                let path = wal_path(dir, i);
                let (base, end) = log_bounds(&path, cut.end)?;
                if base > cut.end || end < cut.end {
                    return Err(Error::Invalid);
                }
                while cut.end < end {
                    let limit = if cut.direct.is_some() { TARGET } else { TAIL };
                    let bytes = read_log_range(&path, cut.end, cut.end, limit)?;
                    if bytes.is_empty() || bytes.len() as u64 > end - cut.end {
                        return Err(Error::Invalid);
                    }
                    if let Some(log) = &mut cut.direct {
                        cut.end = log.append(store, prefix, cut.end, bytes).await?;
                        continue;
                    }
                    let writer = writer.as_ref().ok_or(Error::Invalid)?;
                    let mut range = writer.append(cut.end, cut.end, &bytes).await;
                    if matches!(range, Err(yesno_blob::Error::Full)) {
                        writer.offload().await?;
                        range = writer.append(cut.end, cut.end, &bytes).await;
                    }
                    cut.end = range?.end;
                }
                Ok(())
            })
            .collect();
        let mut jobs = futures::stream::iter(jobs).buffer_unordered(8);
        while let Some(result) = jobs.next().await {
            result?;
        }
        Ok(Transaction::default())
    }

    async fn stage_tails(&mut self, flush: bool) -> Result<Transaction> {
        let mut tx = Transaction::default();
        let prefix = self.repo.root.clone().join("wal-tail-v1");
        for (i, cut) in self.root.cuts.iter_mut().enumerate() {
            let log = cut.transactional.as_mut().ok_or(Error::Invalid)?;
            let bytes = if flush {
                Vec::new()
            } else {
                let path = wal_path(self.dir.path(), i);
                let (base, end) = log_bounds(&path, cut.end)?;
                if base > cut.end || end < cut.end {
                    return Err(Error::Invalid);
                }
                if end == cut.end {
                    continue;
                }
                let len = usize::try_from(end - cut.end).map_err(|_| Error::Invalid)?;
                let data = read_log_range(&path, cut.end, cut.end, len)?;
                if data.len() != len {
                    return Err(Error::Invalid);
                }
                data
            };
            cut.end = log
                .stage(
                    &mut tx,
                    self.repo.store.as_ref(),
                    &prefix,
                    cut.end,
                    bytes,
                    if flush { 0 } else { TAIL },
                )
                .await?;
        }
        Ok(tx)
    }

    async fn install(&mut self, old: Vec<u8>, mut tx: Transaction) -> Result<()> {
        let next = self.root.encode()?;
        if self.root.transactional() {
            // The expected root includes the owning term and all old offsets.
            // Never acknowledge a lost barrier via a potentially unsynced GET.
            tx.conditions
                .push(Condition::ValueEquals(self.key.clone(), old));
            tx.mutations.push(Mutation::Put(self.key.clone(), next));
            match self.kv.transact(tx).await {
                Ok(TransactionOutcome::Applied(receipt)) => {
                    self.kv.sync(receipt).await.map_err(|_| Error::Unknown)?
                }
                Ok(TransactionOutcome::Conflict) => return Err(Error::Stale),
                Err(_) => return Err(Error::Unknown),
            }
            self.healthy = true;
            return Ok(());
        }
        match self
            .kv
            .compare_exchange(&self.key, Some(old), next.clone())
            .await
        {
            Ok(true) => {}
            Ok(false) => return Err(Error::Stale),
            Err(_) => {
                if self.kv.get(&self.key).await?.as_ref() != Some(&next) {
                    return Err(Error::Unknown);
                }
            }
        }
        self.healthy = true;
        Ok(())
    }
    /// Repack published data or replace damaged payloads using the native Db.
    pub async fn compact(&mut self) -> Result<Published> {
        let snapshot = self.snapshot()?;
        self.publisher.lock().await.compact(&snapshot).await
    }
    /// Start object-only reclamation for the shared checkpoint namespace.
    pub async fn mark(&mut self) -> Result<Sweep> {
        self.ready()?;
        self.publisher.lock().await.mark().await
    }
    /// Move current tails to immutable storage without changing the cut.
    pub async fn offload(&mut self) -> Result<()> {
        self.ready()?;
        if self.root.transactional() {
            let old = self.root.encode()?;
            self.healthy = false;
            let tx = self.stage_tails(true).await?;
            return self.install(old, tx).await;
        }
        for w in self.writers.iter().flatten() {
            w.offload().await?;
        }
        Ok(())
    }
    /// Capture now, then upload without borrowing the writer. The caller
    /// can run this future on a separate task and keep committing batches.
    pub fn prepare_publication(
        &self,
    ) -> Result<impl std::future::Future<Output = Result<Published>> + Send + 'static> {
        let snapshot = self.snapshot()?;
        let publisher = self.publisher.clone();
        let changes = self.changes.clone();
        Ok(async move {
            publisher
                .lock()
                .await
                .publish_changes(&snapshot, &changes)
                .await
        })
    }
    /// Publish a read-only checkpoint. The actual publication only uses objects.
    pub async fn publish(&mut self) -> Result<Published> {
        self.prepare_publication()?.await
    }
}
