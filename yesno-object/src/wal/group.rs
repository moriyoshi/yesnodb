//! FIFO admission above both remote WAL implementations. Each group is one
//! native transaction. Only the writer task owns the private uncommitted Db.
use super::*;
use std::time::Duration;
use tokio::{
    sync::{mpsc, oneshot, OwnedSemaphorePermit, Semaphore},
    time::{timeout_at, Instant},
};

/// Limits for one transaction and the waiting FIFO.
#[derive(Debug, Clone, Copy)]
pub struct GroupOptions {
    /// Maximum intentional delay from admission of the oldest request.
    pub max_wait: Duration,
    /// Target logical input bytes. An oversized request runs alone.
    pub max_bytes: usize,
    /// Maximum number of atomic submissions in a group.
    pub max_requests: usize,
    /// Number of pending commands before senders must wait for capacity.
    pub queue_capacity: usize,
    /// Logical byte budget for waiting writes. Larger requests reserve it all.
    pub queue_bytes: u32,
}

impl Default for GroupOptions {
    fn default() -> Self {
        Self {
            max_wait: Duration::from_millis(5),
            max_bytes: 1 << 20,
            max_requests: 1024,
            queue_capacity: 1024,
            queue_bytes: 16 << 20,
        }
    }
}

/// Every member of a failed group receives the same cause.
pub type GroupResult<T> = std::result::Result<T, Arc<Error>>;
type Reply<T> = oneshot::Sender<GroupResult<T>>;

struct Request {
    permit: OwnedSemaphorePermit,
    changes: Vec<Change>,
    bytes: usize,
    admitted: Instant,
    reply: Reply<u64>,
}

enum Command {
    Write(Request),
    Flush(Reply<u64>),
    Checkpoint(Reply<()>),
    MarkWal(Reply<WalSweep>, std::collections::HashSet<Path>),
    Snapshot(Reply<Snapshot>),
    Publish(Reply<Published>, OwnedSemaphorePermit),
    Shutdown(Reply<RemoteDb>),
}

/// Cloneable submission handle. Queue admission orders writes and barriers.
/// Cancelling a caller after admission discards its reply only.
#[derive(Clone)]
pub struct GroupCommit {
    tx: mpsc::Sender<Command>,
    budget: Arc<Semaphore>,
    limit: u32,
    publication: Arc<Semaphore>,
    repo: Repository,
}

impl RemoteDb {
    /// Start one worker on the current Tokio runtime. Dropping all handles
    /// drains admitted work while the runtime remains alive.
    pub fn grouped(self, options: GroupOptions) -> Result<GroupCommit> {
        self.ready()?;
        if options.queue_bytes == 0
            || options.queue_bytes as usize > Semaphore::MAX_PERMITS
            || options.queue_capacity == 0
            || options.queue_capacity > tokio::sync::Semaphore::MAX_PERMITS
            || options.max_bytes == 0
            || options.max_requests == 0
            || Instant::now().checked_add(options.max_wait).is_none()
        {
            return Err(Error::Invalid);
        }
        let (tx, rx) = mpsc::channel(options.queue_capacity);
        let repo = self.repo.clone();
        tokio::spawn(run(self, options, rx));
        Ok(GroupCommit {
            tx,
            budget: Arc::new(Semaphore::new(options.queue_bytes as usize)),
            limit: options.queue_bytes,
            publication: Arc::new(Semaphore::new(1)),
            repo,
        })
    }
}

impl GroupCommit {
    async fn send<T>(&self, make: impl FnOnce(Reply<T>) -> Command) -> GroupResult<T> {
        let slot = self
            .tx
            .reserve()
            .await
            .map_err(|_| Arc::new(Error::Closed))?;
        let (reply, result) = oneshot::channel();
        slot.send(make(reply));
        result
            .await
            .unwrap_or_else(|_| Err(Arc::new(Error::Unknown)))
    }

    /// Submit a nonempty batch. All members of one group share a version.
    /// Treat a persistence failure as an uncertain outcome and recover.
    pub async fn commit(&self, changes: Vec<Change>) -> GroupResult<u64> {
        if changes.is_empty() {
            return Err(Arc::new(Error::Invalid));
        }
        let mut bytes = 0usize;
        for change in &changes {
            let size = match change {
                Change::Insert(_, u64::MAX) | Change::Remove(_, u64::MAX) => {
                    return Err(Arc::new(Error::Invalid))
                }
                Change::Insert(..) | Change::Remove(..) => 17,
                Change::Delete(_) => 9,
                Change::Store(_, set) => {
                    if set.max() == Some(u64::MAX) {
                        return Err(Arc::new(Error::Invalid));
                    }
                    set.chunks()
                        .fold(9usize, |n, (_, c)| n.saturating_add(8 + c.payload_bytes()))
                }
            };
            bytes = bytes.saturating_add(size);
        }
        let permit = self
            .budget
            .clone()
            .acquire_many_owned(bytes.min(self.limit as usize) as u32)
            .await
            .map_err(|_| Arc::new(Error::Closed))?;
        self.send(move |reply| {
            Command::Write(Request {
                permit,
                changes,
                bytes,
                admitted: Instant::now(),
                reply,
            })
        })
        .await
    }

    /// Force preceding writes through the durability barrier.
    pub async fn flush(&self) -> GroupResult<u64> {
        self.send(Command::Flush).await
    }
    /// Capture the acknowledged state after all preceding requests.
    pub async fn snapshot(&self) -> GroupResult<Snapshot> {
        self.send(Command::Snapshot).await
    }
    /// Capture in FIFO order. Upload outside the worker while writes continue.
    pub async fn publish(&self) -> GroupResult<Published> {
        // Wait outside the FIFO so a slow upload cannot block new writes.
        let permit = self
            .publication
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| Arc::new(Error::Closed))?;
        self.send(|reply| Command::Publish(reply, permit)).await
    }
    /// Flush preceding groups and install a native recovery base. Commits
    /// continue during the upload and wait only for its start and its end.
    /// Requests made during one checkpoint share the next.
    pub async fn checkpoint_wal(&self) -> GroupResult<()> {
        self.send(Command::Checkpoint).await
    }
    /// Find retired recovery objects. The listing runs outside the worker, so
    /// only the ownership check waits in the FIFO. See [RemoteDb::mark_wal].
    pub async fn mark_wal(&self) -> GroupResult<WalSweep> {
        let listed = gc::list(&self.repo).await.map_err(Arc::new)?;
        self.send(|reply| Command::MarkWal(reply, listed)).await
    }
    /// Flush earlier requests and return the writer. Later commands are rejected.
    pub async fn shutdown(&self) -> GroupResult<RemoteDb> {
        self.send(Command::Shutdown).await
    }
}

type Capture = tokio::task::JoinHandle<Result<Vec<base::Image>>>;

/// At most one base capture runs beside the worker, for these callers.
#[derive(Default)]
struct Bases {
    running: Option<(Capture, Vec<Reply<()>>)>,
    waiting: Vec<Reply<()>>,
}
fn answer(replies: Vec<Reply<()>>, result: GroupResult<()>) {
    for reply in replies {
        let _ = reply.send(result.clone());
    }
}
impl Bases {
    async fn start(&mut self, db: &mut RemoteDb, replies: Vec<Reply<()>>) -> GroupResult<()> {
        match db.begin_base().await {
            Ok(capture) => {
                self.running = Some((tokio::spawn(capture), replies));
                Ok(())
            }
            Err(e) => {
                let e = Arc::new(e);
                answer(replies, Err(e.clone()));
                Err(e)
            }
        }
    }
    /// Resolves when a running capture ends, and never without one. Dropping
    /// this future loses nothing, unlike the installation that has to follow.
    async fn captured(&mut self) -> Result<Vec<base::Image>> {
        match &mut self.running {
            Some((task, _)) => task.await.unwrap_or(Err(Error::Unknown)),
            None => std::future::pending().await,
        }
    }
    /// Install a capture, then start the next one if callers are waiting.
    async fn finish(
        &mut self,
        db: &mut RemoteDb,
        images: Result<Vec<base::Image>>,
    ) -> GroupResult<()> {
        let replies = self.running.take().map_or(vec![], |(_, r)| r);
        let result = match images {
            Ok(images) => db.finish_base(images).await,
            Err(e) => Err(e),
        }
        .map_err(Arc::new);
        answer(replies, result.clone());
        if db.healthy && !self.waiting.is_empty() {
            let waiting = std::mem::take(&mut self.waiting);
            // The callers get the error.
            let _ = self.start(db, waiting).await;
        }
        result
    }
    async fn drain(&mut self, db: &mut RemoteDb) {
        while db.healthy && self.running.is_some() {
            let images = self.captured().await;
            let _ = self.finish(db, images).await;
        }
    }
    /// Bound the log directory before a commit. Wait for a running capture
    /// only at twice the target, and report its failure there.
    async fn before_commit(&mut self, db: &mut RemoteDb) -> GroupResult<()> {
        if self.running.is_some() && db.objects() / 2 >= db.checkpoint_target {
            let images = self.captured().await;
            self.finish(db, images).await?;
        }
        if self.running.is_none() && db.objects() >= db.checkpoint_target {
            self.start(db, vec![]).await?;
        }
        Ok(())
    }
}

async fn run(mut db: RemoteDb, options: GroupOptions, mut rx: mpsc::Receiver<Command>) {
    let mut pending = None;
    let mut bases = Bases::default();
    let mut publishing: Option<tokio::task::JoinHandle<()>> = None;
    loop {
        if !db.healthy {
            rx.close();
            break;
        }
        // A finished capture goes first, or steady writes could starve it.
        let ready = bases.running.as_ref().is_some_and(|(t, _)| t.is_finished());
        let next = if ready {
            Err(bases.captured().await)
        } else if let Some(c) = pending.take() {
            Ok(Some(c))
        } else {
            tokio::select! {
                biased;
                images = bases.captured() => Err(images),
                c = rx.recv() => Ok(c),
            }
        };
        let cmd = match next {
            Ok(Some(c)) => c,
            Ok(None) => return bases.drain(&mut db).await,
            Err(images) => {
                let _ = bases.finish(&mut db, images).await;
                continue;
            }
        };
        // Own the upload task across caller cancellation. Serialize publication
        // in capture order and finish any HEAD update before returning the Db.
        if matches!(cmd, Command::Publish(..) | Command::Shutdown(_)) {
            if let Some(task) = publishing.take() {
                if task.await.is_err() {
                    return;
                }
            }
        }
        match cmd {
            Command::Write(first) => {
                drop(first.permit);
                let deadline = first.admitted + options.max_wait;
                let mut changes = first.changes;
                let mut replies = vec![first.reply];
                let mut bytes = first.bytes;
                while replies.len() < options.max_requests && bytes < options.max_bytes {
                    // Include work already queued during the previous PUT even
                    // if its oldest request has consumed the delay budget.
                    let next = match rx.try_recv() {
                        Ok(c) => c,
                        Err(_) if Instant::now() >= deadline => break,
                        Err(_) => match timeout_at(deadline, rx.recv()).await {
                            Ok(Some(c)) => c,
                            _ => break,
                        },
                    };
                    match next {
                        Command::Write(r) if r.bytes <= options.max_bytes - bytes => {
                            bytes += r.bytes;
                            changes.extend(r.changes);
                            replies.push(r.reply);
                        }
                        other => {
                            pending = Some(other);
                            break;
                        }
                    }
                }
                let result = match bases.before_commit(&mut db).await {
                    Ok(()) => db.commit_batch(&changes).await.map_err(Arc::new),
                    Err(e) => Err(e),
                };
                for reply in replies {
                    let _ = reply.send(result.clone());
                }
            }
            Command::Flush(reply) => {
                let _ = reply.send(db.ready().map(|_| db.root.version).map_err(Arc::new));
            }
            Command::Checkpoint(reply) => {
                // A running capture may predate commits before this request.
                if bases.running.is_some() {
                    bases.waiting.push(reply);
                } else {
                    let _ = bases.start(&mut db, vec![reply]).await;
                }
            }
            Command::MarkWal(reply, listed) => {
                let _ = reply.send(db.fence_sweep(listed).await.map_err(Arc::new));
            }
            Command::Snapshot(reply) => {
                let _ = reply.send(db.snapshot().map_err(Arc::new));
            }
            Command::Publish(reply, permit) => match db.prepare_publication() {
                Ok(upload) => {
                    publishing = Some(tokio::spawn(async move {
                        let _ = reply.send(upload.await.map_err(Arc::new));
                        drop(permit);
                    }))
                }
                Err(e) => {
                    let _ = reply.send(Err(Arc::new(e)));
                }
            },
            Command::Shutdown(reply) => {
                rx.close();
                bases.drain(&mut db).await;
                let _ = reply.send(db.ready().map(|_| db).map_err(Arc::new));
                break;
            }
        }
    }
    if let Some((task, _)) = &bases.running {
        task.abort();
    }
    // A failed or stopped writer must never execute queued work.
    if let Some(command) = pending.take() {
        reject(command);
    }
    while let Some(command) = rx.recv().await {
        reject(command);
    }
}

fn reject(command: Command) {
    let error = Arc::new(Error::Closed);
    match command {
        Command::Write(Request { reply, .. }) | Command::Flush(reply) => {
            let _ = reply.send(Err(error));
        }
        Command::Checkpoint(reply) => {
            let _ = reply.send(Err(error));
        }
        Command::MarkWal(reply, _) => {
            let _ = reply.send(Err(error));
        }
        Command::Snapshot(reply) => {
            let _ = reply.send(Err(error));
        }
        Command::Publish(reply, _) => {
            let _ = reply.send(Err(error));
        }
        Command::Shutdown(reply) => {
            let _ = reply.send(Err(error));
        }
    }
}
