//! Read-only logical checkpoints shared by independent readers. One publication
//! spans every shard of one pinned snapshot. Only a conditional HEAD write can
//! make uploaded objects visible. Give each database its own object prefix.
//! The optional WAL adapter has no role in discovery or snapshot reads.
//!
//! A local writer can publish without enabling the WAL feature.
//! ```
//! # #[tokio::main(flavor="current_thread")]
//! # async fn main() -> yesno_object::Result<()> {
//! use std::{sync::Arc, time::Duration};
//! use object_store::{memory::InMemory, path::Path};
//! use yesno_object::Repository;
//!
//! let repo = Repository::new(Arc::new(InMemory::new()), Path::from("sets"), "demo".into());
//! let db = yesno_core::Db::new();
//! db.insert(7, 42)?;
//! let mut writer = repo.publisher(1).await?;
//! writer.publish(&db.snapshot()?).await?;
//! let reader = repo.refreshing(Duration::from_secs(1)).await?;
//! let view = reader.snapshot().await?;
//! assert!(view.contains(7, 42).await?);
//! # Ok(())
//! # }
//! ```
#![forbid(unsafe_code)]

use object_store::{path::Path, ObjectStore, ObjectStoreExt, PutMode, UpdateVersion};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use uuid::Uuid;
use yesno_core::{container::codec, stream::ChunkStream, Snapshot};

/// Fail closed on incomplete generations and conditional write failures.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The group worker stopped before processing this request.
    #[cfg(feature = "wal")]
    #[error("group commit worker closed")]
    Closed,
    /// Provider failures, including conditional conflicts.
    #[error(transparent)]
    Store(#[from] object_store::Error),
    /// Failed to read or decode a local container.
    #[error(transparent)]
    Core(#[from] yesno_core::CodecError),
    /// Invalid serialized metadata.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// The database identity or publication order did not match.
    #[error("wrong database, term, or stale version")]
    Stale,
    /// Checksum, format or range validation failed.
    #[error("invalid checkpoint")]
    Invalid,
    /// Read-back could not establish the outcome of a conditional write.
    #[error("unknown publication outcome, reload before continuing")]
    Unknown,
    /// Shared refresh timed out or is in a short retry backoff.
    #[error("refresh unavailable")]
    Unavailable,
    /// A stale conditional write succeeded on the provider.
    #[error("object service ignored conditional writes")]
    UnsafeProvider,
    /// The remote retention window elapsed. Reacquire a view.
    #[error("snapshot expired")]
    Expired,
    /// No publication yet.
    #[error("no checkpoint published")]
    Empty,
    /// Failure in the optional WAL service.
    #[cfg(feature = "wal")]
    #[error(transparent)]
    Blob(#[from] yesno_blob::Error),
    /// Scratch database or KV operation failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
/// A storage operation result.
pub type Result<T> = std::result::Result<T, Error>;

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
#[derive(Clone, Serialize, Deserialize)]
struct Head {
    format: u32,
    owner: String,
    barrier: String,
    wal: Option<String>,
    logical: Hex<16>,
    database: String,
    term: u32,
    generation: u64,
    version: u64,
    manifest: String,
    digest: String,
}
// Format 2 split the manifest into pages. Format 1 was never deployed.
const FORMAT: u32 = 2;

/// Object-only access to one named database. Use a unique, stable database
/// identity across restarts. Never repurpose an existing prefix.
#[derive(Clone)]
pub struct Repository {
    cache: Arc<cache::Cache>,
    store: Arc<dyn ObjectStore>,
    root: Path,
    database: String,
}
impl Repository {
    /// Bind storage without writing anything.
    pub fn new(store: Arc<dyn ObjectStore>, root: Path, database: String) -> Self {
        Self {
            cache: Arc::new(cache::Cache::new(4 * TARGET)),
            store,
            root,
            database,
        }
    }
    fn path(&self, id: &str) -> Path {
        if id == "HEAD" {
            self.root.clone().join(id)
        } else {
            self.root.clone().join("objects-v1").join(id)
        }
    }
    async fn head(&self) -> Result<(Head, UpdateVersion)> {
        let r = match self.store.get(&self.path("HEAD")).await {
            Err(object_store::Error::NotFound { .. }) => return Err(Error::Empty),
            other => other?,
        };
        let tag = UpdateVersion {
            e_tag: r.meta.e_tag.clone(),
            version: r.meta.version.clone(),
        };
        let head: Head = serde_json::from_slice(&r.bytes().await?)?;
        if head.format != FORMAT || head.database != self.database {
            return Err(Error::Stale);
        }
        Ok((head, tag))
    }
    async fn put(&self, name: &str, data: Vec<u8>) -> Result<()> {
        let path = self.path(name);
        let data = bytes::Bytes::from(data);
        if let Err(e) = self
            .store
            .put_opts(&path, data.clone().into(), PutMode::Create.into())
            .await
        {
            // The original PUT may have landed before the transport failed.
            let Ok(obj) = self.store.get(&path).await else {
                return Err(e.into());
            };
            if obj.bytes().await? != data {
                return Err(e.into());
            }
        }
        Ok(())
    }
    async fn commit(&self, h: &Head, mode: PutMode) -> Result<UpdateVersion> {
        let bytes = serde_json::to_vec(h)?;
        match self
            .store
            .put_opts(&self.path("HEAD"), bytes.clone().into(), mode.into())
            .await
        {
            Ok(tag) if tag.e_tag.is_some() || tag.version.is_some() => Ok(tag.into()),
            _ => match self.head().await {
                Ok((found, tag))
                    if serde_json::to_vec(&found)? == bytes
                        && (tag.e_tag.is_some() || tag.version.is_some()) =>
                {
                    Ok(tag)
                }
                Ok((prior, _)) if prior.owner == h.owner || prior.term < h.term => {
                    Err(Error::Unknown)
                }
                Ok(_) => Err(Error::Stale),
                Err(_) => Err(Error::Unknown),
            },
        }
    }
    /// Observe the current owner term. Writer authorization and term selection
    /// belong to the embedding service.
    pub async fn term(&self) -> Result<u32> {
        Ok(self.head().await?.0.term)
    }
    /// Claim a strictly higher term before accepting writes. This fences the
    /// old owner even before the first new generation is published.
    pub async fn publisher(&self, term: u32) -> Result<Publisher> {
        self.check_provider().await?;
        self.claim(term, None).await
    }
    // Probe only on the writer path. Readers need GET alone, including
    // during takeover. A unique temporary key avoids disturbing other probes.
    async fn check_provider(&self) -> Result<()> {
        let path = self.root.clone().join(format!("probe-{}", Uuid::new_v4()));
        let put =
            |mode: PutMode, v: &'static str| self.store.put_opts(&path, v.into(), mode.into());
        let initial = put(PutMode::Create, "a").await?;
        let stale = PutMode::Update(initial.into());
        put(stale.clone(), "b").await?;
        for mode in [stale, PutMode::Create] {
            match put(mode, "c").await {
                Err(
                    object_store::Error::AlreadyExists { .. }
                    | object_store::Error::Precondition { .. },
                ) => {}
                Err(e) => return Err(e.into()),
                Ok(_) => return Err(Error::UnsafeProvider),
            }
        }
        let _ = self.store.delete(&path).await;
        Ok(())
    }
    async fn claim(&self, term: u32, wal: Option<String>) -> Result<Publisher> {
        let (mut h, mode) = match self.head().await {
            Ok((h, t))
                if h.wal == wal && h.term < term && (t.e_tag.is_some() || t.version.is_some()) =>
            {
                (h, PutMode::Update(t))
            }
            Ok(_) => return Err(Error::Stale),
            Err(Error::Empty) => {
                // Never silently reinitialize a prefix after losing its pointer.
                use futures::TryStreamExt;
                let mut existing = self.store.list(Some(&self.root));
                while let Some(item) = existing.try_next().await? {
                    let probe = item
                        .location
                        .filename()
                        .and_then(|v| v.strip_prefix("probe-"))
                        .is_some_and(|id| Uuid::parse_str(id).is_ok());
                    if !probe {
                        return Err(Error::Invalid);
                    }
                }
                (
                    Head {
                        format: FORMAT,
                        database: self.database.clone(),
                        term,
                        owner: String::new(),
                        barrier: String::new(),
                        wal: wal.clone(),
                        logical: Hex([0; 16]),
                        version: 0,
                        generation: 0,
                        manifest: String::new(),
                        digest: String::new(),
                    },
                    PutMode::Create,
                )
            }
            Err(e) => return Err(e),
        };
        h.term = term;
        h.owner = Uuid::new_v4().to_string();
        let tag = self.commit(&h, mode).await?;
        Ok(Publisher {
            repo: self.clone(),
            head: h,
            tag,
            manifest: None,
        })
    }
}

/// Single-writer publication handle. A takeover requires a higher term.
pub struct Publisher {
    repo: Repository,
    head: Head,
    tag: UpdateVersion,
    // Always the manifest of `head`. Loaded on first use after a claim.
    manifest: Option<Manifest>,
}
/// Transfer statistics for one successful publication.
#[derive(Default, Debug)]
pub struct Published {
    /// Monotonic publication number.
    pub generation: u64,
    /// Visible database commit version.
    pub version: u64,
    /// Newly uploaded payload bytes.
    pub bytes: u64,
    /// Newly created payload objects.
    pub segments: u64,
    /// Newly uploaded manifest bytes, including the root.
    pub metadata_bytes: u64,
    /// Local chunks read to find the changes.
    pub scanned: u64,
}
// Bound individual uploads while grouping adjacent chunks for range reads.
const TARGET: usize = 4 * 1024 * 1024;
// Let other tasks run between this many encoded chunks of a long scan.
const YIELD: u64 = 64;

enum Scope {
    /// Read everything and reuse the published payloads that still match.
    Scan,
    /// Read everything and write it all again.
    Rewrite,
    /// Read only these chunks, or whole keys where the prefix is absent.
    #[cfg(feature = "wal")]
    Changed(Vec<(u64, Option<u64>)>),
}

// Pack encoded chunks into segments and collect their directory entries.
struct Packer<'a> {
    repo: &'a Repository,
    previous: &'a Manifest,
    segment: Uuid,
    data: Vec<u8>,
    edits: Edits,
    stats: Published,
}
impl Packer<'_> {
    async fn add(&mut self, key: u64, mut stream: impl ChunkStream) -> Result<()> {
        while let Some((prefix, c)) = stream.next_chunk()? {
            self.stats.scanned += 1;
            if self.stats.scanned.is_multiple_of(YIELD) {
                tokio::task::yield_now().await;
            }
            let bytes = codec::encode(&c);
            let digest = manifest::digest(&bytes);
            let kind = c.kind() as u8;
            let prior = self.previous.find((key, prefix));
            if let Some(prior) =
                prior.filter(|p| p.kind == kind && p.card == c.len() && p.digest == digest)
            {
                self.edits.chunks.push(prior.clone());
                continue;
            }
            // A local checkpoint can change the encoding but not the values.
            let mut logical = Sha256::new();
            logical.update(key.to_le_bytes());
            logical.update(prefix.to_le_bytes());
            logical.update(c.len().to_le_bytes());
            logical.update(c.iter().flat_map(u16::to_le_bytes).collect::<Vec<_>>());
            let full: [u8; 32] = logical.finalize().into();
            let logical = std::array::from_fn(|i| full[i]);
            if let Some(prior) = prior.filter(|p| p.logical == logical && p.card == c.len()) {
                self.edits.chunks.push(prior.clone());
                continue;
            }
            if self.data.len() + bytes.len() > TARGET {
                let (id, data) = self.finish();
                self.repo.put(&id.to_string(), data).await?;
            }
            self.edits.chunks.push(Chunk {
                key,
                prefix,
                kind,
                card: c.len(),
                logical,
                digest,
                segment: self.segment,
                offset: self.data.len() as u32,
                len: bytes.len() as u32,
            });
            self.data.extend(bytes);
        }
        Ok(())
    }
    fn finish(&mut self) -> (Uuid, Vec<u8>) {
        self.stats.segments += 1;
        self.stats.bytes += self.data.len() as u64;
        let id = std::mem::replace(&mut self.segment, Uuid::new_v4());
        (id, std::mem::take(&mut self.data))
    }
}

impl Publisher {
    /// Publish all keys at the snapshot's global watermark. The caller must
    /// supply a snapshot from the database and leadership term bound above.
    /// This reads the whole snapshot to find what changed. A remote WAL writer
    /// knows its changes and avoids that.
    pub async fn publish(&mut self, snapshot: &Snapshot) -> Result<Published> {
        self.write(snapshot, Scope::Scan).await
    }
    /// Rewrite every live payload and manifest page from the local source. This
    /// repairs missing objects and packs live chunks into consecutive segments.
    pub async fn compact(&mut self, snapshot: &Snapshot) -> Result<Published> {
        self.write(snapshot, Scope::Rewrite).await
    }
    /// Publish using a record of every change that the snapshot can contain.
    #[cfg(feature = "wal")]
    async fn publish_changes(
        &mut self,
        snapshot: &Snapshot,
        changes: &std::sync::Mutex<changes::Changes>,
    ) -> Result<Published> {
        let lock = || changes.lock().unwrap_or_else(|e| e.into_inner());
        // The record may already include commits after the snapshot. Reading
        // those chunks at the older version is harmless.
        let known = lock().after(self.head.version);
        let scope = match known {
            Some(list) if self.head.generation != 0 => Scope::Changed(list),
            _ => Scope::Scan,
        };
        let published = self.write(snapshot, scope).await?;
        lock().forget(published.version);
        Ok(published)
    }
    /// The manifest of the current generation, or an empty one before it.
    async fn current(&mut self) -> Result<Manifest> {
        if self.manifest.is_none() {
            self.manifest = Some(match self.head.generation {
                0 => Manifest::default(),
                _ => self.repo.manifest(&self.head, None).await?,
            });
        }
        Ok(self.manifest.clone().unwrap_or_default())
    }
    async fn write(&mut self, snapshot: &Snapshot, scope: Scope) -> Result<Published> {
        let version = snapshot.version();
        if version < self.head.version {
            return Err(Error::Stale);
        }
        let generation = self.head.generation.checked_add(1).ok_or(Error::Invalid)?;
        // A rewrite must also work when the published manifest is damaged.
        let previous = match scope {
            Scope::Rewrite => Manifest::default(),
            _ => self.current().await?,
        };
        let mut packer = Packer {
            repo: &self.repo,
            previous: &previous,
            segment: Uuid::new_v4(),
            data: vec![],
            edits: Edits::default(),
            stats: Published {
                generation,
                version,
                ..Default::default()
            },
        };
        match scope {
            Scope::Scan | Scope::Rewrite => {
                packer.edits.ranges.push(((0, 0), (u64::MAX, u64::MAX)));
                for key in snapshot.keys()? {
                    packer.add(key, snapshot.key_stream(key)?).await?;
                }
            }
            #[cfg(feature = "wal")]
            Scope::Changed(list) => {
                for (key, prefix) in list {
                    let (range, stream) = match prefix {
                        Some(p) => ((p, p), snapshot.key_stream_prefix_range(key, p, p + 1)?),
                        None => ((0, u64::MAX), snapshot.key_stream(key)?),
                    };
                    packer.edits.ranges.push(((key, range.0), (key, range.1)));
                    packer.add(key, stream).await?;
                }
            }
        }
        let mut uploads = vec![];
        if !packer.data.is_empty() {
            uploads.push(packer.finish());
        }
        let Packer {
            edits, mut stats, ..
        } = packer;
        let (manifest, pages) = previous.edit(edits)?;
        let logical = manifest.logical();
        if self.head.generation != 0 && self.head.version == version && self.head.logical != logical
        {
            return Err(Error::Stale);
        }
        let root = manifest.root(&self.repo.database, generation, version);
        let name = Uuid::new_v4();
        let h = Head {
            logical,
            generation,
            version,
            manifest: name.to_string(),
            digest: hash(&root),
            ..self.head.clone()
        };
        for (_, bytes) in &pages {
            stats.metadata_bytes += bytes.len() as u64;
        }
        stats.metadata_bytes += root.len() as u64;
        uploads.extend(pages);
        uploads.push((name, root));
        // Nothing refers to these objects until HEAD does, so their order does
        // not matter. All of them must be durable before it moves.
        let repo = &self.repo;
        let jobs: Vec<_> = uploads
            .into_iter()
            .map(|(id, data)| async move { repo.put(&id.to_string(), data).await })
            .collect();
        use futures::{StreamExt, TryStreamExt};
        futures::stream::iter(jobs)
            .buffer_unordered(manifest::TRANSFERS)
            .try_collect::<()>()
            .await?;
        self.tag = self
            .repo
            .commit(&h, PutMode::Update(self.tag.clone()))
            .await?;
        self.head = h;
        self.manifest = Some(manifest);
        Ok(stats)
    }
}

#[cfg(feature = "wal")]
mod changes;
mod manifest;
use manifest::{Chunk, Edits, Hex, Manifest};
mod cache;
mod reader;
pub use reader::{Reader, RefreshingReader, View};

mod gc;
pub use gc::Sweep;

#[cfg(feature = "wal")]
pub mod wal;
