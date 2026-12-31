//! The budget covers retained payload bytes. A query can keep a Bytes slice
//! alive during eviction. Fixed stripes coalesce concurrent cold loads without
//! leaving a lock per object after eviction.
use super::*;
use bytes::Bytes;
use lru::LruCache;
use tokio::sync::Mutex;

struct Entries {
    used: usize,
    gets: u64,
    data: LruCache<Uuid, Bytes>,
}
pub(super) struct Cache {
    budget: usize,
    entries: Mutex<Entries>,
    stripes: [Mutex<()>; 16],
}
impl Cache {
    pub(super) fn new(budget: usize) -> Self {
        Self {
            budget,
            entries: Mutex::new(Entries {
                used: 0,
                gets: 0,
                data: LruCache::unbounded(),
            }),
            stripes: std::array::from_fn(|_| Mutex::new(())),
        }
    }
    pub(super) async fn get(&self, repo: &Repository, c: &Chunk) -> Result<Bytes> {
        for _ in 0..2 {
            let bytes = self.fetch(repo, c).await?;
            if bytes.len() == c.len as usize && manifest::digest(&bytes) == c.digest {
                return Ok(bytes);
            }
            self.evict(&c.segment).await;
        }
        Err(Error::Invalid)
    }
    async fn evict(&self, id: &Uuid) {
        let mut e = self.entries.lock().await;
        if let Some(b) = e.data.pop(id) {
            e.used -= b.len();
        }
    }
    async fn fetch(&self, repo: &Repository, c: &Chunk) -> Result<Bytes> {
        let path = repo.path(&c.segment.to_string());
        // Avoid overfetch when the configured budget cannot hold a full segment.
        if self.budget < TARGET {
            self.entries.lock().await.gets += 1;
            return Ok(repo
                .store
                .get_range(&path, u64::from(c.offset)..u64::from(c.offset + c.len))
                .await?);
        }
        let hit = self.entries.lock().await.data.get(&c.segment).cloned();
        if let Some(hit) = hit {
            if (c.offset + c.len) as usize <= hit.len() {
                return Ok(hit.slice(c.offset as usize..(c.offset + c.len) as usize));
            }
            self.evict(&c.segment).await;
        }
        let stripe = c.segment.as_bytes()[0] as usize % self.stripes.len();
        let _loading = self.stripes[stripe].lock().await;
        let mut entries = self.entries.lock().await;
        let bytes = if let Some(hit) = entries.data.get(&c.segment) {
            let hit = hit.clone();
            drop(entries);
            hit
        } else {
            entries.gets += 1;
            drop(entries);
            let response = repo.store.get(&path).await?;
            if response.meta.size > TARGET as u64 {
                return Err(Error::Invalid);
            }
            let data = response.bytes().await?;
            if data.len() > TARGET || data.is_empty() {
                return Err(Error::Invalid);
            }
            let mut entries = self.entries.lock().await;
            while self.budget - entries.used < data.len() {
                let (_, removed) = entries.data.pop_lru().ok_or(Error::Invalid)?;
                entries.used -= removed.len();
            }
            entries.used += data.len();
            entries.data.put(c.segment, data.clone());
            data
        };
        if (c.offset + c.len) as usize > bytes.len() {
            self.evict(&c.segment).await;
            return Err(Error::Invalid);
        }
        Ok(bytes.slice(c.offset as usize..(c.offset + c.len) as usize))
    }
}
impl Repository {
    /// Replace the shared LRU cache for this handle and future clones. Smaller
    /// than one 4 MiB segment selects range-only reads without retention.
    pub fn with_cache(mut self, bytes: usize) -> Self {
        self.cache = Arc::new(Cache::new(bytes));
        self
    }
    /// Retained bytes and cumulative payload requests, excluding metadata.
    pub async fn cache_stats(&self) -> (usize, u64) {
        let e = self.cache.entries.lock().await;
        (e.used, e.gets)
    }
}
