//! Immutable append objects with a caller-published directory. The directory
//! itself is the snapshot and fork token. An upload alone never commits it.
use super::*;

#[derive(Serialize, Deserialize)]
struct Part {
    name: String,
    digest: String,
    start: u64,
    end: u64,
}

/// Absolute byte stream. Persist this descriptor in the caller's atomic root
/// and load it only from an authenticated, trusted namespace.
#[derive(Serialize, Deserialize, Default)]
pub struct ObjectLog {
    floor: u64,
    end: u64,
    segments: Vec<Part>,
}

impl ObjectLog {
    pub(crate) fn empty_at(offset: u64) -> Self {
        Self {
            floor: offset,
            end: offset,
            segments: vec![],
        }
    }
    /// Retained interval, with an exclusive upper bound.
    pub fn bounds(&self) -> Range<u64> {
        self.floor..self.end
    }

    /// Number of referenced objects, for checkpoint scheduling.
    pub fn objects(&self) -> usize {
        self.segments.len()
    }

    /// Referenced object names under the caller's prefix, for reclamation.
    pub fn names(&self) -> Box<dyn Iterator<Item = &str> + Send + '_> {
        Box::new(self.segments.iter().map(|s| s.name.as_str()))
    }

    /// Verify the retained directory before using a restored snapshot.
    pub fn validate(&self) -> Result<()> {
        let mut at = self.floor;
        for (i, s) in self.segments.iter().enumerate() {
            if s.start > at
                || (i != 0 && s.start != at)
                || s.end <= at
                || uuid::Uuid::parse_str(&s.name).is_err()
                || s.digest.len() != 64
                || !s.digest.bytes().all(|v| v.is_ascii_hexdigit())
            {
                return Err(Error::Corrupt);
            }
            at = s.end;
        }
        if at != self.end {
            return Err(Error::Corrupt);
        }
        Ok(())
    }

    /// Stage immutable bytes at the exact end. The caller fences competing
    /// branches when publishing the resulting descriptor.
    pub async fn append(
        &mut self,
        store: &dyn ObjectStore,
        prefix: &Path,
        offset: u64,
        data: Vec<u8>,
    ) -> Result<u64> {
        self.validate()?;
        if offset != self.end {
            return Err(Error::Offset);
        }
        if data.is_empty() {
            return Ok(offset);
        }
        let end = offset.checked_add(data.len() as u64).ok_or(Error::Range)?;
        let id = digest(&data);
        let name = uuid::Uuid::new_v4().to_string();
        let path = prefix.clone().join(name.clone());
        if let Err(e) = store
            .put_opts(&path, data.into(), PutMode::Create.into())
            .await
        {
            // A retry after a lost response can observe its own create.
            let Ok(obj) = store.get(&path).await else {
                return Err(e.into());
            };
            if digest(&obj.bytes().await?) != id {
                return Err(Error::Corrupt);
            }
        }
        self.segments.push(Part {
            name,
            start: offset,
            end,
            digest: id,
        });
        self.end = end;
        Ok(end)
    }

    /// Release covered references without deleting shared objects.
    pub fn advance_floor(&mut self, floor: u64) -> Result<()> {
        if floor < self.floor || floor > self.end {
            return Err(Error::Range);
        }
        self.segments.retain(|s| s.end > floor);
        self.floor = floor;
        Ok(())
    }

    /// Read a verified range, fetching up to eight objects concurrently in
    /// order. The sink may receive a partial prefix on error.
    pub async fn copy_range(
        &self,
        store: &dyn ObjectStore,
        prefix: &Path,
        range: Range<u64>,
        sink: &mut (impl std::io::Write + Send),
    ) -> Result<()> {
        use futures::{StreamExt, TryStreamExt};
        self.validate()?;
        if range.start < self.floor || range.end > self.end || range.start > range.end {
            return Err(Error::Range);
        }
        if range.is_empty() {
            return Ok(());
        }
        let jobs: Vec<_> = self
            .segments
            .iter()
            .filter(|s| s.end > range.start && s.start < range.end)
            .map(|s| async move {
                let path = prefix.clone().join(s.name.clone());
                let bytes = store.get(&path).await?.bytes().await?;
                if digest(&bytes) != s.digest
                    || s.start.checked_add(bytes.len() as u64) != Some(s.end)
                {
                    return Err(Error::Corrupt);
                }
                Ok::<_, Error>((s, bytes))
            })
            .collect();
        let mut jobs = futures::stream::iter(jobs).buffered(8);
        let mut at = range.start;
        while let Some((s, bytes)) = jobs.try_next().await? {
            if s.start.max(range.start) != at || s.end <= at {
                return Err(Error::Corrupt);
            }
            let end = s.end.min(range.end);
            sink.write_all(&bytes[(at - s.start) as usize..(end - s.start) as usize])?;
            at = end;
        }
        if at != range.end {
            return Err(Error::Corrupt);
        }
        Ok(())
    }
}
