//! A native recovery base belongs to the WAL. It lives outside objects-v1,
//! so reader GC cannot race restoration. Never advance a retained floor until
//! the replacement root and every referenced slab are durable.
//!
//! Objects stop at the last nonzero byte of their slab, and an empty slab has
//! none, so a punched slab costs only its header and stays a hole after
//! restoration. An unchanged slab keeps the object of the previous image.
//!
//! Only the image in the installed root may lend objects. [super::gc] relies
//! on that: what the current root does not reference can never return.
//!
//! A base is taken in three steps. [RemoteDb::begin_base] writes a native
//! checkpoint and freezes the shard files. The capture uploads them without
//! borrowing the writer, so commits can continue. [RemoteDb::finish_base]
//! installs the images under whatever was committed in the meantime.
//!
//! The engine's backup lease freezes the files. A native checkpoint would block
//! its thread on that lease, and commits run on the same runtime as the
//! capture. The engine therefore never starts one by itself here. The writer
//! does, only while it holds `files`, which the capture holds as well.
use super::*;
use futures::{StreamExt, TryStreamExt};
use std::io::{Read, Seek, SeekFrom};
use yesno_core::store::{superblock, PAGE, SLAB_SIZE};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Image {
    pub(super) lsn: u64,
    directory: Part,
}
#[derive(Serialize, Deserialize)]
struct Directory {
    length: u64,
    /// None for a slab of zeros.
    slabs: Vec<Option<Part>>,
}
/// Objects uploaded for an image that no root references yet.
pub(super) type Names = Arc<std::sync::Mutex<std::collections::HashSet<Path>>>;
/// Bound concurrent slab transfers per shard.
const TRANSFERS: usize = 4;

#[derive(Clone, Serialize, Deserialize)]
struct Part {
    name: String,
    digest: String,
}
impl Part {
    async fn put(repo: &Repository, names: &Names, bytes: Vec<u8>) -> Result<Self> {
        let part = Self {
            name: Uuid::new_v4().to_string(),
            digest: hash(&bytes),
        };
        // Before the upload, so that no listing can find an unknown name.
        names
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(object(repo, &part.name));
        let upload = repo
            .store
            .put_opts(
                &object(repo, &part.name),
                bytes.into(),
                PutMode::Create.into(),
            )
            .await;
        // The verified read also resolves a lost successful PUT reply.
        if let Err(read) = part.get(repo).await {
            return Err(upload.err().map(Error::Store).unwrap_or(read));
        }
        Ok(part)
    }
    async fn get(&self, repo: &Repository) -> Result<bytes::Bytes> {
        let data = repo
            .store
            .get(&object(repo, &self.name))
            .await?
            .bytes()
            .await?;
        if hash(&data) != self.digest {
            return Err(Error::Invalid);
        }
        Ok(data)
    }
    /// Whether the object is still there at full length. This finds deleted
    /// and truncated objects without a download, but not changed bytes.
    async fn present(&self, repo: &Repository, len: usize) -> bool {
        let found = repo.store.head(&object(repo, &self.name)).await;
        found.is_ok_and(|m| m.size == len as u64)
    }
}
fn path(dir: &LocalPath, i: usize) -> std::path::PathBuf {
    dir.join(format!("shard-{i:04}.yno"))
}
fn object(repo: &Repository, id: &str) -> Path {
    repo.root.clone().join("wal-base-v1").join(id)
}
impl Image {
    /// Upload what differs from `prior`, the image in the installed root.
    async fn capture(
        repo: &Repository,
        names: &Names,
        mut file: fs::File,
        i: usize,
        version: u64,
        prior: Option<Self>,
    ) -> Result<Self> {
        let length = file.metadata()?.len();
        let mut header = [0; PAGE * 2];
        file.read_exact(&mut header)?;
        let sb = superblock::pick(&header[..PAGE], &header[PAGE..])?.ok_or(Error::Invalid)?;
        if sb.checkpoint_cv != version || sb.shard_id as usize != i {
            return Err(Error::Invalid);
        }
        // A damaged prior image lends nothing, and this one replaces it.
        let prior = match prior {
            Some(image) => image.directory(repo).await.ok(),
            None => None,
        };
        let prior = prior.map_or(vec![], |d| d.slabs);
        let jobs = (0..sb.n_slabs.max(1)).map(|n| {
            // Slab zero contains only the two superblocks. The rest is reserved.
            let mut data = vec![0; if n == 0 { PAGE * 2 } else { SLAB_SIZE as usize }];
            let read = file
                .seek(SeekFrom::Start(u64::from(n) * SLAB_SIZE))
                .and_then(|_| file.read_exact(&mut data));
            let prior = prior.get(n as usize).cloned().flatten();
            async move {
                read?;
                data.truncate(data.iter().rposition(|b| *b != 0).map_or(0, |i| i + 1));
                if data.is_empty() {
                    return Ok(None);
                }
                if let Some(part) = prior.filter(|p| p.digest == hash(&data)) {
                    if part.present(repo, data.len()).await {
                        return Ok(Some(part));
                    }
                }
                Part::put(repo, names, data).await.map(Some)
            }
        });
        let slabs = futures::stream::iter(jobs)
            .buffered(TRANSFERS)
            .try_collect::<Vec<_>>()
            .await?;
        // Keep the commit root proportional to the number of shards.
        let directory = serde_json::to_vec(&Directory { length, slabs })?;
        let directory = Part::put(repo, names, directory).await?;
        Ok(Self {
            lsn: sb.wal_replay_lsn,
            directory,
        })
    }
    async fn directory(&self, repo: &Repository) -> Result<Directory> {
        Ok(serde_json::from_slice(&self.directory.get(repo).await?)?)
    }
    /// Every object of this image. Fails closed on a damaged directory.
    pub(super) async fn objects(&self, repo: &Repository) -> Result<Vec<Path>> {
        let directory = self.directory(repo).await?;
        Ok(std::iter::once(&self.directory)
            .chain(directory.slabs.iter().flatten())
            .map(|part| object(repo, &part.name))
            .collect())
    }
    pub(super) async fn restore(&self, repo: &Repository, dir: &LocalPath, i: usize) -> Result<()> {
        let directory = self.directory(repo).await?;
        let mut file = fs::File::create(path(dir, i))?;
        // Whatever is not written below stays a hole that reads as zeros.
        file.set_len(directory.length)?;
        let parts = directory.slabs.iter().enumerate();
        let parts = parts.filter_map(|(n, part)| Some((n, part.as_ref()?)));
        let mut parts = futures::stream::iter(parts)
            .map(|(n, part)| async move { part.get(repo).await.map(|data| (n, data)) })
            .buffered(TRANSFERS);
        while let Some((n, data)) = parts.try_next().await? {
            if data.len() as u64 > SLAB_SIZE {
                return Err(Error::Invalid);
            }
            file.seek(SeekFrom::Start(n as u64 * SLAB_SIZE))?;
            file.write_all(&data)?;
        }
        Ok(())
    }
}
impl RemoteDb {
    /// Publish a crash recovery base and trim the active streams. Call
    /// periodically to bound replay and receipts. Reader publication is
    /// independent. Unchanged slabs are shared with the previous base. Retired
    /// objects remain until [Self::mark_wal]. [GroupCommit::checkpoint_wal]
    /// does the same while commits continue.
    pub async fn checkpoint_wal(&mut self) -> Result<()> {
        let images = self.begin_base().await?.await?;
        self.finish_base(images).await
    }

    /// Checkpoint the native files and freeze them until the returned capture
    /// ends or is dropped. Finish or abandon one base before starting another.
    pub(super) async fn begin_base(
        &mut self,
    ) -> Result<impl std::future::Future<Output = Result<Vec<Image>>> + Send + 'static> {
        self.ready()?;
        let files = self.files.clone().lock_owned().await;
        self.healthy = false;
        let old = self.root.encode()?;
        let version = self.checkpoint_native()?;
        if version != self.root.version {
            return Err(Error::Invalid);
        }
        let tx = self.upload_logs().await?;
        // Publish the unchanged replay base with the new WAL positions first.
        // The capture may fail without invalidating the running writer.
        self.install(old, tx).await?;
        self.db.prune();
        // The previous attempt is installed or abandoned by now.
        let names = Names::default();
        self.uploading = names.clone();
        let mut jobs = vec![];
        for (i, cut) in self.root.cuts.iter().enumerate() {
            let file = fs::File::open(path(self.dir.path(), i))?;
            jobs.push((i, file, cut.base.clone()));
        }
        // The lease has to go first, since a holder of `files` may checkpoint.
        let hold = (self.db.begin_backup(), files);
        let repo = self.repo.clone();
        Ok(async move {
            let _hold = hold;
            let (repo, names) = (&repo, &names);
            // Bound concurrent transfers and preserve shard order in the cut.
            futures::stream::iter(jobs)
                .map(|(i, file, prior)| Image::capture(repo, names, file, i, version, prior))
                .buffered(4)
                .try_collect()
                .await
        })
    }

    /// Replace the bases and drop the log below them. Commits made since
    /// [Self::begin_base] stay in the log and replay on top.
    pub(super) async fn finish_base(&mut self, images: Vec<Image>) -> Result<()> {
        self.ready()?;
        if images.len() != self.root.cuts.len()
            || images
                .iter()
                .zip(&self.root.cuts)
                .any(|(image, cut)| image.lsn > cut.end)
        {
            return Err(Error::Invalid);
        }
        for w in self.writers.iter().flatten() {
            w.offload().await?;
        }
        let old = self.root.encode()?;
        self.healthy = false;
        let mut tx = Transaction::default();
        for (cut, image) in self.root.cuts.iter_mut().zip(images) {
            if let Some(log) = &mut cut.transactional {
                log.advance_floor(&mut tx, image.lsn)?;
            }
            if let Some(log) = &mut cut.direct {
                log.advance_floor(image.lsn)?;
            }
            cut.base = Some(image);
        }
        self.install(old, tx).await?;
        for (writer, cut) in self.writers.iter().zip(&self.root.cuts) {
            let Some(writer) = writer else { continue };
            writer
                .advance_floor(cut.base.as_ref().ok_or(Error::Invalid)?.lsn)
                .await?;
        }
        Ok(())
    }

    /// Requires `files`. Keep the local log that is not uploaded yet.
    fn checkpoint_native(&mut self) -> Result<u64> {
        for (i, cut) in self.root.cuts.iter().enumerate() {
            self.db.retention_floor().observe(i as u32, cut.end);
        }
        self.checkpointed = std::time::Instant::now();
        Ok(self.db.checkpoint()?)
    }

    /// Bound local memory and log as the engine would. Skip a due checkpoint
    /// while a capture holds the files, and wait for it only at the hard limit.
    pub(super) async fn enforce_policy(&mut self) -> Result<()> {
        let dirty = self.db.dirty_bytes();
        let elapsed = self.checkpointed.elapsed().as_secs();
        let stall = self.policy.should_stall(dirty);
        if !stall
            && !self
                .policy
                .should_checkpoint(dirty, self.db.wal_bytes(), elapsed)
        {
            return Ok(());
        }
        let _files = if stall {
            self.files.clone().lock_owned().await
        } else {
            match self.files.clone().try_lock_owned() {
                Ok(files) => files,
                Err(_) => return Ok(()),
            }
        };
        self.healthy = false;
        self.checkpoint_native()?;
        self.healthy = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// The capture and the commits share one thread here, so a commit that
    /// blocked on the engine's lease would hang the test.
    #[tokio::test]
    async fn local_checkpoints_yield_to_a_capture_until_the_hard_limit() {
        let store = Arc::new(object_store::throttle::ThrottledStore::new(
            object_store::memory::InMemory::new(),
            Default::default(),
        ));
        let repo = Repository::new(store.clone(), Path::from("data"), "db".into());
        let work = tempfile::tempdir().unwrap();
        let mut w = repo.create_object_writer(1, 2, work.path()).await.unwrap();
        w.commit(&[Change::Insert(1, 1)]).await.unwrap();
        // The engine must leave every trigger to the writer.
        w.policy.dirty_bytes = 1;
        let count = w.db.checkpoint_count_for_test();
        w.commit(&[Change::Insert(1, 2)]).await.unwrap();
        assert_eq!(w.db.checkpoint_count_for_test(), count + 1);

        // Get the capture stuck in its first uploads, then let commits run fast.
        let mut capture = Box::pin(w.begin_base().await.unwrap());
        store.config_mut(|c| c.wait_put_per_call = Duration::from_secs(1));
        let early = tokio::time::timeout(Duration::from_millis(50), &mut capture).await;
        assert!(early.is_err());
        store.config_mut(|c| c.wait_put_per_call = Duration::ZERO);
        // The files stay frozen while uploads run, not only before them.
        assert!(w.files.try_lock().is_err());
        let count = w.db.checkpoint_count_for_test();
        w.commit(&[Change::Insert(1, 3)]).await.unwrap();
        w.commit(&[Change::Insert(1, 4)]).await.unwrap();
        assert_eq!(w.db.checkpoint_count_for_test(), count);
        w.policy.max_dirty_bytes = 1;
        let next = [Change::Insert(1, 5)];
        let mut commit = Box::pin(w.commit(&next));
        let early = tokio::time::timeout(Duration::from_millis(50), &mut commit).await;
        assert!(early.is_err());
        let (images, version) = tokio::join!(capture, commit);
        assert_eq!(version.unwrap(), 5);
        assert_eq!(w.db.checkpoint_count_for_test(), count + 1);
        w.finish_base(images.unwrap()).await.unwrap();
        drop(w);
        let next = repo.recover_object_writer(2, work.path()).await.unwrap();
        assert_eq!(next.snapshot().unwrap().cardinality(1).unwrap(), 5);
    }
}
