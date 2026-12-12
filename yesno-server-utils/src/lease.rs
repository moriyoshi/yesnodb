//! Conditional archive-writer ownership.
//!
//! Remote stores use create-or-CAS on `writer.pb`; local archives use the
//! kernel's advisory file lock because object-store's local backend deliberately
//! does not implement conditional update. State publication is independently
//! CAS-fenced, and data objects are immutable, so a writer that outlives its
//! lease can neither advance a cursor nor overwrite the replacement's history.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use object_store::{ObjectStoreExt, PutMode, PutOptions, PutPayload, UpdateVersion};
use prost::Message;

use crate::archive::{pb, ArchiveError, ArchiveStore, SCHEMA_VERSION, WRITER_OBJECT};
use crate::ctx;

/// Holds local kernel ownership for the lifetime of one sidecar run.
#[derive(Debug)]
pub struct WriterLease {
    store: ArchiveStore,
    local_lock: Option<File>,
}

impl WriterLease {
    /// The opaque owner id written into every state publication.
    pub fn owner_id(&self) -> Vec<u8> {
        self.store.owner_id.lock().unwrap().clone()
    }

    /// Renew a remote lease. Local ownership is tied to the live file handle.
    pub async fn renew(&self, ttl_secs: u64) -> Result<(), ArchiveError> {
        self.store.renew_writer_lease(ttl_secs).await
    }

    /// Relinquish ownership early. A crashed remote writer simply expires.
    pub async fn release(mut self) -> Result<(), ArchiveError> {
        if self.local_lock.take().is_some() {
            self.store.owner_id.lock().unwrap().clear();
            return Ok(());
        }
        self.store.expire_writer_lease().await?;
        self.store.owner_id.lock().unwrap().clear();
        Ok(())
    }
}

fn now_millis() -> Result<u64, ArchiveError> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)?
        .as_millis()
        .try_into()
        .map_err(|_| "system time does not fit archive lease timestamp")?)
}

fn lease_message(owner_id: Vec<u8>, ttl_secs: u64) -> Result<pb::ArchiveWriterLease, ArchiveError> {
    let expires_unix_millis = now_millis()?
        .checked_add(ttl_secs.saturating_mul(1000))
        .ok_or("archive writer lease expiration overflowed")?;
    Ok(pb::ArchiveWriterLease {
        schema_version: SCHEMA_VERSION,
        owner_id,
        expires_unix_millis,
    })
}

/// Generate an opaque writer identity from the operating system RNG.
pub fn new_writer_id() -> Result<Vec<u8>, ArchiveError> {
    let mut id = vec![0u8; 16];
    let source = std::path::Path::new("/dev/urandom");
    File::open(source)
        .map_err(|e| ctx("open the system RNG", source, e))?
        .read_exact(&mut id)
        .map_err(|e| ctx("read the system RNG", source, e))?;
    Ok(id)
}

impl ArchiveStore {
    /// Acquire exclusive writer ownership, replacing an expired remote lease by
    /// compare-and-swap. A live owner is never displaced.
    pub async fn acquire_writer(
        &self,
        owner_id: Vec<u8>,
        ttl_secs: u64,
    ) -> Result<WriterLease, ArchiveError> {
        if owner_id.len() != 16 || ttl_secs == 0 {
            return Err(
                "archive writer identity must be 16 bytes and lease TTL must be positive".into(),
            );
        }
        if let Some(root) = &self.local_prefix {
            std::fs::create_dir_all(root)
                .map_err(|e| ctx("create the local archive prefix", root, e))?;
            let path = root.join(WRITER_OBJECT);
            let mut file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(&path)
                .map_err(|e| ctx("open the local writer lease", &path, e))?;
            file.try_lock().map_err(|error| {
                std::io::Error::other(format!("archive prefix already has a live writer: {error}"))
            })?;
            let lease = lease_message(owner_id.clone(), ttl_secs)?.encode_to_vec();
            file.set_len(0)
                .map_err(|e| ctx("truncate the local writer lease", &path, e))?;
            file.rewind()
                .map_err(|e| ctx("rewind the local writer lease", &path, e))?;
            file.write_all(&lease)
                .map_err(|e| ctx("write the local writer lease", &path, e))?;
            file.sync_all()
                .map_err(|e| ctx("sync the local writer lease", &path, e))?;
            *self.owner_id.lock().unwrap() = owner_id;
            *self.lease_ttl_secs.lock().unwrap() = ttl_secs;
            return Ok(WriterLease {
                store: self.clone(),
                local_lock: Some(file),
            });
        }

        let path = self.path(WRITER_OBJECT);
        let mode = match self.inner.get(&path).await {
            Ok(result) => {
                let version = UpdateVersion {
                    e_tag: result.meta.e_tag.clone(),
                    version: result.meta.version.clone(),
                };
                let current = pb::ArchiveWriterLease::decode(result.bytes().await?)?;
                if current.schema_version != SCHEMA_VERSION || current.owner_id.len() != 16 {
                    return Err(
                        "archive writer lease is malformed or uses an unsupported schema".into(),
                    );
                }
                if current.expires_unix_millis > now_millis()? {
                    return Err("archive prefix already has a live writer lease".into());
                }
                PutMode::Update(version)
            }
            Err(object_store::Error::NotFound { .. }) => PutMode::Create,
            Err(error) => return Err(error.into()),
        };
        let lease = lease_message(owner_id.clone(), ttl_secs)?;
        let result = self
            .inner
            .put_opts(
                &path,
                PutPayload::from(lease.encode_to_vec()),
                PutOptions::from(mode),
            )
            .await
            .map_err(|error| match error {
                object_store::Error::AlreadyExists { .. }
                | object_store::Error::Precondition { .. } => {
                    "archive writer lease changed while it was being acquired".into()
                }
                other => ArchiveError::from(other),
            })?;
        *self.lease_version.lock().unwrap() = Some(result.into());
        *self.owner_id.lock().unwrap() = owner_id;
        *self.lease_ttl_secs.lock().unwrap() = ttl_secs;
        Ok(WriterLease {
            store: self.clone(),
            local_lock: None,
        })
    }

    /// Fence state with the lease owner before any data object is accepted.
    pub async fn claim_state(
        &self,
        local_path: &std::path::Path,
        state: &mut pb::ArchiveState,
    ) -> Result<(), ArchiveError> {
        state.writer_id = self.owner_id.lock().unwrap().clone();
        self.publish_state(local_path, state).await
    }

    /// Extend this owner's lease by compare-and-swap.
    ///
    /// Two ways a refused swap is not a takeover, and both were seen to end
    /// the sidecar as "fenced by another owner" against a store whose swap is
    /// atomic. The sidecar renews from its lease loop, its retention loop and
    /// every state publication, concurrently, and two renewals that read one
    /// version race: the loser was refused by its own owner's write. So
    /// renewals here are serialized. And a renewal cancelled after its put
    /// landed, as an aborted task's is, leaves a version the store has moved
    /// past. So a refusal re-reads the lease, and when it still names this
    /// owner, swaps once more against what it read. A lease that names anyone
    /// else is a takeover and is refused, whatever this owner last saw.
    pub(crate) async fn renew_writer_lease(&self, ttl_secs: u64) -> Result<(), ArchiveError> {
        if self.local_prefix.is_some() {
            return Ok(());
        }
        let _renewing = self.lease_renewal.lock().await;
        let owner = self.owner_id.lock().unwrap().clone();
        let version = self
            .lease_version
            .lock()
            .unwrap()
            .clone()
            .ok_or("archive writer lease has no conditional version")?;
        let version = match self.swap_writer_lease(&owner, ttl_secs, version).await? {
            Some(result) => result,
            None => {
                let Some(current) = self.writer_lease_if_owned_by(&owner).await? else {
                    return Err("archive writer lease was fenced by another owner".into());
                };
                self.swap_writer_lease(&owner, ttl_secs, current)
                    .await?
                    .ok_or("archive writer lease was fenced by another owner")?
            }
        };
        *self.lease_version.lock().unwrap() = Some(version);
        Ok(())
    }

    /// One conditional write of a lease for `owner`; `None` when the store
    /// refused it because the lease is no longer at `version`.
    async fn swap_writer_lease(
        &self,
        owner: &[u8],
        ttl_secs: u64,
        version: UpdateVersion,
    ) -> Result<Option<UpdateVersion>, ArchiveError> {
        let lease = lease_message(owner.to_vec(), ttl_secs)?;
        match self
            .inner
            .put_opts(
                &self.path(WRITER_OBJECT),
                PutPayload::from(lease.encode_to_vec()),
                PutOptions::from(PutMode::Update(version)),
            )
            .await
        {
            Ok(result) => Ok(Some(result.into())),
            Err(object_store::Error::Precondition { .. }) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// The lease's current version when it names `owner`; `None` when it
    /// names another owner or is gone.
    async fn writer_lease_if_owned_by(
        &self,
        owner: &[u8],
    ) -> Result<Option<UpdateVersion>, ArchiveError> {
        let result = match self.inner.get(&self.path(WRITER_OBJECT)).await {
            Ok(result) => result,
            Err(object_store::Error::NotFound { .. }) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let version = UpdateVersion {
            e_tag: result.meta.e_tag.clone(),
            version: result.meta.version.clone(),
        };
        let current = pb::ArchiveWriterLease::decode(result.bytes().await?)?;
        Ok((!owner.is_empty() && current.owner_id == owner).then_some(version))
    }

    async fn expire_writer_lease(&self) -> Result<(), ArchiveError> {
        let _renewing = self.lease_renewal.lock().await;
        let owner = self.owner_id.lock().unwrap().clone();
        let version = self
            .lease_version
            .lock()
            .unwrap()
            .clone()
            .ok_or("archive writer lease has no conditional version")?;
        let lease = pb::ArchiveWriterLease {
            schema_version: SCHEMA_VERSION,
            owner_id: owner,
            expires_unix_millis: now_millis()?,
        };
        match self
            .inner
            .put_opts(
                &self.path(WRITER_OBJECT),
                PutPayload::from(lease.encode_to_vec()),
                PutOptions::from(PutMode::Update(version)),
            )
            .await
        {
            Ok(result) => {
                *self.lease_version.lock().unwrap() = Some(result.into());

                Ok(())
            }
            Err(object_store::Error::Precondition { .. }) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use object_store::memory::InMemory;
    use object_store::path::Path as ObjectPath;

    use super::*;
    use crate::archive::{new_state, pb};

    fn state() -> pb::ArchiveState {
        new_state(
            vec![9; 16],
            1,
            vec![pb::WalCursor {
                shard: 0,
                archived_lsn: 0,
                history_fingerprint: Vec::new(),
            }],
        )
    }

    /// A store whose writes take long enough that two renewals overlap, as
    /// they do over a network. `InMemory` alone finishes a put inside one
    /// poll, so no interleaving could ever be observed against it.
    fn slow_store() -> Arc<dyn object_store::ObjectStore> {
        Arc::new(object_store::throttle::ThrottledStore::new(
            InMemory::new(),
            object_store::throttle::ThrottleConfig {
                wait_put_per_call: std::time::Duration::from_millis(20),
                ..Default::default()
            },
        ))
    }

    #[tokio::test]
    async fn concurrent_renewals_by_the_owner_do_not_fence_it() {
        // The sidecar renews from its lease loop, its retention loop and every
        // state publication, concurrently. Against a store with a real
        // compare-and-swap, two renewals that read the same version race, and
        // the loser must not be taken for another owner's takeover.
        let store = ArchiveStore::new(slow_store(), ObjectPath::ROOT);
        let lease = store.acquire_writer(vec![1; 16], 30).await.unwrap();
        let (a, b, c) = tokio::join!(lease.renew(30), lease.renew(30), lease.renew(30));
        a.unwrap();
        b.unwrap();
        c.unwrap();
        lease.renew(30).await.unwrap();
    }

    #[tokio::test]
    async fn a_renewal_whose_result_was_lost_does_not_fence_its_owner() {
        // A renewal cancelled after its put landed, as a task aborted for a
        // rebootstrap is, leaves the version it read behind while the store has
        // moved on. The lease is still this owner's, so the next renewal holds.
        let store = ArchiveStore::new(Arc::new(InMemory::new()), ObjectPath::ROOT);
        let lease = store.acquire_writer(vec![1; 16], 30).await.unwrap();
        let stale = store.lease_version.lock().unwrap().clone();
        lease.renew(30).await.unwrap();
        *store.lease_version.lock().unwrap() = stale;
        lease.renew(30).await.unwrap();
    }

    #[tokio::test]
    async fn a_renewal_after_another_owner_took_the_lease_is_fenced() {
        // What the two tests above must not weaken: a lease that now names
        // someone else is refused, whatever this owner last saw.
        let inner = Arc::new(InMemory::new());
        let store = ArchiveStore::new(inner.clone(), ObjectPath::ROOT);
        let lease = store.acquire_writer(vec![1; 16], 30).await.unwrap();
        let foreign = lease_message(vec![2; 16], 30).unwrap().encode_to_vec();
        inner
            .put(&ObjectPath::from(WRITER_OBJECT), PutPayload::from(foreign))
            .await
            .unwrap();
        let error = lease.renew(30).await.unwrap_err();
        assert!(
            error.to_string().contains("fenced by another owner"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn only_one_contender_can_replace_the_same_expired_lease() {
        let inner = slow_store();
        let prior = ArchiveStore::new(inner.clone(), ObjectPath::ROOT);
        let lease = prior.acquire_writer(vec![1; 16], 30).await.unwrap();
        lease.release().await.unwrap();

        // Separate sidecars share the object store but no owner or mutex.
        // Delaying PUT lets both read the same expired version. Require the
        // loser to reach the conditional write, ruling out a sequential run.
        let a = ArchiveStore::new(inner.clone(), ObjectPath::ROOT);
        let b = ArchiveStore::new(inner, ObjectPath::ROOT);
        let (left, right) = tokio::join!(
            a.acquire_writer(vec![2; 16], 30),
            b.acquire_writer(vec![3; 16], 30),
        );
        let (winner, refusal) = match (left, right) {
            (Ok(lease), Err(error)) | (Err(error), Ok(lease)) => (lease, error),
            other => panic!("expected exactly one lease owner, got {other:?}"),
        };
        assert!(
            refusal
                .to_string()
                .contains("changed while it was being acquired"),
            "{refusal}"
        );
        winner.renew(30).await.unwrap();
        winner.release().await.unwrap();
    }

    #[tokio::test]
    async fn a_live_remote_writer_cannot_be_displaced() {
        let inner = Arc::new(InMemory::new());
        let first = ArchiveStore::new(inner.clone(), ObjectPath::ROOT);
        let second = ArchiveStore::new(inner, ObjectPath::ROOT);
        let lease = first.acquire_writer(vec![1; 16], 30).await.unwrap();
        let error = second.acquire_writer(vec![2; 16], 30).await.unwrap_err();
        assert!(error.to_string().contains("live writer lease"));
        lease.release().await.unwrap();
    }

    #[tokio::test]
    async fn a_replacement_lease_fences_state_before_the_new_owner_claims_it() {
        let inner = Arc::new(InMemory::new());
        let first = ArchiveStore::new(inner.clone(), ObjectPath::ROOT);
        let second = ArchiveStore::new(inner, ObjectPath::ROOT);
        let tmp = tempfile::tempdir().unwrap();

        let first_lease = first.acquire_writer(vec![1; 16], 30).await.unwrap();
        let mut first_state = state();
        first
            .claim_state(&tmp.path().join("first.pb"), &mut first_state)
            .await
            .unwrap();
        first_lease.release().await.unwrap();

        let second_lease = second.acquire_writer(vec![2; 16], 30).await.unwrap();
        first_state.event_sequence = 1;
        *first.owner_id.lock().unwrap() = vec![1; 16];
        let error = first
            .publish_state(&tmp.path().join("stale.pb"), &first_state)
            .await
            .unwrap_err();
        assert!(error.to_string().contains("fenced"));

        let mut second_state = second.load_state().await.unwrap().unwrap();
        second
            .claim_state(&tmp.path().join("second.pb"), &mut second_state)
            .await
            .unwrap();
        second_lease.release().await.unwrap();
    }
}
