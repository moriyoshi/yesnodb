//! Single-writer append-only bytes for a WAL. ObjectLog stages immutable
//! objects for callers that atomically publish their own directory.
//! KvLog stages a binary tail append and object offload alongside a caller
//! supplied conditional root change. Each CAS-only Blob stream uses one
//! KV value containing the tail, directory and retry receipts. This prototype
//! rewrites that value on every mutation. Trim regularly and size it for the
//! provider's transaction limit. Only sealed byte segments go to object storage.
//!
//! Segments have fresh names under a prefix chosen by the caller. All handles
//! of a stream and its forks must use the same prefix. Trimming and forking
//! delete nothing, so in-flight reads and forked prefixes stay valid. The
//! caller reclaims segments and retired streams once nothing can use them.
//! No knowledge of database records, snapshots or multi-stream commits.
#![forbid(unsafe_code)]
mod direct;
mod transactional;
pub use direct::ObjectLog;
pub use transactional::KvLog;
mod kv;
#[cfg(feature = "redis")]
mod redis_kv;
pub use kv::{
    Capabilities, CommitReceipt, Condition, FileKv, Kv, Mutation, ObjectKv, Transaction,
    TransactionOutcome,
};
#[cfg(feature = "redis")]
pub use redis_kv::RedisKv;

use object_store::{path::Path, ObjectStore, ObjectStoreExt, PutMode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, ops::Range, sync::Arc};

/// Errors are explicit about which operations can be retried.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// An uncertain write must be retried with the original request identity.
    #[error(transparent)]
    Kv(#[from] std::io::Error),
    /// Object service failure leaves the KV tail authoritative during upload.
    #[error(transparent)]
    Object(#[from] object_store::Error),
    /// Invalid directory, encoding, or object checksum.
    #[error("invalid stream state or segment")]
    Corrupt,
    /// Unknown stream key.
    #[error("stream does not exist")]
    Missing,
    /// A competing update won or the create target exists.
    #[error("conditional update failed")]
    Conflict,
    /// Writer has been superseded.
    #[error("stale writer epoch")]
    Fenced,
    /// The stream is permanently closed for appends.
    #[error("sealed stream")]
    Sealed,
    /// An offset is outside the retained interval or overflows.
    #[error("invalid byte range")]
    Range,
    /// An append would leave a gap or overwrite existing data.
    #[error("unexpected append offset")]
    Offset,
    /// The same request ID was bound to different bytes or offsets.
    #[error("inconsistent retry")]
    Retry,
    /// Offload before retrying, or submit a smaller append.
    #[error("tail capacity exceeded")]
    Full,
}
type Result<T> = std::result::Result<T, Error>;
/// Absolute byte boundaries, all ends exclusive.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bounds {
    /// First retained byte.
    pub floor: u64,
    /// First byte still in KV.
    pub offloaded_end: u64,
    /// Next append offset.
    pub durable_end: u64,
    /// Compare this value when acquiring a writer.
    pub epoch: u64,
    /// A sealed stream can be forked at a retained position.
    pub sealed: bool,
}
#[derive(Serialize, Deserialize)]
struct Segment {
    start: u64,
    end: u64,
    name: String,
    digest: String,
}
#[derive(Serialize, Deserialize)]
struct Receipt {
    range: Range<u64>,
    digest: String,
}
#[derive(Serialize, Deserialize)]
struct State {
    bounds: Bounds,
    capacity: u64,
    // Changed by [Writer::settle] alone, to outdate every earlier update.
    #[serde(default)]
    revision: u64,
    segments: Vec<Segment>,
    tail: Vec<u8>,
    receipts: BTreeMap<u64, Receipt>,
}
fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
impl State {
    fn validate(&self) -> Result<()> {
        let b = self.bounds;
        if b.durable_end.checked_sub(b.offloaded_end) != Some(self.tail.len() as u64)
            || self.tail.len() as u64 > self.capacity
            || b.floor > b.offloaded_end
        {
            return Err(Error::Corrupt);
        }
        let mut pos = b.floor;
        for (i, s) in self.segments.iter().enumerate() {
            if s.start > pos
                || (i > 0 && s.start != pos)
                || s.end <= pos
                || s.digest.len() != 64
                || !s.digest.bytes().all(|c| c.is_ascii_hexdigit())
            {
                return Err(Error::Corrupt);
            }
            pos = s.end;
        }
        if pos != b.offloaded_end {
            return Err(Error::Corrupt);
        }
        Ok(())
    }
}

/// A stream handle. Reading does not claim ownership.
#[derive(Clone)]
pub struct Blob {
    kv: Arc<dyn Kv>,
    objects: Arc<dyn ObjectStore>,
    prefix: Path,
    key: String,
}
/// Authority to mutate a stream. Every publication checks the acquired epoch.
pub struct Writer {
    blob: Blob,
    epoch: u64,
}

impl Blob {
    /// Bind a logical stream name to a KV service and a prefix for segments.
    pub fn new(kv: Arc<dyn Kv>, objects: Arc<dyn ObjectStore>, prefix: Path, name: &str) -> Self {
        Self {
            kv,
            objects,
            prefix,
            key: format!("blob/v2/{name}"),
        }
    }
    /// Whether the stream has a record, damaged or not.
    pub async fn exists(&self) -> Result<bool> {
        Ok(self.kv.get(&self.key).await?.is_some())
    }
    /// Remove the record of a retired stream, but none of its segments, which
    /// forks can share. Safe to repeat. Never reuse the name.
    pub async fn delete(&self) -> Result<()> {
        Ok(self.kv.delete(&self.key).await?)
    }
    async fn load(&self) -> Result<(Vec<u8>, State)> {
        let raw = self.kv.get(&self.key).await?.ok_or(Error::Missing)?;
        let (checksum, payload) = raw.split_at_checked(32).ok_or(Error::Corrupt)?;
        if checksum != &Sha256::digest(payload)[..] {
            return Err(Error::Corrupt);
        }
        let state: State = serde_json::from_slice(payload).map_err(|_| Error::Corrupt)?;
        state.validate()?;
        Ok((raw, state))
    }
    async fn publish(&self, old: Option<Vec<u8>>, state: &State) -> Result<()> {
        state.validate()?;
        let mut next = vec![0; 32];
        serde_json::to_writer(&mut next, state).map_err(|_| Error::Corrupt)?;
        let (checksum, payload) = next.split_at_mut(32);
        checksum.copy_from_slice(&Sha256::digest(payload));
        if !self.kv.compare_exchange(&self.key, old, next).await? {
            return Err(Error::Conflict);
        }
        Ok(())
    }
    /// Create an empty stream at an absolute offset. Never replaces a stream.
    pub async fn create(&self, base: u64, tail_capacity: u64) -> Result<()> {
        self.publish(
            None,
            &State {
                bounds: Bounds {
                    floor: base,
                    offloaded_end: base,
                    durable_end: base,
                    epoch: 0,
                    sealed: false,
                },
                capacity: tail_capacity,
                revision: 0,
                segments: vec![],
                tail: vec![],
                receipts: BTreeMap::new(),
            },
        )
        .await
    }
    /// Get one consistent snapshot of stream metadata.
    pub async fn bounds(&self) -> Result<Bounds> {
        Ok(self.load().await?.1.bounds)
    }
    /// Advance the fencing epoch. A stale acquisition cannot replace a newer writer.
    pub async fn acquire(&self, expected_epoch: u64) -> Result<Writer> {
        let (old, mut state) = self.load().await?;
        if state.bounds.epoch != expected_epoch {
            return Err(Error::Fenced);
        }
        if state.bounds.sealed {
            return Err(Error::Sealed);
        }
        let epoch = expected_epoch.checked_add(1).ok_or(Error::Range)?;
        state.bounds.epoch = epoch;
        self.publish(Some(old), &state).await?;
        Ok(Writer {
            blob: self.clone(),
            epoch,
        })
    }
    async fn segment(&self, name: &str, id: &str) -> Result<impl AsRef<[u8]>> {
        let path = self.prefix.clone().join(name);
        let data = self.objects.get(&path).await?.bytes().await?;
        if digest(&data) != id {
            return Err(Error::Corrupt);
        }
        Ok(data)
    }
    /// Read exactly the requested range from a single KV snapshot. Read whole
    /// immutable segments to verify their digest even for a partial range.
    pub async fn read_range(&self, r: Range<u64>) -> Result<Vec<u8>> {
        let (_, state) = self.load().await?;
        let b = state.bounds;
        if r.start > r.end || r.start < b.floor || r.end > b.durable_end {
            return Err(Error::Range);
        }
        let mut result = Vec::new();
        let first = state.segments.partition_point(|s| s.end <= r.start);
        for s in &state.segments[first..] {
            if s.start >= r.end || r.is_empty() {
                break;
            }
            let data = self.segment(&s.name, &s.digest).await?;
            let data = data.as_ref();
            let lo = r.start.max(s.start) - s.start;
            let hi = r.end.min(s.end) - s.start;
            if hi > data.len() as u64 {
                return Err(Error::Corrupt);
            }
            result.extend_from_slice(&data[lo as usize..hi as usize]);
        }
        if r.end > b.offloaded_end {
            let lo = r.start.saturating_sub(b.offloaded_end) as usize;
            let hi = (r.end - b.offloaded_end) as usize;
            result.extend_from_slice(&state.tail[lo..hi]);
        }
        Ok(result)
    }
    /// Branch a sealed stream into a fresh name without changing absolute
    /// offsets. A cut inside an object keeps its full verification digest.
    pub async fn fork_prefix(&self, name: &str, cut: u64) -> Result<Self> {
        let (_, mut state) = self.load().await?;
        let b = &mut state.bounds;
        if !b.sealed {
            return Err(Error::Conflict);
        }
        if cut < b.floor || cut > b.durable_end {
            return Err(Error::Range);
        }
        state
            .tail
            .truncate(cut.saturating_sub(b.offloaded_end) as usize);
        state.segments.retain(|s| s.start < cut && cut > b.floor);
        if let Some(last) = state.segments.last_mut() {
            last.end = last.end.min(cut)
        }
        b.offloaded_end = b.offloaded_end.min(cut);
        b.durable_end = cut;
        b.epoch = 0;
        b.sealed = false;
        state.receipts.clear();
        let child = Self::new(
            self.kv.clone(),
            self.objects.clone(),
            self.prefix.clone(),
            name,
        );
        child.publish(None, &state).await?;
        Ok(child)
    }
}

impl Writer {
    async fn load(&self) -> Result<(Vec<u8>, State)> {
        let (old, state) = self.blob.load().await?;
        if state.bounds.epoch != self.epoch {
            return Err(Error::Fenced);
        }
        if state.bounds.sealed {
            return Err(Error::Sealed);
        }
        Ok((old, state))
    }
    /// Append as one KV transaction. Retry identical requests after a lost
    /// response. Receipts survive takeover until the range is trimmed.
    pub async fn append(&self, id: u64, expected: u64, data: &[u8]) -> Result<Range<u64>> {
        let (old, mut state) = self.load().await?;
        let end = expected
            .checked_add(data.len() as u64)
            .ok_or(Error::Range)?;
        let range = expected..end;
        let digest = digest(data);
        if let Some(prior) = state.receipts.get(&id) {
            if prior.range != range || prior.digest != digest {
                return Err(Error::Retry);
            }
            return Ok(range);
        }
        if expected != state.bounds.durable_end {
            return Err(Error::Offset);
        }
        if data.is_empty() {
            return Ok(range);
        }
        if end - state.bounds.offloaded_end > state.capacity {
            return Err(Error::Full);
        }
        state.tail.extend_from_slice(data);
        state.receipts.insert(
            id,
            Receipt {
                range: range.clone(),
                digest,
            },
        );
        state.bounds.durable_end = end;
        self.blob.publish(Some(old), &state).await?;
        Ok(range)
    }
    /// Flush the current tail as one freshly named immutable object.
    /// A competing append can win during upload. Retry on Conflict.
    pub async fn offload(&self) -> Result<u64> {
        let (old, mut state) = self.load().await?;
        let end = state.bounds.durable_end;
        if state.tail.is_empty() {
            return Ok(end);
        }
        let data = std::mem::take(&mut state.tail);
        let id = digest(&data);
        let name = uuid::Uuid::new_v4().to_string();
        let path = self.blob.prefix.clone().join(name.as_str());
        // A retry inside the client can find its own first attempt.
        match self
            .blob
            .objects
            .put_opts(&path, data.into(), PutMode::Create.into())
            .await
        {
            Ok(_) | Err(object_store::Error::AlreadyExists { .. }) => {}
            Err(e) => return Err(e.into()),
        }
        self.blob.segment(&name, &id).await?;
        state.segments.push(Segment {
            start: state.bounds.offloaded_end,
            end,
            name,
            digest: id,
        });
        state.bounds.offloaded_end = end;
        self.blob.publish(Some(old), &state).await?;
        Ok(end)
    }
    /// Drop the logical prefix through the offloaded frontier. Shared objects
    /// remain available to forks and readers that captured earlier snapshots.
    pub async fn advance_floor(&self, floor: u64) -> Result<()> {
        let (old, mut state) = self.load().await?;
        if floor < state.bounds.floor || floor > state.bounds.offloaded_end {
            return Err(Error::Range);
        }
        state.bounds.floor = floor;
        state.segments.retain(|s| s.end > floor);
        state.receipts.retain(|_, r| r.range.end > floor);
        self.blob.publish(Some(old), &state).await
    }
    /// Names of the live segments under the prefix, for reclamation. This
    /// rewrites the record first. An earlier offload with an unknown outcome
    /// can then no longer take effect and refer to a segment missing here.
    pub async fn settle(&self) -> Result<Vec<String>> {
        let (old, mut state) = self.load().await?;
        state.revision = state.revision.wrapping_add(1);
        self.blob.publish(Some(old), &state).await?;
        Ok(state.segments.into_iter().map(|s| s.name).collect())
    }
    /// Permanently freeze this stream, including any KV-resident suffix.
    pub async fn seal(&self) -> Result<()> {
        let (old, mut state) = self.load().await?;
        state.bounds.sealed = true;
        self.blob.publish(Some(old), &state).await
    }
}
