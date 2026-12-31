//! An exclusive writer stages changes into a caller-owned transaction.
//! The caller must compare the previous directory and publish its replacement
//! in that same transaction. Discard this working copy on any failure.
use super::*;

/// A stream with immutable object prefixes and a native binary KV tail.
/// Persist this descriptor in a fenced root. Only the current root owns the
/// mutable tail. Restore after acquiring the root before writing again.
#[derive(Serialize, Deserialize)]
pub struct KvLog {
    sealed: ObjectLog,
    key: String,
    end: u64,
    checksum: String,
    #[serde(skip)]
    bytes: Vec<u8>,
}

impl Default for KvLog {
    fn default() -> Self {
        Self {
            sealed: ObjectLog::default(),
            key: format!("tail/v1/{}", uuid::Uuid::new_v4()),
            end: 0,
            checksum: digest(&[]),
            bytes: vec![],
        }
    }
}
impl KvLog {
    /// Committed offsets represented by this descriptor.
    pub fn bounds(&self) -> Range<u64> {
        self.sealed.bounds().start..self.end
    }
    /// Number of immutable objects referenced by this descriptor.
    pub fn objects(&self) -> usize {
        self.sealed.objects()
    }

    /// Referenced object names under the caller's prefix, for reclamation.
    pub fn names(&self) -> Box<dyn Iterator<Item = &str> + Send + '_> {
        self.sealed.names()
    }

    fn tail_len(&self) -> Result<u64> {
        self.end
            .checked_sub(self.sealed.bounds().end)
            .ok_or(Error::Corrupt)
    }

    /// Verify the active tail and copy the full retained stream, in order.
    pub async fn restore(
        &mut self,
        kv: &dyn Kv,
        store: &dyn ObjectStore,
        prefix: &Path,
        sink: &mut (impl std::io::Write + Send),
    ) -> Result<()> {
        self.sealed.validate()?;
        let n = self.tail_len()?;
        let bytes = match kv.get(&self.key).await? {
            None if n == 0 => vec![],
            Some(data) if n > 0 && data.len() as u64 == n => data,
            _ => return Err(Error::Corrupt),
        };
        if digest(&bytes) != self.checksum {
            return Err(Error::Corrupt);
        }
        self.sealed
            .copy_range(store, prefix, self.sealed.bounds(), sink)
            .await?;
        sink.write_all(&bytes)?;
        self.bytes = bytes;
        Ok(())
    }

    fn guard(&self, tx: &mut Transaction) -> Result<()> {
        let len = self.tail_len()?;
        if len != self.bytes.len() as u64 {
            return Err(Error::Corrupt);
        }
        tx.conditions.push(if len == 0 {
            Condition::Missing(self.key.clone())
        } else {
            Condition::LengthEquals(self.key.clone(), len)
        });
        Ok(())
    }

    /// Stage one append per stream per transaction. Upload a full or oversized
    /// tail before switching the directory. A zero target forces offload.
    pub async fn stage(
        &mut self,
        tx: &mut Transaction,
        store: &dyn ObjectStore,
        prefix: &Path,
        offset: u64,
        data: Vec<u8>,
        target: usize,
    ) -> Result<u64> {
        if offset != self.end {
            return Err(Error::Offset);
        }
        self.guard(tx)?;
        let old = self.bytes.len();
        self.end = self
            .end
            .checked_add(data.len() as u64)
            .ok_or(Error::Range)?;
        self.bytes.extend_from_slice(&data);
        if self.bytes.len() >= target {
            // Keep individual transfers bounded even for one large submission.
            for chunk in self.bytes.chunks(4 << 20) {
                let start = self.sealed.bounds().end;
                let end = self
                    .sealed
                    .append(store, prefix, start, chunk.to_vec())
                    .await?;
                self.sealed
                    .copy_range(store, prefix, start..end, &mut std::io::sink())
                    .await?;
            }
            if old != 0 {
                tx.mutations.push(Mutation::Delete(self.key.clone()));
            }
            self.bytes = vec![];
        } else if !data.is_empty() {
            tx.mutations.push(Mutation::Append(self.key.clone(), data));
        }
        self.checksum = digest(&self.bytes);
        Ok(self.end)
    }

    /// Retire bytes covered by a durable base in the same root transaction.
    pub fn advance_floor(&mut self, tx: &mut Transaction, floor: u64) -> Result<()> {
        let start = self.sealed.bounds().end;
        if floor > self.end {
            return Err(Error::Range);
        }
        self.guard(tx)?;
        if floor > start {
            // A checkpoint may cut inside a tail. Move the surviving suffix
            // into a replacement value while preserving absolute offsets.
            self.bytes.drain(..(floor - start) as usize);
            self.sealed = ObjectLog::empty_at(floor);
            self.checksum = digest(&self.bytes);
            tx.mutations.push(if self.bytes.is_empty() {
                Mutation::Delete(self.key.clone())
            } else {
                Mutation::Put(self.key.clone(), self.bytes.clone())
            });
        } else {
            self.sealed.advance_floor(floor)?;
        }
        Ok(())
    }
}
