//! Group commit: many concurrent commits, one fsync.
//!
//! Measured before this existed: **1.00 fsync per commit**, 2 000 commits and
//! 2 000 syncs. Every writer paid for its own durability even when a dozen were
//! waiting on the same device at the same instant.
//!
//! # The leader
//!
//! A committer appends under the log's lock and comes away with a **target
//! LSN** — the log length its records end at. To become durable it needs
//! `synced >= target`, and it does not care who gets it there.
//!
//! So the first thread to find no sync in flight becomes the leader: it notes
//! the current length, **drops the lock**, fsyncs, retakes the lock, publishes
//! the new `synced`, and wakes everyone. Threads that arrived while it was
//! syncing waited on the condvar; those whose target it covered return without
//! touching the device at all.
//!
//! # Dropping the lock is the whole design
//!
//! A leader that fsynced while holding the log lock would serialize every
//! append behind every fsync, which is worse than no batching: the batch would
//! only ever contain writers that had *already* appended, and the ones queuing
//! behind the lock — the ones a batch exists to absorb — would be excluded by
//! construction. The fsync therefore goes through a **cloned descriptor** held
//! outside the mutex.
//!
//! This is also why `WalWriter` keeps `append` and `sync` separate rather than
//! offering one durable-append call.
//!
//! # What a waiter may assume
//!
//! Only that `synced >= target` when it returns `Ok`. Not that it was the
//! leader, not that exactly one fsync happened, and not that its own records
//! were the last in the batch. A failed fsync is reported to **every** waiter it
//! would have covered, because none of them can claim durability from it.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};

use crate::error::Result;
use crate::mvcc::Version;
use crate::wal::record::RecType;
use crate::wal::writer::WalWriter;

/// A log plus the machinery to share one fsync between concurrent committers.
pub struct GroupCommit {
    log: Mutex<WalWriter>,
    /// Set while a leader is fsyncing, so the next arrival waits instead of
    /// issuing a second sync for bytes already in flight.
    state: Mutex<SyncState>,
    woken: Condvar,
    /// Bytes currently in the log, mirrored out of the mutex.
    ///
    /// Exists so the **write path** can ask. `enforce_policy` runs on every
    /// commit and the checkpoint policy has a WAL-size trigger; answering it
    /// through `log.lock()` would take the hottest mutex in the system once per
    /// shard per commit, which is why the trigger was passed a constant `0`
    /// instead and sat dead. Maintained under the log lock, so it is exact
    /// rather than merely a hint.
    bytes: AtomicU64,
}

#[derive(Default)]
struct SyncState {
    /// Bytes known durable.
    synced: u64,
    /// A leader is in flight.
    in_flight: bool,
    /// Bumped every time recovery cuts the log or checkpointing replaces the
    /// active descriptor underneath the group.
    ///
    /// A leader drops the state lock across its fsync. Recovery may truncate the
    /// log, or a checkpoint may seal the descriptor being synced and install a
    /// new active one. The leader compares the epoch it started with and
    /// discards its result if the log layout moved.
    epoch: u64,
}

impl GroupCommit {
    pub fn new(log: WalWriter) -> Result<Self> {
        let synced = log.end_lsn();
        let bytes = AtomicU64::new(log.len());
        Ok(GroupCommit {
            log: Mutex::new(log),
            state: Mutex::new(SyncState {
                synced,
                in_flight: false,
                epoch: 0,
            }),
            woken: Condvar::new(),
            bytes,
        })
    }

    /// Bytes currently in the log, without taking its lock.
    #[inline]
    pub fn bytes(&self) -> u64 {
        self.bytes.load(Ordering::Relaxed)
    }

    /// Append records under the log lock, returning the LSN they end at.
    ///
    /// The closure runs with the lock held and must not block on anything that
    /// could wait for a sync — appends are supposed to be the fast half.
    pub fn append_with(&self, f: impl FnOnce(&mut WalWriter) -> Result<()>) -> Result<u64> {
        let mut log = self.log.lock().unwrap();
        f(&mut log)?;
        self.bytes.store(log.len(), Ordering::Relaxed);
        Ok(log.end_lsn())
    }

    /// Return once everything up to `target` is durable.
    pub fn sync_through(&self, target: u64) -> Result<()> {
        loop {
            let mut st = self.state.lock().unwrap();
            if st.synced >= target {
                return Ok(());
            }
            if st.in_flight {
                // Someone is already syncing. They may or may not cover us; the
                // loop re-checks rather than assuming.
                let _unused = self.woken.wait(st).unwrap();
                continue;
            }

            // Become the leader. Take the length *now*, so everything appended
            // before this moment rides along.
            let epoch = st.epoch;
            let (to, fsync_fd) = {
                let log = self.log.lock().unwrap();
                (log.end_lsn(), log.dup_for_sync()?)
            };
            st.in_flight = true;
            drop(st);

            // The log no longer reaches `target`: recovery cut it below us
            // between our append and this moment.
            //
            // This must return rather than loop. `synced` can never climb back
            // to a target whose bytes are gone, so the loop would become an
            // unbounded fsync storm on one shard with the commit never
            // returning — which is exactly what it did.
            //
            // Success is the right answer, not an error. Recovery retains only
            // the prefix its global watermark resolved, so the discarded
            // target cannot become visible.

            if to < target {
                let mut st = self.state.lock().unwrap();
                st.in_flight = false;
                drop(st);
                self.woken.notify_all();
                return Ok(());
            }

            let result = fsync_fd.sync_data();

            let mut st = self.state.lock().unwrap();
            st.in_flight = false;
            // Only publish if the log did not move underneath the fsync; see
            // `SyncState::epoch`.
            if result.is_ok() && st.epoch == epoch {
                st.synced = st.synced.max(to);
                let mut log = self.log.lock().unwrap();
                log.note_synced(to);
                // `synced` above the log's length means a target beyond the end
                // of the log counts as durable, so later commits skip their
                // fsync entirely. That is the silent half of the truncation
                // race, and it is invisible unless asserted: nothing fails, the
                // writes simply stop being durable. Checked here so the
                // concurrency suite exercises it.
                debug_assert!(
                    st.synced <= log.end_lsn(),
                    "durable mark {} is past a log ending at lsn {}",
                    st.synced,
                    log.end_lsn()
                );
            }
            drop(st);
            self.woken.notify_all();

            // A failed fsync is every covered waiter's failure, not just ours.
            result.map_err(crate::wal::writer::io_err)?;
        }
    }

    /// Append one record and make it durable. Convenience for single writes.
    pub fn append_and_sync(
        &self,
        rtype: RecType,
        version: Version,
        term: u64,
        body: Vec<u8>,
    ) -> Result<()> {
        let target = self.append_with(|w| w.append(rtype, version, term, body).map(|_| ()))?;
        self.sync_through(target)
    }

    /// Append one stamped commit marker and make it durable.
    ///
    /// The abort path's write: an `Abort` must be durable *before* its slot is
    /// resolved in memory, or a crash in the gap leaves a version resolved
    /// nowhere on disk.
    pub fn append_marker_and_sync(
        &self,
        rtype: RecType,
        version: Version,
        term: u64,
        time: u64,
    ) -> Result<()> {
        let target =
            self.append_with(|w| w.append_marker(rtype, version, term, time).map(|_| ()))?;
        self.sync_through(target)
    }

    /// The LSN everything before which is known durable.
    pub fn synced(&self) -> u64 {
        self.state.lock().unwrap().synced
    }

    /// Whether everything through `target` is durable, or can no longer be:
    /// a target recovery cut away is covered, exactly as in
    /// [`Self::sync_through`], or a waiter would sync for ever.
    pub fn covers(&self, target: u64) -> bool {
        let st = self.state.lock().unwrap();
        st.synced >= target || self.log.lock().unwrap().end_lsn() < target
    }

    /// The log's end, if anything before it is not yet durable.
    fn unsynced_end(&self) -> Option<u64> {
        let st = self.state.lock().unwrap();
        let end = self.log.lock().unwrap().end_lsn();
        (st.synced < end).then_some(end)
    }

    /// The log itself, for the checkpointer and diagnostics.
    pub fn log(&self) -> std::sync::MutexGuard<'_, WalWriter> {
        self.log.lock().unwrap()
    }

    /// Roll the active generation and re-publish sync state atomically.
    ///
    /// # Why this cannot be two calls
    ///
    /// It was: the checkpointer truncated under the log lock, dropped it, then
    /// called a separate `reset_synced`. In that gap a leader that had taken
    /// its length *before* the cut could publish it *after*, leaving `synced`
    /// past the end of a log that no longer held those bytes — at which point
    /// every later target looks already-durable and **skips its fsync**. That
    /// is a silent durability hole: nothing fails, the writes simply stop being
    /// durable. Holding both locks across the cut and the epoch bump is what
    /// makes the leader's stale result discardable.
    ///
    /// Locks are taken `state` then `log`, matching [`GroupCommit::sync_through`].
    /// Do not reverse them.
    ///
    /// # Two cuts, and they are not the same operation
    ///
    /// [`Self::truncate`] drops the suffix **above** an LSN. Checkpoint rollover
    /// seals the active generation and reclaims whole sealed generations below
    /// the retention floor.
    ///
    /// The checkpoint's rollover: seal the active file, then reclaim every
    /// complete generation the retention floor no longer protects.
    ///
    /// `through_lsn` guards the roll as well as naming it. The caller took that
    /// LSN under the shard's write lock, and the check must hold under *this*
    /// lock too, or the generation boundary would no longer describe the
    /// checkpoint interval. Returns whether it rolled.
    pub fn rotate_and_reclaim_if_quiet(
        &self,
        through_lsn: u64,
        reclaim_through: u64,
    ) -> Result<Option<GenerationRoll>> {
        let mut st = self.state.lock().unwrap();
        let mut log = self.log.lock().unwrap();
        if log.end_lsn() != through_lsn {
            return Ok(None);
        }
        let old_base_lsn = log.base();
        log.rotate()?;
        let bytes_reclaimed = log.reclaim_through(reclaim_through)?;
        let new_base_lsn = log.base();
        self.bytes.store(log.len(), Ordering::Relaxed);
        st.synced = through_lsn;
        // Invalidates any leader currently in flight; see the note above.
        st.epoch += 1;
        drop(log);
        drop(st);
        // Wakes waiters whose target the cut just made unreachable, so they
        // resolve now rather than sleeping until some unrelated commit.
        self.woken.notify_all();
        Ok(Some(GenerationRoll {
            old_base_lsn,
            new_base_lsn,
            bytes_reclaimed,
        }))
    }

    /// Recovery's cut: drop everything at or above `to`.
    ///
    /// Recovery truncates at the first record above `global_cv`, and it runs
    /// before any committer exists — but the durable mark still has to come
    /// down with the log. `GroupCommit::new` captured `synced` from the log's
    /// *pre-truncation* end, so leaving it would make the first commits after
    /// every recovering open skip their fsync.
    pub fn truncate(&self, to: u64) -> Result<()> {
        let mut st = self.state.lock().unwrap();
        let mut log = self.log.lock().unwrap();
        log.truncate_to(to)?;
        self.bytes.store(log.len(), Ordering::Relaxed);
        st.synced = st.synced.min(log.end_lsn());
        st.epoch += 1;
        drop(log);
        drop(st);
        self.woken.notify_all();
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GenerationRoll {
    pub old_base_lsn: u64,
    pub new_base_lsn: u64,
    pub bytes_reclaimed: u64,
}

/// Durability rounds across every shard's log, carried out by the committers
/// waiting on them.
///
/// # Why rounds and not one group per shard alone
///
/// Each shard's [`GroupCommit`] batches the commits *on that shard*, so with N
/// shards the device sees N independent streams of `fdatasync`, each starting
/// whenever its own leader happens to, and a multi-shard commit used to sync its
/// participants one after another. A round lists every shard with unsynced
/// records at one instant, and the waiting committers issue those syncs in one
/// burst, which the block layer can merge into fewer device flushes. Commits
/// that arrive during a round wait for it to close and batch into the next.
///
/// Measured 2026-11-30 on ext4 NVMe, 32 committers, half single-key commits and
/// half four-key batches, 8 shards: 5 500 commits a second and a single-key
/// p50 of 4.9 ms, p99 9.9 ms, before; 10 500, 3.1 ms and 5.0 ms with rounds.
/// The count of syncs per commit did not change (0.43), so the gain is in what
/// each sync costs. With 4 committers throughput is unchanged and four-key
/// batches are faster (p50 4.5 to 3.7 ms), while single-key commits pay about
/// 0.7 ms at p50 when they help with another shard's sync. A variant in which
/// committers synced only their own shards measured exactly like no rounds:
/// the burst, not the bookkeeping, is what helps.
///
/// **A single-shard commit must not skip the round either**, though it has
/// nothing of its own to align. Measured 2026-12-02 on an all-single-shard
/// workload, 4 shards, three interleaved runs: syncing only its own shard
/// raised p50 from 2.0 to 5.0 ms at 5 000-20 000 commits a second, and p99 from
/// 2.9 to 6.6 ms. The acknowledgement waits for the visible watermark, which
/// passes a version only once every earlier version on *every* shard is
/// durable, so a commit waits for the other shards' syncs whether or not it
/// syncs them. The round keeps those syncs in step. With rounds, 4 shards cost
/// only about 0.25 ms of p50 over 1 shard on that workload.
///
/// # Who syncs what
///
/// Whoever is waiting, because this crate spawns no threads (see
/// `crate::dispatch`), and a single leader syncing N shards would serialize N
/// flushes. A committer takes its own shard's sync first, so one whose sync is
/// still queued returns as soon as that is done, then helps with the rest.
/// Every sync goes through that shard's own [`GroupCommit::sync_through`], so
/// the per-shard rules (the epoch check and truncation) still hold.
///
/// A failed sync fails the round, and every waiter on that round gets the
/// error rather than retrying a sync the kernel may since have marked clean.
///
/// With one shard there is nothing to align, and `WriteBatch::commit` calls the
/// group directly: a round there only added a second lock and wake-up, measured
/// at about 5% throughput and 1 ms of p99.
#[derive(Default)]
pub struct SyncRound {
    state: Mutex<RoundState>,
    woken: Condvar,
}

#[derive(Default)]
struct RoundState {
    open: bool,
    /// Syncs of the open round not yet taken: a log's index and the end it
    /// must reach. Reused across rounds, so a round allocates nothing.
    jobs: Vec<(usize, u64)>,
    /// Syncs taken and not yet finished.
    running: usize,
    /// Bumped as each round closes.
    generation: u64,
    /// The first error of the open round.
    error: Option<crate::error::CodecError>,
    /// The error the round numbered `.0` closed with.
    failed: Option<(u64, crate::error::CodecError)>,
}

impl SyncRound {
    /// Return once every `( log, target )` in `targets` is durable.
    ///
    /// `logs( i )` is the log with index `i`, for `i` in `0..n`.
    pub fn sync_through<'a>(
        &self,
        n: usize,
        logs: &dyn Fn(usize) -> &'a GroupCommit,
        targets: &[(usize, u64)],
    ) -> Result<()> {
        loop {
            if targets.iter().all(|&(i, t)| logs(i).covers(t)) {
                return Ok(());
            }
            let mut st = self.state.lock().unwrap();
            if !st.open {
                st.jobs.clear();
                for i in 0..n {
                    if let Some(end) = logs(i).unsynced_end() {
                        st.jobs.push((i, end));
                    }
                }
                if st.jobs.is_empty() {
                    // Synced by someone else since the check above.
                    continue;
                }
                st.open = true;
                st.error = None;
            }
            // Its own shard first, so a commit whose sync is still queued
            // returns as soon as that one is done; otherwise help with the
            // round, so its syncs are issued together.
            let own = st
                .jobs
                .iter()
                .position(|&(i, _)| targets.iter().any(|&(t, _)| t == i));
            let job = match own {
                Some(k) => Some(st.jobs.swap_remove(k)),
                None => st.jobs.pop(),
            };
            if let Some((i, end)) = job {
                st.running += 1;
                drop(st);
                let result = logs(i).sync_through(end);
                let mut st = self.state.lock().unwrap();
                st.running -= 1;
                if let Err(e) = result {
                    st.error.get_or_insert(e);
                }
                if st.jobs.is_empty() && st.running == 0 {
                    st.open = false;
                    let generation = st.generation;
                    st.generation += 1;
                    if let Some(e) = st.error.take() {
                        st.failed = Some((generation, e.clone()));
                        drop(st);
                        self.woken.notify_all();
                        return Err(e);
                    }
                    drop(st);
                    self.woken.notify_all();
                }
                continue;
            }
            // Every sync of the open round is taken: wait for it to close.
            let generation = st.generation;
            while st.open && st.generation == generation {
                st = self.woken.wait(st).unwrap();
            }
            if let Some((g, e)) = &st.failed {
                if *g == generation && !targets.iter().all(|&(i, t)| logs(i).covers(t)) {
                    return Err(e.clone());
                }
            }
        }
    }
}

/// Holding a commit between appending to a log and waiting for it to be
/// durable, so a test can arrange "these records are appended and not yet
/// durable" at an exact moment. Test builds only.
#[cfg(test)]
pub(crate) mod test_hold {
    use std::path::{Path, PathBuf};
    use std::sync::{Condvar, Mutex};

    struct State {
        held: Vec<PathBuf>,
        waiting: Vec<PathBuf>,
    }

    static STATE: Mutex<State> = Mutex::new(State {
        held: Vec::new(),
        waiting: Vec::new(),
    });
    static CHANGED: Condvar = Condvar::new();

    /// Hold every commit to the log at `path`, after its append, until
    /// [`release`].
    pub(crate) fn hold(path: &Path) {
        STATE.lock().unwrap().held.push(path.to_path_buf());
    }

    pub(crate) fn release(path: &Path) {
        STATE.lock().unwrap().held.retain(|p| p != path);
        CHANGED.notify_all();
    }

    /// Wait until a commit to the log at `path` is being held.
    pub(crate) fn wait_until_waiting(path: &Path) {
        let mut st = STATE.lock().unwrap();
        while !st.waiting.iter().any(|p| p == path) {
            st = CHANGED.wait(st).unwrap();
        }
    }

    pub(crate) fn pause_if_held(path: &Path) {
        let mut st = STATE.lock().unwrap();
        if !st.held.iter().any(|p| p == path) {
            return;
        }
        st.waiting.push(path.to_path_buf());
        CHANGED.notify_all();
        while st.held.iter().any(|p| p == path) {
            st = CHANGED.wait(st).unwrap();
        }
        if let Some(k) = st.waiting.iter().position(|p| p == path) {
            st.waiting.swap_remove(k);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Barrier};

    fn tmp(tag: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("yesno-grp-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_file(&p);
        p
    }

    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = crate::wal::remove_log_generations(&self.0);
            let _ = std::fs::remove_file(&self.0);
        }
    }

    /// Committers on several logs, each waiting through a [`SyncRound`] for a
    /// random subset of them. Every target must be durable when its wait
    /// returns, and no interleaving may leave a round open with nobody to close
    /// it, which would hang this test rather than fail it.
    #[test]
    fn a_round_makes_every_waiters_targets_durable_across_logs() {
        const LOGS: usize = 4;
        let paths: Vec<_> = (0..LOGS).map(|i| tmp(&format!("round-{i}"))).collect();
        let _cleanup: Vec<_> = paths.iter().cloned().map(Cleanup).collect();
        let logs: Arc<Vec<GroupCommit>> = Arc::new(
            paths
                .iter()
                .map(|p| GroupCommit::new(WalWriter::open(p, 0).unwrap()).unwrap())
                .collect(),
        );
        let round = Arc::new(SyncRound::default());
        let version = Arc::new(AtomicU64::new(1));
        let threads: Vec<_> = (0..8u64)
            .map(|t| {
                let (logs, round, version) = (logs.clone(), round.clone(), version.clone());
                std::thread::spawn(move || {
                    let mut x = 0x9e37_79b9_7f4a_7c15u64 ^ (t + 1);
                    for _ in 0..150 {
                        x ^= x << 13;
                        x ^= x >> 7;
                        x ^= x << 17;
                        let v = version.fetch_add(1, Ordering::Relaxed);
                        let mut targets = Vec::new();
                        for i in 0..LOGS {
                            if x >> i & 1 == 1 || (i == 0 && x & 0xf == 0) {
                                let to = logs[i]
                                    .append_with(|w| {
                                        w.append(RecType::ChunkDelta, v, 0, vec![t as u8; 16])
                                            .map(|_| ())
                                    })
                                    .unwrap();
                                targets.push((i, to));
                            }
                        }
                        round.sync_through(LOGS, &|i| &logs[i], &targets).unwrap();
                        for &(i, to) in &targets {
                            assert!(logs[i].covers(to), "log {i} not durable through {to}");
                        }
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
    }

    /// A target recovery cut away is covered: the round must return rather
    /// than open round after round for bytes that can never become durable.
    #[test]
    fn a_round_does_not_wait_for_a_target_that_was_cut_away() {
        let p = tmp("round-cut");
        let _c = Cleanup(p.clone());
        let g = GroupCommit::new(WalWriter::open(&p, 0).unwrap()).unwrap();
        let keep = g
            .append_with(|w| w.append(RecType::ChunkDelta, 1, 0, vec![1; 8]).map(|_| ()))
            .unwrap();
        let lost = g
            .append_with(|w| w.append(RecType::ChunkDelta, 2, 0, vec![2; 8]).map(|_| ()))
            .unwrap();
        g.truncate(keep).unwrap();
        let logs = [g];
        SyncRound::default()
            .sync_through(1, &|i| &logs[i], &[(0, lost)])
            .unwrap();
    }

    #[test]
    fn a_single_writer_still_syncs_its_own_records() {
        let p = tmp("solo");
        let _c = Cleanup(p.clone());
        let g = GroupCommit::new(WalWriter::open(&p, 0).unwrap()).unwrap();

        g.append_and_sync(RecType::ChunkDelta, 1, 0, vec![1; 8])
            .unwrap();
        assert_eq!(g.log().syncs(), 1);
        g.append_and_sync(RecType::ChunkDelta, 2, 0, vec![2; 8])
            .unwrap();
        assert_eq!(
            g.log().syncs(),
            2,
            "sequential commits cannot share a batch"
        );
    }

    #[test]
    fn a_target_already_covered_costs_no_sync() {
        let p = tmp("covered");
        let _c = Cleanup(p.clone());
        let g = GroupCommit::new(WalWriter::open(&p, 0).unwrap()).unwrap();

        let target = g
            .append_with(|w| w.append(RecType::ChunkDelta, 1, 0, vec![3; 8]).map(|_| ()))
            .unwrap();
        g.sync_through(target).unwrap();
        let after = g.log().syncs();
        // Same target again, and an earlier one: both are already durable.
        g.sync_through(target).unwrap();
        g.sync_through(0).unwrap();
        assert_eq!(g.log().syncs(), after, "a covered target must not resync");
    }

    /// A target recovery cut away must resolve, not spin.
    ///
    /// A synthetic committer holds a target above the suffix recovery keeps.
    /// `synced` can never climb back to it, so `sync_through` must not become an
    /// unbounded fsync loop on an empty active generation.
    ///
    /// It is safe to report success because recovery has rejected that version;
    /// no caller may publish it afterward.
    #[test]
    fn a_target_the_log_no_longer_reaches_resolves_instead_of_spinning() {
        use std::sync::mpsc;
        use std::time::Duration;

        let p = tmp("truncated-target");
        let _c = Cleanup(p.clone());
        let g = Arc::new(GroupCommit::new(WalWriter::open(&p, 0).unwrap()).unwrap());

        let target = g
            .append_with(|w| w.append(RecType::ChunkDelta, 1, 0, vec![9; 64]).map(|_| ()))
            .unwrap();
        assert!(target > 0, "the append must have produced a real target");

        // Recovery rejects the only appended version.
        g.truncate(0).unwrap();
        assert_eq!(g.log().end_lsn(), 0);

        let (tx, rx) = mpsc::channel();
        let g2 = g.clone();
        std::thread::spawn(move || {
            let _ = tx.send(g2.sync_through(target));
        });
        let got = rx.recv_timeout(Duration::from_secs(5));
        let got = got.expect("sync_through spun forever on a target recovery cut away");
        assert!(
            got.is_ok(),
            "a recovery-rejected target is not an I/O error"
        );
    }

    /// Recovery's cut must bring the durable mark down with it.
    ///
    /// `GroupCommit::new` captures `synced` from the log's length at open.
    /// Recovery then truncates at the first record above `global_cv`. Cutting
    /// the log without moving `synced` leaves the mark past the new end, and
    /// every commit whose target lands below it returns durable **without
    /// fsyncing** — silent, since nothing fails.
    #[test]
    fn recovery_truncation_brings_the_durable_mark_down() {
        let p = tmp("recovery-cut");
        let _c = Cleanup(p.clone());

        // A log with several records, all durable.
        let g = GroupCommit::new(WalWriter::open(&p, 0).unwrap()).unwrap();
        for v in 0..8u64 {
            g.append_and_sync(RecType::ChunkDelta, v, 0, vec![5; 32])
                .unwrap();
        }
        let full = g.log().len();
        drop(g);

        // Reopen, as an opening `Db` would, then cut back as recovery does.
        let g = GroupCommit::new(WalWriter::open(&p, 0).unwrap()).unwrap();
        assert_eq!(g.log().len(), full);
        let cut_to = full / 2;
        g.truncate(cut_to).unwrap();

        // The next commit lands below the *old* mark. It must still fsync.
        let before = g.log().syncs();
        g.append_and_sync(RecType::ChunkDelta, 99, 0, vec![6; 16])
            .unwrap();
        assert!(
            g.log().syncs() > before,
            "a commit below the pre-truncation durable mark skipped its fsync"
        );
        assert!(
            g.log().len() <= full,
            "the log should not have grown past where it was cut from"
        );
    }

    /// The property the whole module exists for.
    #[test]
    fn concurrent_committers_share_fsyncs() {
        let p = tmp("batch");
        let _c = Cleanup(p.clone());
        let g = Arc::new(GroupCommit::new(WalWriter::open(&p, 0).unwrap()).unwrap());

        let threads = 16usize;
        let each = 40u64;
        let gate = Arc::new(Barrier::new(threads));
        let commits = Arc::new(AtomicU64::new(0));

        let hs: Vec<_> = (0..threads)
            .map(|t| {
                let g = g.clone();
                let gate = gate.clone();
                let commits = commits.clone();
                std::thread::spawn(move || {
                    gate.wait();
                    for i in 0..each {
                        g.append_and_sync(RecType::ChunkDelta, t as u64 * each + i, 0, vec![7; 16])
                            .unwrap();
                        commits.fetch_add(1, Ordering::Relaxed);
                    }
                })
            })
            .collect();
        for h in hs {
            h.join().unwrap();
        }

        let n = commits.load(Ordering::Relaxed);
        let syncs = g.log().syncs();
        // The point is fewer syncs than commits. How many fewer depends on
        // timing, so the assertion is the direction, not a ratio — a threshold
        // tuned to this machine would be a flaky test on another.
        assert!(
            syncs < n,
            "{syncs} fsyncs for {n} concurrent commits: nothing batched"
        );
        // And every record must still be there.
        let bytes = g.log().read_all().unwrap();
        assert_eq!(crate::wal::Scanner::new(&bytes, 0).count() as u64, n);
    }
}
