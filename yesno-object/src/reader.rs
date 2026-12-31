//! Validate a complete manifest before swapping generations. Query handles own
//! their manifest so one query cannot mix two versions during refresh.
use super::*;
use yesno_core::{Container, ContainerKind, OrdSet};

impl Repository {
    /// Discover and validate the latest manifest with GET-only credentials.
    pub async fn reader(&self) -> Result<Reader> {
        let opened = Instant::now();
        let (head, _) = self.head().await?;
        let manifest = self.manifest(&head, None).await?;
        Ok(Reader {
            view: Arc::new(View {
                opened,
                repo: self.clone(),
                head,
                manifest: Arc::new(manifest),
            }),
        })
    }
}
/// Independent reader. Explicit refresh retains existing query handles.
pub struct Reader {
    view: Arc<View>,
}
impl Reader {
    /// Pin this generation for a query.
    pub fn snapshot(&self) -> Arc<View> {
        self.view.clone()
    }
    /// Install a verified manifest with lazy payload validation, returning whether one was found.
    pub async fn refresh(&mut self) -> Result<bool> {
        let opened = Instant::now();
        let (head, _) = self.view.repo.head().await?;
        let old = &self.view.head;
        if head.generation < old.generation || head.version < old.version || head.term < old.term {
            return Err(Error::Stale);
        }
        if head.generation == old.generation {
            if head.version != old.version
                || head.manifest != old.manifest
                || head.digest != old.digest
            {
                return Err(Error::Stale);
            }
            self.view = Arc::new(View {
                opened,
                repo: self.view.repo.clone(),
                head,
                manifest: self.view.manifest.clone(),
            });
            return Ok(false);
        }
        let manifest = self
            .view
            .repo
            .manifest(&head, Some(&self.view.manifest))
            .await?;
        self.view = Arc::new(View {
            opened,
            repo: self.view.repo.clone(),
            head,
            manifest: Arc::new(manifest),
        });
        Ok(true)
    }
}

/// A consistent, read-only generation.
pub struct View {
    opened: Instant,
    repo: Repository,
    head: Head,
    manifest: Arc<Manifest>,
}
impl View {
    /// Logical commit watermark.
    pub fn version(&self) -> u64 {
        self.head.version
    }
    /// Publication sequence, including compactions.
    pub fn generation(&self) -> u64 {
        self.head.generation
    }
    /// Keys in ascending order.
    pub fn keys(&self) -> impl Iterator<Item = u64> + '_ {
        let mut last = None;
        self.manifest
            .chunks()
            .map(|c| c.key)
            .filter(move |k| last.replace(*k) != Some(*k))
    }
    /// Count from the validated index without fetching payloads.
    pub fn cardinality(&self, key: u64) -> u64 {
        self.manifest.key(key).map(|c| u64::from(c.card)).sum()
    }
    async fn container(&self, c: &Chunk) -> Result<Container> {
        let expires = self.opened + gc::PIN;
        if Instant::now() >= expires {
            return Err(Error::Expired);
        }
        let bytes = tokio::time::timeout_at(expires, self.repo.cache.get(&self.repo, c))
            .await
            .map_err(|_| Error::Expired)??;
        if Instant::now() >= expires {
            return Err(Error::Expired);
        }

        let kind = match c.kind {
            0 => ContainerKind::Array,
            1 => ContainerKind::Bitmap,
            2 => ContainerKind::Run,
            _ => return Err(Error::Invalid),
        };
        let container = codec::decode(kind, &bytes, c.card)?;
        codec::validate(&container)?;
        if container.len() != c.card || (c.prefix == (1 << 48) - 1 && container.contains(u16::MAX))
        {
            return Err(Error::Invalid);
        }
        Ok(container)
    }
    /// Probe the matching prefix only.
    pub async fn contains(&self, key: u64, value: u64) -> Result<bool> {
        let Some(chunk) = self.manifest.find((key, value >> 16)) else {
            return Ok(false);
        };
        Ok(self.container(chunk).await?.contains(value as u16))
    }
    /// Materialize one key for ordinary set operations.
    pub async fn load(&self, key: u64) -> Result<OrdSet> {
        let mut out = vec![];
        let mut chunks: Vec<_> = self.manifest.key(key).collect();
        chunks.sort_unstable_by_key(|c| (c.segment, c.offset));
        for c in chunks {
            out.push((c.prefix, self.container(c).await?));
        }
        out.sort_unstable_by_key(|(prefix, _)| *prefix);
        Ok(OrdSet::from_chunks(out))
    }
}

use std::time::Duration;
use tokio::{sync::Mutex, time::Instant};

struct Cached {
    view: Arc<View>,
    checked: Instant,
    retry: Option<Instant>,
}
/// Demand-driven refresh shared by all clones. A TTL bounds the interval
/// between checks. A foreground fetch can itself take longer than the TTL.
#[derive(Clone)]
pub struct RefreshingReader {
    state: Arc<tokio::sync::RwLock<Cached>>,
    flight: Arc<Mutex<()>>,
    ttl: Duration,
    timeout: Duration,
}
impl Repository {
    /// Start a reader. A zero interval checks on every access.
    pub async fn refreshing(&self, ttl: Duration) -> Result<RefreshingReader> {
        let checked = Instant::now();
        let view = self.reader().await?.snapshot();
        Ok(RefreshingReader {
            state: Arc::new(tokio::sync::RwLock::new(Cached {
                view,
                checked,
                retry: None,
            })),
            flight: Arc::new(Mutex::new(())),
            timeout: Duration::from_secs(10),
            ttl: ttl.min(gc::PIN / 2),
        })
    }
}
impl RefreshingReader {
    /// Set the maximum time allowed to check HEAD and retrieve its manifest.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
    async fn update(&self, observed: Instant) -> Result<Arc<View>> {
        let cached = self.state.read().await;
        if !self.ttl.is_zero() && cached.checked != observed {
            return Ok(cached.view.clone());
        }
        if cached.retry.is_some_and(|until| until > Instant::now()) {
            return Err(Error::Unavailable);
        }
        let mut reader = Reader {
            view: cached.view.clone(),
        };
        drop(cached);
        let start = Instant::now();
        let result = tokio::time::timeout(self.timeout, reader.refresh())
            .await
            .unwrap_or(Err(Error::Unavailable));
        let mut cached = self.state.write().await;
        if let Err(e) = result {
            cached.retry = Some(Instant::now() + Duration::from_millis(100));
            return Err(e);
        }
        cached.checked = start;
        cached.retry = None;
        cached.view = reader.view;
        Ok(cached.view.clone())
    }
    /// Refresh proactively in the final quarter of the interval, capped at
    /// three seconds. Only expired callers wait for the shared fetch.
    pub async fn snapshot(&self) -> Result<Arc<View>> {
        let state = self.state.read().await;
        let checked = state.checked;
        let age = checked.elapsed();
        if age >= self.ttl {
            drop(state);
            let _guard = self.flight.lock().await;
            return self.update(checked).await;
        }
        if age >= self.ttl - (self.ttl / 4).min(Duration::from_secs(3)) {
            if let Ok(guard) = self.flight.clone().try_lock_owned() {
                let reader = self.clone();
                tokio::spawn(async move {
                    let _guard = guard;
                    let _ = reader.update(checked).await;
                });
            }
        }
        Ok(state.view.clone())
    }
}
