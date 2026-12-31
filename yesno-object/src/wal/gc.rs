//! Reclaim retired recovery objects. Bases, direct segments and offloaded
//! tails have fresh UUID names, and only a root update can make one live. List first, then prove ownership of the current root. An upload
//! made before that proof is either in the root or dead forever, because this
//! handle is the only one that could have referenced it. A successor uploads
//! only after claiming the root, so its objects cannot be in the listing. The
//! one exception is a base capture running beside this pass. It records each
//! name before the upload, and the pass spares those.
//! Never reverse the two steps.
//!
//! A new base can also reuse slabs, but only from the base in the current root.
//! What that root does not reference therefore stays dead in later ones.
//!
//! No grace period is needed. Shared readers never open these objects, and a
//! recovery reads only the root it has claimed.
//!
//! Single-key KV streams differ in two ways. Their segments become live through
//! the record of the stream, not the root. Each live stream is therefore
//! rewritten before its names count, which defeats an offload whose outcome was
//! unknown. The root update afterwards proves that no successor had forked the
//! streams yet. A successor forks from the sealed state, so it can share
//! segments that the plan spared but never one that the plan names. Takeover
//! also retires whole streams. The root lists them all until a later pass finds
//! their records gone.
use super::*;
use futures::{StreamExt, TryStreamExt};
use std::collections::HashSet;

const PREFIXES: [&str; 4] = [
    "wal-base-v1",
    "wal-direct-v1",
    "wal-tail-v1",
    "wal-segment-v1",
];

/// Recovery objects and KV streams that no current or future root can use. The plan
/// stays valid across commits and takeover. Discard it before restoring an
/// older KV root or object version.
pub struct WalSweep {
    store: Arc<dyn ObjectStore>,
    paths: HashSet<Path>,
    streams: Vec<Blob>,
}
impl WalSweep {
    /// Number of objects and retired KV streams to delete.
    pub fn candidates(&self) -> usize {
        self.paths.len() + self.streams.len()
    }
    /// Delete the marked objects and streams. Safe to repeat after a partial failure.
    pub async fn reclaim(&self) -> Result<usize> {
        let mut jobs = futures::stream::iter(&self.paths)
            .map(|path| async move {
                match self.store.delete(path).await {
                    Ok(()) | Err(object_store::Error::NotFound { .. }) => Ok(()),
                    Err(e) => Err(e),
                }
            })
            .buffer_unordered(8);
        while jobs.try_next().await?.is_some() {}
        for stream in &self.streams {
            stream.delete().await?;
        }
        Ok(self.candidates())
    }
}

/// Inventory without holding the writer. Ignore names this crate never makes.
pub(super) async fn list(repo: &Repository) -> Result<HashSet<Path>> {
    let mut paths = HashSet::new();
    for name in PREFIXES {
        let prefix = repo.root.clone().join(name);
        let mut objects = repo.store.list(Some(&prefix));
        while let Some(item) = objects.try_next().await? {
            let path = item.location;
            if path
                .filename()
                .is_some_and(|id| Uuid::parse_str(id).is_ok() && path == prefix.clone().join(id))
            {
                paths.insert(path);
            }
        }
    }
    Ok(paths)
}

impl RemoteDb {
    /// Find retired native bases, direct segments and offloaded tails, along
    /// with uploads abandoned by failed or fenced writers. Run it after
    /// [Self::checkpoint_wal]. A failed ownership check requires recovery.
    pub async fn mark_wal(&mut self) -> Result<WalSweep> {
        self.ready()?;
        let listed = list(&self.repo).await?;
        self.fence_sweep(listed).await
    }

    /// Finish a listing taken earlier. The exclusive borrow means that only a
    /// base capture can have uploads waiting for their root update.
    pub(super) async fn fence_sweep(&mut self, mut paths: HashSet<Path>) -> Result<WalSweep> {
        self.ready()?;
        for path in &*self.uploading.lock().unwrap_or_else(|e| e.into_inner()) {
            paths.remove(path);
        }
        let root = &self.repo.root;
        for cut in &self.root.cuts {
            if let Some(image) = &cut.base {
                for path in image.objects(&self.repo).await? {
                    paths.remove(&path);
                }
            }
            for (prefix, names) in [
                (PREFIXES[1], cut.direct.as_ref().map(ObjectLog::names)),
                (PREFIXES[2], cut.transactional.as_ref().map(KvLog::names)),
            ] {
                for name in names.into_iter().flatten() {
                    paths.remove(&root.clone().join(prefix).join(name));
                }
            }
        }
        for writer in self.writers.iter().flatten() {
            for name in writer.settle().await? {
                paths.remove(&root.clone().join(PREFIXES[3]).join(name));
            }
        }
        let live: HashSet<_> = self.root.cuts.iter().map(|c| &c.name).collect();
        let (mut streams, mut gone) = (vec![], HashSet::new());
        for name in self.root.streams.iter().filter(|n| !live.contains(n)) {
            let stream = self.repo.stream(&self.kv, name);
            if stream.exists().await? {
                streams.push(stream);
            } else {
                gone.insert(name.clone());
            }
        }
        // Rewriting the root changes nothing that a successor uses, but fails
        // if one has claimed it.
        let old = self.root.encode()?;
        self.healthy = false;
        self.root.streams.retain(|n| !gone.contains(n));
        self.install(old, Transaction::default()).await?;
        Ok(WalSweep {
            store: self.repo.store.clone(),
            paths,
            streams,
        })
    }
}
