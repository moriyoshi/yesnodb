//! Single-key CAS baseline with optional atomic multi-key transactions.
//! FileKv is a local reference implementation for restart and failure tests.

use async_trait::async_trait;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Write},
    path::PathBuf,
};

/// Optional capabilities beyond a durable single-key compare-and-swap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    /// All conditions and mutations, including append, across distinct keys.
    pub transactions: bool,
    /// Batch reads observe a single point in time.
    pub atomic_reads: bool,
    /// Length and range operations avoid fetching the whole value.
    pub native_ranges: bool,
}

/// A predicate on the pre-transaction snapshot.
#[derive(Debug, Clone)]
pub enum Condition {
    /// An absent key differs from a present empty string.
    Missing(String),
    /// Require any stored value.
    Exists(String),
    /// Require exact binary equality.
    ValueEquals(String, Vec<u8>),
    /// Require a present value of this many bytes.
    LengthEquals(String, u64),
}

/// One binary mutation. A transaction may target each key only once.
#[derive(Debug, Clone)]
pub enum Mutation {
    /// Create or replace.
    Put(String, Vec<u8>),
    /// Append raw bytes, creating an absent value.
    Append(String, Vec<u8>),
    /// Remove if present.
    Delete(String),
}

/// Check every condition before applying any mutation. Submit at least one
/// mutation. Unsupported transactions must fail without issuing any writes.
#[derive(Default, Debug)]
pub struct Transaction {
    /// All predicates must hold simultaneously.
    pub conditions: Vec<Condition>,
    /// Atomic writes on distinct keys.
    pub mutations: Vec<Mutation>,
}

impl Transaction {
    /// Reject ambiguous ordering or empty transactions before sending data.
    pub fn validate(&self) -> io::Result<()> {
        let mut seen = std::collections::HashSet::new();
        if self.mutations.is_empty()
            || self.mutations.iter().any(|m| {
                let (Mutation::Put(k, _) | Mutation::Append(k, _) | Mutation::Delete(k)) = m;
                !seen.insert(k)
            })
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(())
    }
}

/// A backend-owned durability barrier. The future can capture a connection
/// or commit position. Dropping this receipt never rolls back a write.
#[must_use = "await Kv::sync before acknowledging a transaction"]
pub struct CommitReceipt(futures::future::BoxFuture<'static, io::Result<()>>);
impl CommitReceipt {
    /// Bind a transaction to the backend context that performed it.
    pub fn new(
        barrier: impl std::future::Future<Output = io::Result<()>> + Send + 'static,
    ) -> Self {
        Self(Box::pin(barrier))
    }
    /// Use when a successful write already includes durable synchronization.
    pub fn durable() -> Self {
        Self::new(async { Ok(()) })
    }
}

/// A conflict is definite. Transport and synchronization errors are ambiguous.
#[must_use]
pub enum TransactionOutcome {
    /// No mutation was performed.
    Conflict,
    /// Changes are visible. Await the barrier before acknowledging durability.
    Applied(CommitReceipt),
}

/// A linearizable key/value store. A failed operation can have taken effect.
/// Capabilities must remain stable over the lifetime of a handle. Reads
/// used for recovery must return durable values. A successful compare_exchange
/// includes its durability barrier. For transact, InvalidInput and Unsupported
/// mean no changes. Other errors, including failed sync, require reconciliation.
#[async_trait]
pub trait Kv: Send + Sync {
    /// The default implementation supports only a single conditional Put.
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    /// Ordered lookups. Only atomic when advertised by the adapter.
    async fn get_many(&self, keys: &[String]) -> io::Result<Vec<Option<Vec<u8>>>> {
        let mut values = Vec::with_capacity(keys.len());
        for key in keys {
            values.push(self.get(key).await?);
        }
        Ok(values)
    }
    /// Length in bytes, distinguishing a missing value from an empty one.
    async fn len(&self, key: &str) -> io::Result<Option<u64>> {
        Ok(self.get(key).await?.map(|v| v.len() as u64))
    }
    /// Half-open range clipped to the value. Reject reversed bounds.
    async fn get_range(
        &self,
        key: &str,
        range: std::ops::Range<u64>,
    ) -> io::Result<Option<Vec<u8>>> {
        if range.start > range.end {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(self.get(key).await?.map(|v| {
            let n = v.len() as u64;
            v[range.start.min(n) as usize..range.end.min(n) as usize].to_vec()
        }))
    }
    /// Conditional transaction. CAS-only stores accept Missing or ValueEquals
    /// followed by one Put on the same key. No sequential emulation.
    async fn transact(&self, mut tx: Transaction) -> io::Result<TransactionOutcome> {
        tx.validate()?;
        let unsupported = || io::Error::from(io::ErrorKind::Unsupported);
        if tx.conditions.len() != 1 || tx.mutations.len() != 1 {
            return Err(unsupported());
        }
        let Some(Mutation::Put(key, value)) = tx.mutations.pop() else {
            return Err(unsupported());
        };
        let expected = match tx.conditions.pop() {
            Some(Condition::Missing(k)) if k == key => None,
            Some(Condition::ValueEquals(k, v)) if k == key => Some(v),
            _ => return Err(unsupported()),
        };
        Ok(if self.compare_exchange(&key, expected, value).await? {
            TransactionOutcome::Applied(CommitReceipt::durable())
        } else {
            TransactionOutcome::Conflict
        })
    }
    /// Wait for the durability policy of the originating backend.
    async fn sync(&self, receipt: CommitReceipt) -> io::Result<()> {
        receipt.0.await
    }
    /// Check provider capabilities before fencing an active writer. Native
    /// transactional implementations can rely on their existing guarantees.
    async fn check(&self) -> io::Result<()> {
        Ok(())
    }
    /// Durably remove a key that nothing will ever use again. Succeeds if it
    /// is absent. Adapters without transactions need their own version.
    async fn delete(&self, key: &str) -> io::Result<()> {
        let tx = Transaction {
            conditions: vec![],
            mutations: vec![Mutation::Delete(key.into())],
        };
        match self.transact(tx).await? {
            TransactionOutcome::Applied(receipt) => self.sync(receipt).await,
            TransactionOutcome::Conflict => Err(io::Error::other("unconditional delete refused")),
        }
    }
    /// Return a consistent value, or None for an unused key.
    async fn get(&self, key: &str) -> io::Result<Option<Vec<u8>>>;
    /// Atomically compare the full value and durably replace it on equality.
    async fn compare_exchange(
        &self,
        key: &str,
        expected: Option<Vec<u8>>,
        next: Vec<u8>,
    ) -> io::Result<bool>;
}

/// A file per key on a local filesystem supporting locks, atomic rename and
/// directory sync. Point all handles at the same existing private directory.
pub struct FileKv(PathBuf);
impl FileKv {
    /// Bind to a directory. The caller owns provisioning it durably.
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self(directory.into())
    }
    fn path(&self, key: &str) -> PathBuf {
        self.0.join(format!("{:x}", Sha256::digest(key)))
    }
}
fn load(path: &std::path::Path) -> io::Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(data) => Ok(Some(data)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
#[async_trait]
impl Kv for FileKv {
    // Keep the empty lock file. Another handle may be waiting on it.
    async fn delete(&self, key: &str) -> io::Result<()> {
        let path = self.path(key);
        let dir = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let lock = File::options()
                .create(true)
                .append(true)
                .open(path.with_extension("lock"))?;
            lock.lock()?;
            match std::fs::remove_file(&path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
            File::open(dir)?.sync_all()
        })
        .await?
    }
    async fn get(&self, key: &str) -> io::Result<Option<Vec<u8>>> {
        let path = self.path(key);
        let dir = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let lock = File::options()
                .create(true)
                .append(true)
                .open(path.with_extension("lock"))?;
            lock.lock_shared()?;
            // A writer could have died between rename and directory sync.
            // A receipt returned on retry must itself be durable.
            File::open(dir)?.sync_all()?;
            load(&path)
        })
        .await?
    }
    async fn compare_exchange(
        &self,
        key: &str,
        expected: Option<Vec<u8>>,
        next: Vec<u8>,
    ) -> io::Result<bool> {
        let path = self.path(key);
        let dir = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let lock = File::options()
                .create(true)
                .append(true)
                .open(path.with_extension("lock"))?;
            lock.lock()?;
            if load(&path)? != expected {
                return Ok(false);
            }
            let mut file = tempfile::NamedTempFile::new_in(&dir)?;
            file.write_all(&next)?;
            file.as_file().sync_all()?;
            file.persist(path).map_err(|e| e.error)?;
            File::open(dir)?.sync_all()?;
            Ok(true)
        })
        .await?
    }
}

/// Remote KV adapter for strongly consistent object services that support
/// conditional creation and replacement. Use an exclusive prefix. Each update
/// incurs a read and a conditional write, so batch small appends before use.
/// Services without version tokens must reject overwrites.
pub struct ObjectKv {
    store: std::sync::Arc<dyn object_store::ObjectStore>,
    root: object_store::path::Path,
    checked: tokio::sync::OnceCell<()>,
}
impl ObjectKv {
    /// Bind a dedicated KV prefix separate from both segments and checkpoints.
    pub fn new(
        store: std::sync::Arc<dyn object_store::ObjectStore>,
        root: object_store::path::Path,
    ) -> Self {
        Self {
            store,
            root,
            checked: tokio::sync::OnceCell::new(),
        }
    }
    fn path(&self, key: &str) -> object_store::path::Path {
        self.root.clone().join(format!("{:x}", Sha256::digest(key)))
    }
    // Some compatible endpoints accept conditional headers but ignore them.
    // Exercise both operations once per adapter before touching a real key.
    async fn probe(&self) -> io::Result<()> {
        use object_store::{Error, ObjectStoreExt, PutMode};
        let path = self
            .root
            .clone()
            .join(format!("probe-{}", uuid::Uuid::new_v4()));
        let put =
            |mode: PutMode, v: &'static str| self.store.put_opts(&path, v.into(), mode.into());
        let initial = put(PutMode::Create, "a").await.map_err(io::Error::other)?;
        let stale = PutMode::Update(initial.into());
        put(stale.clone(), "b").await.map_err(io::Error::other)?;
        for mode in [stale, PutMode::Create] {
            match put(mode, "c").await {
                Err(Error::AlreadyExists { .. } | Error::Precondition { .. }) => {}
                Err(e) => return Err(io::Error::other(e)),
                Ok(_) => return Err(io::Error::other("KV service ignored conditional write")),
            }
        }
        let _ = self.store.delete(&path).await;
        Ok(())
    }
    async fn read(&self, key: &str) -> io::Result<Option<(Vec<u8>, object_store::UpdateVersion)>> {
        use object_store::ObjectStoreExt;
        let obj = match self.store.get(&self.path(key)).await {
            Ok(obj) => obj,
            Err(object_store::Error::NotFound { .. }) => return Ok(None),
            Err(e) => return Err(io::Error::other(e)),
        };
        let tag = object_store::UpdateVersion {
            e_tag: obj.meta.e_tag.clone(),
            version: obj.meta.version.clone(),
        };
        Ok(Some((
            obj.bytes().await.map_err(io::Error::other)?.to_vec(),
            tag,
        )))
    }
}
#[async_trait]
impl Kv for ObjectKv {
    async fn delete(&self, key: &str) -> io::Result<()> {
        use object_store::ObjectStoreExt;
        match self.store.delete(&self.path(key)).await {
            Ok(()) | Err(object_store::Error::NotFound { .. }) => Ok(()),
            Err(e) => Err(io::Error::other(e)),
        }
    }
    async fn check(&self) -> io::Result<()> {
        self.checked
            .get_or_try_init(|| self.probe())
            .await
            .map(|_| ())
    }
    async fn get(&self, key: &str) -> io::Result<Option<Vec<u8>>> {
        self.read(key)
            .await?
            .map(|(v, _)| {
                v.get(16..)
                    .map(<[u8]>::to_vec)
                    .ok_or_else(|| io::Error::other("truncated KV envelope"))
            })
            .transpose()
    }
    async fn compare_exchange(
        &self,
        key: &str,
        expected: Option<Vec<u8>>,
        next: Vec<u8>,
    ) -> io::Result<bool> {
        use object_store::PutMode;
        self.check().await?;
        let mode = match (expected, self.read(key).await?) {
            (None, None) => PutMode::Create,
            (Some(old), Some((current, tag))) if current.get(16..) == Some(&old[..]) => {
                if tag.e_tag.is_none() && tag.version.is_none() {
                    return Err(io::Error::other("KV requires conditional update tokens"));
                }
                PutMode::Update(tag)
            }
            _ => return Ok(false),
        };
        // Two acquisitions of the same epoch can propose identical values.
        // Only the attempt nonce distinguishes their outcomes after a lost PUT.
        let attempt = uuid::Uuid::new_v4();
        let mut value = attempt.as_bytes().to_vec();
        value.extend(next);
        match self
            .store
            .put_opts(&self.path(key), value.into(), mode.into())
            .await
        {
            Ok(_) => Ok(true),
            Err(e) => match self.read(key).await? {
                Some((bytes, _)) if bytes.starts_with(attempt.as_bytes()) => Ok(true),
                _ => Err(io::Error::other(e)),
            },
        }
    }
}
