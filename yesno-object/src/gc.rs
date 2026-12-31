//! UUID objects are create-only and references can only carry forward from
//! the current manifest. List candidates first, then CAS a fresh barrier to
//! invalidate outstanding publication attempts. New uploads have fresh names.
//! A lost sweep plan delays reclamation until another complete pass.
use super::*;
use futures::TryStreamExt;
use std::{collections::HashSet, time::Duration};
use tokio::time::Instant;

// Shared protocol constant. A reader starts counting before fetching HEAD.
// Leave a margin for in-flight operations and monotonic clock rate differences.
pub(super) const PIN: Duration = Duration::from_secs(3600);
const GRACE: Duration = Duration::from_secs(7200);

/// Objects known unreachable since a successful publication barrier.
pub struct Sweep {
    repo: Repository,
    paths: HashSet<Path>,
    after: Instant,
}
/// The root, its pages and every payload segment they refer to.
fn live(repo: &Repository, head: &Head, manifest: &Manifest) -> HashSet<Path> {
    let segments: HashSet<_> = manifest.chunks().map(|c| c.segment).collect();
    manifest
        .page_objects()
        .collect::<HashSet<_>>()
        .into_iter()
        .chain(segments)
        .map(|id| repo.path(&id.to_string()))
        .chain([repo.path(&head.manifest)])
        .collect()
}
impl Publisher {
    /// Mark dead segments, orphan uploads and retired manifests. The
    /// objects-v1 namespace must belong exclusively to this repository.
    pub async fn mark(&mut self) -> Result<Sweep> {
        if self.head.generation == 0 {
            return Err(Error::Empty);
        }
        let prefix = self.repo.root.clone().join("objects-v1");
        let mut all = self.repo.store.list(Some(&prefix));
        let mut paths = HashSet::new();
        while let Some(item) = all.try_next().await? {
            if let Some(name) = item.location.filename() {
                if Uuid::parse_str(name).is_ok() && item.location == self.repo.path(name) {
                    paths.insert(item.location);
                }
            }
        }
        {
            let m = self.current().await?;
            let mut live = live(&self.repo, &self.head, &m);
            paths.retain(|p| !live.remove(p));
            if !live.is_empty() {
                return Err(Error::Invalid);
            }
        }
        let mut next = self.head.clone();
        next.barrier = Uuid::new_v4().to_string();
        self.tag = self
            .repo
            .commit(&next, PutMode::Update(self.tag.clone()))
            .await?;
        self.head = next;
        Ok(Sweep {
            repo: self.repo.clone(),
            paths,
            after: Instant::now() + GRACE,
        })
    }
}
impl Sweep {
    /// Number of candidates waiting for prior readers.
    pub fn candidates(&self) -> usize {
        self.paths.len()
    }
    /// Wait out the retention window, then delete only marked keys. Repeating
    /// a pass after a partial failure tolerates objects already gone.
    pub async fn reclaim(&self) -> Result<usize> {
        tokio::time::sleep_until(self.after).await;
        // Fail closed on a missing or externally restored HEAD. The operator
        // must quiesce sweepers before any out-of-band pointer restoration.
        let (head, _) = self.repo.head().await?;
        let current = self.repo.manifest(&head, None).await?;
        if !self.paths.is_disjoint(&live(&self.repo, &head, &current)) {
            return Err(Error::Invalid);
        }
        for path in &self.paths {
            match self.repo.store.delete(path).await {
                Ok(()) | Err(object_store::Error::NotFound { .. }) => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(self.paths.len())
    }
}
