//! The log writer: immutable generations plus one active file per shard.
//!
//! # Why this did not exist until now
//!
//! `record` could frame and scan, `recover` could plan a replay, and
//! `crash_matrix` tested both hard — but nothing owned a file or appended to
//! one, so `Db` never wrote a record and a commit was durable only once a
//! checkpoint had run. The gap was invisible to every test because they all
//! checkpoint explicitly and none crashes.
//!
//! # `lsn` is a byte offset — in the shard's whole history, not in one file
//!
//! Not a counter. The offset a record starts at *is* its LSN, so a cursor is a
//! seek and a byte range shipped to a follower is offset-identical on both
//! sides. That last property is what makes the replication design work without
//! re-framing, and it is why `append` returns an offset rather than a sequence
//! number.
//!
//! A checkpoint seals `shard-NNNN.wal` by renaming it to
//! `shard-NNNN.wal.<base-lsn>` and creates a new active file. Sealed generations
//! are immutable and are reclaimed only as whole files. The filename is an
//! index; the first record still carries the generation's base.
//!
//! # Where the base comes from, and why the log answers for itself
//!
//! From the log's **own first record**, whose header carries the LSN it was
//! written at. A log is therefore self-describing and a reopen cannot disagree
//! with it.
//!
//! The one case that has no first record is an empty active generation. Its base
//! is the end of the newest sealed generation, or the checkpoint's
//! `wal_replay_lsn` when no retained generation remains.
//!
//! # The active file is zero-filled ahead of the log
//!
//! Appending to the end of a file makes every `fdatasync` also persist the new
//! file size, a journal commit on ext4. Measured 2026-11-30 on ext4 NVMe, 4 KiB
//! writes: 3.5 ms p50 to extend a file, 1.1 ms p50 to overwrite a file already
//! that long, and a single-row commit cost exactly the first, because it does
//! exactly one `fdatasync`. Reserving blocks without changing the size
//! (`fallocate --keep-size`), a sparse `set_len`, and a size-changing `fallocate`
//! all measured like the first, because a first write into a block still
//! changes metadata. Only real zeros help. So the writer writes zeros
//! [`PREALLOC_CHUNK`] at a time ahead of [`WalWriter::end_lsn`], syncs them
//! once, and commits then overwrite in place.
//!
//! **That makes the file longer than the log**, and three rules keep every
//! reader correct:
//!
//! - **Past the logical end there are only zeros.** [`WalWriter::open`] cuts the
//!   active file at the end of its last valid record, so no stale or torn bytes
//!   survive behind the zeros. A stale *valid* record would otherwise sit at
//!   exactly the offset its header names and decode as live once new records
//!   reach it. Recovery's own cut is at or below that point and still removes
//!   everything after it.
//! - **A sealed generation is exactly its log.** [`WalWriter::rotate`] trims
//!   the zeros before the rename, so a sealed file's length stays its logical
//!   length, which the contiguity check relies on.
//! - **Readers ask for the logical end, never the file length.**
//!   [`log_bounds`] and [`read_log_range`] take it from the live writer in this
//!   process when there is one, which is the replication leader's 50 ms poll,
//!   and otherwise from a scan that stops at the first zero header.
//!
//! # Durability is explicit
//!
//! `append` writes; only `sync` makes it durable. They are separate so a batch
//! spanning several shards can append to all of them under their locks and then
//! fsync once per shard *after* the locks are released — which is what makes
//! group commit possible at all. A writer that synced inside `append` would
//! hold every shard lock across every fsync.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use crate::error::{CodecError, Result};

/// The crate's error type predates `io`; map rather than widen it here, exactly
/// as `db::store` does.
pub(crate) fn io_err(e: std::io::Error) -> CodecError {
    CodecError::Invariant(match e.kind() {
        std::io::ErrorKind::NotFound => "write-ahead log not found",
        std::io::ErrorKind::PermissionDenied => "permission denied on the log",
        _ => "write-ahead log I/O error",
    })
}
use crate::mvcc::Version;
use crate::wal::record::{RecType, Record};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Generation {
    path: PathBuf,
    base: u64,
    len: u64,
}

impl Generation {
    fn end(&self) -> u64 {
        self.base + self.len
    }
}

/// How far ahead of the log the active file is zero-filled, and in what steps.
///
/// One step costs a write of this many zeros and one sync, inside the append
/// that crosses into it, so it is a latency spike once per step. 4 MiB keeps
/// that to a few milliseconds on an NVMe device; PostgreSQL uses 16 MiB segments.
pub const PREALLOC_CHUNK: u64 = 4 << 20;

/// The logical extent of each live writer's active file in this process, so
/// that [`log_bounds`] and [`read_log_range`] can answer without scanning.
///
/// Keyed by the canonical path. A writer publishes `( active_base, active_len )`
/// after every change and removes its entry when dropped.
type LiveEnds = Mutex<std::collections::HashMap<PathBuf, Arc<Mutex<(u64, u64)>>>>;

fn live_ends() -> &'static LiveEnds {
    static LIVE: OnceLock<LiveEnds> = OnceLock::new();
    LIVE.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

fn live_end(path: &Path) -> Option<(u64, u64)> {
    let key = std::fs::canonicalize(path).ok()?;
    let entry = live_ends()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&key)
        .cloned()?;
    let end = *entry.lock().unwrap_or_else(|e| e.into_inner());
    Some(end)
}

/// Immutable sealed generations followed by one append-only active file.
pub struct WalWriter {
    file: File,
    path: PathBuf,
    sealed: Vec<Generation>,
    /// The LSN of byte 0 of the active file.
    active_base: u64,
    active_len: u64,
    /// The active file's length: `active_len` plus the zeros written ahead of
    /// it. Everything from `active_len` to here is zero.
    allocated: u64,
    /// This writer's entry in [`live_ends`], and the key it is filed under.
    live: Arc<Mutex<(u64, u64)>>,
    live_key: Option<PathBuf>,
    /// First record LSN for each commit version still retained, in file order.
    version_starts: Vec<(Version, u64)>,
    /// Durable **through this LSN** as of the last sync.
    ///
    /// An LSN rather than a byte count, because every target it is compared
    /// against comes from [`Self::end_lsn`]. Mixing the two would make a log
    /// with a reclaimed prefix look durable past its own end.
    synced: u64,
    /// fsyncs actually issued.
    ///
    /// The measure of whether group commit is doing anything: the design has a
    /// leader batching concurrent waiters into one `fdatasync`, and without it N
    /// concurrent commits cost N syncs. Wall-clock cannot distinguish those on a
    /// machine with a fast device; a count can.
    syncs: u64,
}

impl WalWriter {
    /// Open, creating if absent. Appends continue from the existing length.
    ///
    /// `base_if_empty` is used **only** when the file has no readable first
    /// record; otherwise the log's own first record names the base. See the
    /// module note for why the file outranks the caller here.
    pub fn open(path: impl AsRef<Path>, base_if_empty: u64) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let sealed = discover_generations_stable(&path)?;
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(io_err)?;
        let active_len = file.metadata().map_err(io_err)?.len();

        // Exactly the first frame — a log can be gigabytes, and reading a fixed
        // prefix instead gets the wrong answer whenever that frame is bigger
        // than the prefix, because `peek_lsn` verifies a CRC over the whole
        // thing and answers `None` when it stops short. The frame says how long
        // it is; ask it.
        let active_base = if active_len == 0 {
            sealed.last().map_or(base_if_empty, Generation::end)
        } else {
            read_first_frame(&mut file, active_len)?
                .as_deref()
                .and_then(Record::peek_lsn)
                .unwrap_or(base_if_empty)
        };

        if sealed
            .last()
            .is_some_and(|generation| generation.end() != active_base)
        {
            return Err(CodecError::Invariant("WAL generations are not contiguous"));
        }

        // Cut at the end of the last valid record. Past it there may be the
        // zeros this writer wrote ahead, or the torn tail of a crash, and the
        // zero-fill rule needs it to be nothing at all. Recovery cuts at or
        // below this point anyway, and a restore appends from exactly here.
        let logical = if active_len == 0 {
            0
        } else {
            scan_active_end(&mut file, active_len, active_base)?
        };
        if logical < active_len {
            file.set_len(logical).map_err(io_err)?;
            file.sync_all().map_err(io_err)?;
        }
        let active_len = logical;

        let live_key = std::fs::canonicalize(&path).ok();
        let live = Arc::new(Mutex::new((active_base, active_len)));
        if let Some(key) = &live_key {
            live_ends()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(key.clone(), Arc::clone(&live));
        }
        let mut writer = WalWriter {
            file,
            path,
            sealed,
            active_base,
            active_len,
            allocated: active_len,
            live,
            live_key,
            version_starts: Vec::new(),
            synced: active_base + active_len,
            syncs: 0,
        };
        writer.rebuild_version_starts()?;
        Ok(writer)
    }

    /// Publish the logical extent to [`live_ends`] after a change.
    fn publish(&self) {
        *self.live.lock().unwrap_or_else(|e| e.into_inner()) = (self.active_base, self.active_len);
    }

    /// Write `bytes` at the logical end, zero-filling ahead first if they
    /// would pass it.
    ///
    /// The zeros are synced at once, so that the commits which later overwrite
    /// them find the file already that long and sync without a size change.
    fn write_at_end(&mut self, bytes: &[u8]) -> Result<()> {
        let need = self.active_len + bytes.len() as u64;
        if need > self.allocated {
            let target = need.div_ceil(PREALLOC_CHUNK) * PREALLOC_CHUNK;
            let zeros = vec![0u8; (1 << 20).min((target - self.allocated) as usize)];
            let mut at = self.allocated;
            while at < target {
                let n = zeros.len().min((target - at) as usize);
                write_all_at(&self.file, at, &zeros[..n])?;
                at += n as u64;
            }
            self.file.sync_data().map_err(io_err)?;
            self.allocated = target;
        }
        write_all_at(&self.file, self.active_len, bytes)?;
        self.active_len = need;
        self.publish();
        Ok(())
    }

    /// The first retained LSN across all generations.
    #[inline]
    pub fn base(&self) -> u64 {
        self.sealed
            .first()
            .map_or(self.active_base, |generation| generation.base)
    }

    /// Bytes retained across sealed and active generations.
    ///
    /// Not the next LSN — see [`Self::end_lsn`]. This is the size metric
    /// ( checkpoint policy, diagnostics ); the two agree only in a log that has
    /// never been cut, which is what made mixing them up invisible.
    #[inline]
    pub fn len(&self) -> u64 {
        self.sealed
            .iter()
            .map(|generation| generation.len)
            .sum::<u64>()
            + self.active_len
    }

    /// The LSN the next record will occupy.
    #[inline]
    pub fn end_lsn(&self) -> u64 {
        self.active_base + self.active_len
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// First retained record above `version`, or the logical end when none is.
    ///
    /// A checkpoint may seal through [`Self::end_lsn`] but may reclaim only
    /// through this position. They differ when a commit has appended while its
    /// group fsync is still in flight and therefore is not visible yet.
    pub fn first_lsn_after(&self, version: Version) -> u64 {
        self.version_starts
            .iter()
            .find_map(|&(commit_version, lsn)| (commit_version > version).then_some(lsn))
            .unwrap_or_else(|| self.end_lsn())
    }

    /// Frame and append one record, returning the LSN it was written at.
    ///
    /// Not durable until [`sync`]. The record's own `lsn` field is set to the
    /// offset it lands at, redundantly with its position, so a scan that has
    /// lost framing can detect that rather than confidently decoding rubbish.
    ///
    /// [`sync`]: WalWriter::sync
    pub fn append(
        &mut self,
        rtype: RecType,
        commit_version: Version,
        term: u64,
        body: Vec<u8>,
    ) -> Result<u64> {
        let lsn = self.end_lsn();
        let rec = Record::new(rtype, lsn, commit_version, term, body);
        self.write_at_end(&rec.encode())?;
        self.note_version_start(commit_version, lsn);
        Ok(lsn)
    }

    /// Frame and append a *stamped* commit marker — `ShardCommit` or `Abort`.
    ///
    /// Separate from [`WalWriter::append`] so the flag and the body stay in one
    /// place: a caller that set [`FLAG_COMMIT_TIME`] but forgot the body, or the
    /// reverse, would produce a frame that decodes as garbage or as unstamped.
    ///
    /// [`FLAG_COMMIT_TIME`]: crate::wal::record::FLAG_COMMIT_TIME
    pub fn append_marker(
        &mut self,
        rtype: RecType,
        commit_version: Version,
        term: u64,
        time: u64,
    ) -> Result<u64> {
        let lsn = self.end_lsn();
        let rec = Record::commit_marker(rtype, lsn, commit_version, term, time);
        self.write_at_end(&rec.encode())?;
        self.note_version_start(commit_version, lsn);
        Ok(lsn)
    }

    /// Append bytes that are **already framed** and already carry their LSNs.
    ///
    /// This is the replica's write path: a leader ships raw on-disk frames, and
    /// they must land where their own headers say they do.
    ///
    /// Not [`WalWriter::append`], which assigns `lsn = end_lsn()` and frames
    /// the body itself. These frames were framed by the leader.
    ///
    /// **The offset check is not a courtesy.** `Record::decode` refuses a
    /// record whose header LSN disagrees with the position it was found at —
    /// that redundancy is how a scan detects lost framing — so writing a shipped
    /// frame anywhere but at `first_lsn - base` makes the entire tail from that
    /// point undecodable. And silently: the scan simply *stops*, recovery
    /// replays a prefix, and the replica comes up missing everything after it
    /// with no error anywhere. Refusing here turns that into a caller's problem
    /// at the moment it is made.
    pub fn append_frames_at(&mut self, first_lsn: u64, frames: &[u8]) -> Result<()> {
        if first_lsn != self.end_lsn() {
            return Err(CodecError::WalCursorNotOnRecordBoundary(first_lsn));
        }
        if frames.is_empty() {
            return Ok(());
        }
        let starts = version_starts(frames, first_lsn)?;
        self.write_at_end(frames)?;
        for (version, lsn) in starts {
            self.note_version_start(version, lsn);
        }
        Ok(())
    }

    /// Make everything appended so far durable.
    ///
    /// Cheap to call redundantly: a sync with nothing new outstanding returns
    /// without touching the device, which is what lets every participant in a
    /// batch call it unconditionally.
    pub fn sync(&mut self) -> Result<()> {
        if self.synced >= self.end_lsn() {
            return Ok(());
        }
        self.file.sync_data().map_err(io_err)?;
        self.syncs += 1;
        self.synced = self.end_lsn();
        Ok(())
    }

    /// fsyncs issued over this writer's life.
    #[inline]
    pub fn syncs(&self) -> u64 {
        self.syncs
    }

    /// A second descriptor for the same file.
    ///
    /// So a group-commit leader can fsync **without** holding the log's mutex.
    /// Holding it across the sync would serialize appends behind the device and
    /// exclude from the batch exactly the writers a batch exists to absorb.
    pub fn dup_for_sync(&self) -> Result<File> {
        self.file.try_clone().map_err(io_err)
    }

    /// Record that everything up to `to` is durable.
    ///
    /// Called by the group-commit leader, which does the fsync itself through a
    /// duplicate descriptor and so has to publish the result back here.
    pub fn note_synced(&mut self, to: u64) {
        if to > self.synced {
            self.synced = to;
            self.syncs += 1;
        }
    }

    /// The whole log, for recovery.
    pub fn read_all(&self) -> Result<Vec<u8>> {
        let mut buf = Vec::with_capacity(self.len() as usize);
        for generation in &self.sealed {
            File::open(&generation.path)
                .map_err(io_err)?
                .read_to_end(&mut buf)
                .map_err(io_err)?;
        }
        let mut active = self.file.try_clone().map_err(io_err)?;
        active.rewind().map_err(io_err)?;
        active.read_to_end(&mut buf).map_err(io_err)?;
        Ok(buf)
    }

    /// Drop everything at or above `lsn` — recovery's cut.
    ///
    /// A **correctness** step: by I5 the discarded records form a clean suffix,
    /// and leaving them would let a follower see versions the leader discarded.
    /// The base does not move, because the records below the cut are still here.
    pub fn truncate_to(&mut self, lsn: u64) -> Result<()> {
        if lsn >= self.end_lsn() {
            return Ok(());
        }
        if lsn < self.base() {
            return Err(CodecError::Invariant(
                "WAL suffix cut precedes retained history",
            ));
        }

        if lsn >= self.active_base {
            let keep = lsn - self.active_base;
            self.file.set_len(keep).map_err(io_err)?;
            self.active_len = keep;
            self.allocated = keep;
        } else {
            self.file.set_len(0).map_err(io_err)?;
            self.active_len = 0;
            self.allocated = 0;
            self.active_base = lsn;

            let crossing = self
                .sealed
                .iter()
                .position(|generation| generation.base < lsn && lsn < generation.end());
            let keep_count = crossing.map_or_else(
                || {
                    self.sealed
                        .iter()
                        .take_while(|generation| generation.end() <= lsn)
                        .count()
                },
                |index| index + 1,
            );
            for generation in self.sealed[keep_count..].iter().rev() {
                std::fs::remove_file(&generation.path).map_err(io_err)?;
            }
            self.sealed.truncate(keep_count);

            if crossing.is_some() {
                let generation = self.sealed.last_mut().unwrap();
                let keep = lsn - generation.base;
                let file = OpenOptions::new()
                    .write(true)
                    .open(&generation.path)
                    .map_err(io_err)?;
                file.set_len(keep).map_err(io_err)?;
                file.sync_all().map_err(io_err)?;
                generation.len = keep;
            }
        }
        self.file.sync_all().map_err(io_err)?;
        let end_lsn = self.end_lsn();
        self.synced = self.synced.min(end_lsn);
        self.version_starts
            .retain(|&(_, record_lsn)| record_lsn < end_lsn);
        self.publish();
        sync_parent(&self.path)?;
        Ok(())
    }

    /// Seal the active file and start an empty generation at its end.
    pub fn rotate(&mut self) -> Result<()> {
        if self.active_len == 0 {
            return Ok(());
        }
        // A sealed generation is exactly its log: its length is what the
        // contiguity check and every reader take as its end.
        if self.allocated > self.active_len {
            self.file.set_len(self.active_len).map_err(io_err)?;
            self.allocated = self.active_len;
        }
        self.file.sync_all().map_err(io_err)?;
        let end = self.end_lsn();
        let sealed_path = generation_path(&self.path, self.active_base);
        if sealed_path.exists() {
            return Err(CodecError::Invariant("WAL generation already exists"));
        }
        std::fs::rename(&self.path, &sealed_path).map_err(io_err)?;
        let rename_sync = sync_parent(&self.path);
        let new_file = match OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&self.path)
        {
            Ok(file) => file,
            Err(error) => {
                let _ = std::fs::rename(&sealed_path, &self.path);
                let _ = sync_parent(&self.path);
                return Err(io_err(error));
            }
        };
        let file_sync = new_file.sync_all().map_err(io_err);
        let create_sync = sync_parent(&self.path);

        self.sealed.push(Generation {
            path: sealed_path,
            base: self.active_base,
            len: self.active_len,
        });
        self.file = new_file;
        self.active_base = end;
        self.active_len = 0;
        self.allocated = 0;
        self.synced = end;
        self.publish();
        rename_sync?;
        file_sync?;
        create_sync?;
        Ok(())
    }

    /// Reclaim sealed generations ending at or below `lsn`.
    pub fn reclaim_through(&mut self, lsn: u64) -> Result<u64> {
        let first_kept = self
            .sealed
            .iter()
            .position(|generation| generation.end() > lsn)
            .unwrap_or(self.sealed.len());
        let mut reclaimed = 0u64;
        for generation in &self.sealed[..first_kept] {
            std::fs::remove_file(&generation.path).map_err(io_err)?;
            reclaimed += generation.len;
        }
        self.sealed.drain(..first_kept);
        let base = self.base();
        self.version_starts
            .retain(|&(_, record_lsn)| record_lsn >= base);
        if reclaimed != 0 {
            sync_parent(&self.path)?;
        }
        Ok(reclaimed)
    }

    fn note_version_start(&mut self, version: Version, lsn: u64) {
        if self
            .version_starts
            .last()
            .is_none_or(|&(last, _)| last != version)
        {
            self.version_starts.push((version, lsn));
        }
    }

    fn rebuild_version_starts(&mut self) -> Result<()> {
        self.version_starts = version_starts(&self.read_all()?, self.base())?;
        Ok(())
    }
}

impl Drop for WalWriter {
    fn drop(&mut self) {
        let Some(key) = &self.live_key else { return };
        let mut map = live_ends().lock().unwrap_or_else(|e| e.into_inner());
        if map
            .get(key)
            .is_some_and(|entry| Arc::ptr_eq(entry, &self.live))
        {
            map.remove(key);
        }
    }
}

/// The length of the active file's log: the offset just past its last valid
/// record, read frame by frame so that a long log is never held in memory.
///
/// Stops where recovery's scan stops: a zero header (the zeros written ahead),
/// a torn or short frame, a CRC mismatch, or a frame whose LSN disagrees with
/// its position. A frame of an unknown type is an error, as it is in recovery.
fn scan_active_end(file: &mut File, len: u64, base: u64) -> Result<u64> {
    file.rewind().map_err(io_err)?;
    let mut reader = std::io::BufReader::with_capacity(1 << 20, &*file);
    let mut at = 0u64;
    let mut frame = Vec::new();
    while at + crate::wal::record::HEADER as u64 <= len {
        frame.resize(crate::wal::record::HEADER, 0);
        reader.read_exact(&mut frame).map_err(io_err)?;
        let Some(total) = Record::peek_framed_len(&frame) else {
            break;
        };
        if total < crate::wal::record::HEADER || at + total as u64 > len {
            break;
        }
        frame.resize(total, 0);
        reader
            .read_exact(&mut frame[crate::wal::record::HEADER..])
            .map_err(io_err)?;
        match Record::decode(&frame, base + at)? {
            Some((_, n)) => at += n as u64,
            None => break,
        }
    }
    Ok(at)
}

fn version_starts(bytes: &[u8], base: u64) -> Result<Vec<(Version, u64)>> {
    let mut starts = Vec::new();
    for record in crate::wal::Scanner::new(bytes, base) {
        let record = record?;
        if starts
            .last()
            .is_none_or(|&(version, _)| version != record.commit_version)
        {
            starts.push((record.commit_version, record.lsn));
        }
    }
    Ok(starts)
}

fn generation_path(path: &Path, base: u64) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{base:020}"));
    path.with_file_name(name)
}

fn generation_base(path: &Path, candidate: &Path) -> Option<u64> {
    let active = path.file_name()?.to_str()?;
    let name = candidate.file_name()?.to_str()?;
    let suffix = name.strip_prefix(active)?.strip_prefix('.')?;
    if suffix.len() != 20 || !suffix.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    suffix.parse().ok()
}

/// The sealed generations beside `path`, or `None` if the directory changed
/// while being listed.
///
/// # Why a vanished entry is not an error
///
/// Listing a directory and then stat-ing each entry is two steps, and a
/// generation can be recycled between them -- `read_dir` returns a name that
/// `metadata` then cannot find. That is `ENOENT` on a file the caller never
/// named, and it says nothing except "the directory is being written to", which
/// is the normal condition here: the archiver reads these bounds while the server
/// rotates.
///
/// **It used to be a hard error, and it escaped the very retry that exists for
/// this.** [`catalog`] reads this list on both sides of opening the active file
/// and retries when the two disagree, precisely so that rollover cannot be
/// observed half-done; it even tolerates `NotFound` on the active file. But the
/// `metadata` call here returned `Err` straight through that loop, so a rotation
/// landing in the microsecond between the listing and the stat killed the read
/// instead of being retried. The window is small, which is why it only ever
/// appeared under load: the archive sidecar died with a bare
/// "No such file or directory ( os error 2 )" in `pitr_retention.py`
/// ( 2026-09-28 ) and `archive.py` ( 2026-09-29 ), both times while a whole gate
/// ran beside it.
///
/// Returning `None` rather than skipping the entry is the load-bearing part.
/// Skipping would yield a list with a hole in it, and the contiguity check below
/// would then reject it as `WAL generations are not contiguous` -- turning a
/// transient race into a *different* hard error that reads like corruption. The
/// directory changed, so the answer is to look again.
///
/// Only `NotFound` is tolerated. Every other `io::Error` is still fatal: a
/// permission failure or an I/O error is not a race and retrying it eight times
/// would only delay the report.
/// [`discover_generations`], retried until the directory holds still.
///
/// For callers that are not already inside [`catalog`]'s compare-and-retry loop.
/// A rotation landing between the listing and a stat is transient by
/// construction, so looking again is the whole remedy; the bound stops a
/// pathologically busy directory from spinning, and shares `catalog`'s wording
/// because it is the same condition.
fn discover_generations_stable(path: &Path) -> Result<Vec<Generation>> {
    for _ in 0..8 {
        if let Some(generations) = discover_generations(path)? {
            return Ok(generations);
        }
    }
    Err(CodecError::Invariant(
        "WAL generations changed continuously while inspected",
    ))
}

fn discover_generations(path: &Path) -> Result<Option<Vec<Generation>>> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let mut generations = Vec::new();
    for entry in std::fs::read_dir(parent).map_err(io_err)? {
        let entry = entry.map_err(io_err)?;
        let entry_path = entry.path();
        let Some(base) = generation_base(path, &entry_path) else {
            continue;
        };
        let len = match entry.metadata() {
            Ok(meta) => meta.len(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(io_err(error)),
        };
        generations.push(Generation {
            len,
            path: entry_path,
            base,
        });
    }
    generations.sort_by_key(|generation| generation.base);
    if generations
        .windows(2)
        .any(|pair| pair[0].end() != pair[1].base)
    {
        return Err(CodecError::Invariant("WAL generations are not contiguous"));
    }
    Ok(Some(generations))
}

#[cfg(unix)]
fn sync_parent(path: &Path) -> Result<()> {
    File::open(path.parent().unwrap_or_else(|| Path::new(".")))
        .and_then(|dir| dir.sync_all())
        .map_err(io_err)
}

/// The directory entry made by a rename, made durable.
///
/// Windows refuses `File::open` on a directory, and refuses `FlushFileBuffers`
/// on a directory handle opened for reading only: both answer access denied.
/// Opened with `FILE_FLAG_BACKUP_SEMANTICS` **and** write access, the flush
/// succeeds. Measured on Windows 11 NTFS on 2026-12-03.
#[cfg(windows)]
fn sync_parent(path: &Path) -> Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(parent)
        .and_then(|dir| dir.sync_all())
        .map_err(io_err)
}

fn catalog(path: &Path, base_if_empty: u64) -> Result<(Vec<Generation>, u64, u64)> {
    // Rollover is a durable rename followed by active-file creation, not one
    // atomic directory snapshot. Read the sealed list on both sides of opening
    // the active file; if it changed, the descriptor and list describe
    // different instants and must not be combined into bogus bounds.
    for _ in 0..8 {
        let Some(sealed) = discover_generations(path)? else {
            continue;
        };
        let mut active = match File::open(path) {
            Ok(file) => Some(file),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(io_err(error)),
        };
        let physical = match active.as_ref() {
            Some(file) => file.metadata().map_err(io_err)?.len(),
            None => 0,
        };
        // The logical extent, never the file's length: the file runs on in
        // zeros past the log. From the live writer when there is one in this
        // process, which is the replication leader's poll. But only when it
        // agrees with the listing: between a rotation's rename and the writer
        // publishing its new base it still names the old generation, and the
        // file itself (absent or empty, so length 0 at the sealed end) is the
        // right answer for that window, as it was before preallocation.
        let sealed_end = sealed.last().map(Generation::end);
        let (active_base, active_len) = match live_end(path) {
            Some((base, len)) if sealed_end.is_none_or(|end| end == base) => {
                (base, len.min(physical))
            }
            _ if physical == 0 => (sealed_end.unwrap_or(base_if_empty), 0),
            _ => {
                let file = active.as_mut().unwrap();
                let base = read_first_frame(file, physical)?
                    .as_deref()
                    .and_then(Record::peek_lsn)
                    .unwrap_or(base_if_empty);
                (base, scan_active_end(file, physical, base)?)
            }
        };
        if discover_generations(path)?.as_ref() != Some(&sealed) {
            continue;
        }
        if sealed
            .last()
            .is_some_and(|generation| generation.end() != active_base)
        {
            return Err(CodecError::Invariant("WAL generations are not contiguous"));
        }
        return Ok((sealed, active_base, active_len));
    }
    Err(CodecError::Invariant(
        "WAL generations changed continuously while inspected",
    ))
}

/// Retained LSN bounds across every generation of `path`.
pub fn log_bounds(path: impl AsRef<Path>, base_if_empty: u64) -> Result<(u64, u64)> {
    let (sealed, active_base, active_len) = catalog(path.as_ref(), base_if_empty)?;
    Ok((
        sealed
            .first()
            .map_or(active_base, |generation| generation.base),
        active_base + active_len,
    ))
}

/// Read up to `want` bytes beginning at global `lsn`, crossing generations.
pub fn read_log_range(
    path: impl AsRef<Path>,
    base_if_empty: u64,
    lsn: u64,
    want: usize,
) -> Result<Vec<u8>> {
    let path = path.as_ref();
    let (sealed, active_base, active_len) = catalog(path, base_if_empty)?;
    let base = sealed
        .first()
        .map_or(active_base, |generation| generation.base);
    let end = active_base + active_len;
    if lsn < base || lsn > end {
        return Err(CodecError::WalCursorNotOnRecordBoundary(lsn));
    }

    let mut out = Vec::with_capacity(want.min((end - lsn) as usize));
    let mut at = lsn;
    for generation in sealed {
        if at >= generation.end() || out.len() == want {
            continue;
        }
        if at < generation.base {
            return Err(CodecError::Invariant("WAL generations are not contiguous"));
        }
        let wanted = (want - out.len()).min((generation.end() - at) as usize);
        let got = read_file_range(&generation.path, at - generation.base, wanted, &mut out)?;
        at += got as u64;
        if got < wanted {
            return Ok(out);
        }
    }
    if out.len() < want && at < end {
        let wanted = (want - out.len()).min((end - at) as usize);
        read_file_range(path, at - active_base, wanted, &mut out)?;
    }
    Ok(out)
}

/// Remove every sealed generation belonging to `path`.
pub fn remove_log_generations(path: impl AsRef<Path>) -> Result<()> {
    let path = path.as_ref();
    let generations = discover_generations_stable(path)?;
    for generation in generations {
        std::fs::remove_file(generation.path).map_err(io_err)?;
    }
    sync_parent(path)
}

fn read_file_range(path: &Path, off: u64, want: usize, out: &mut Vec<u8>) -> Result<usize> {
    let mut file = File::open(path).map_err(io_err)?;
    file.seek(std::io::SeekFrom::Start(off)).map_err(io_err)?;
    let old_len = out.len();
    out.resize(old_len + want, 0);
    let mut got = 0usize;
    while got < want {
        let read = file.read(&mut out[old_len + got..]).map_err(io_err)?;
        if read == 0 {
            break;
        }
        got += read;
    }
    out.truncate(old_len + got);
    Ok(got)
}

/// The bytes of a log's first frame, or `None` if it does not have one.
///
/// Two reads: four bytes for the length the frame claims, then the frame. The
/// claim is bounded by the file's own length before anything is allocated,
/// because the field is a `u32` and a torn or zero-filled head is a valid one.
///
/// Shared by `WalWriter::open` and — through the same rule, not a second copy of
/// it — by the replication client, so a follower and the `Db` that replays its
/// bytes cannot disagree about where a log starts.
pub fn read_first_frame(file: &mut File, len: u64) -> Result<Option<Vec<u8>>> {
    use std::io::{Read, Seek};
    if len < 4 {
        return Ok(None);
    }
    file.rewind().map_err(io_err)?;
    let mut head = [0u8; 4];
    file.read_exact(&mut head).map_err(io_err)?;
    let Some(total) = Record::peek_framed_len(&head) else {
        return Ok(None);
    };
    if total as u64 > len {
        return Ok(None);
    }
    let mut frame = vec![0u8; total];
    frame[..4].copy_from_slice(&head);
    file.read_exact(&mut frame[4..]).map_err(io_err)?;
    Ok(Some(frame))
}

#[cfg(unix)]
fn write_all_at(file: &File, off: u64, data: &[u8]) -> Result<()> {
    use std::os::unix::fs::FileExt;
    file.write_all_at(data, off).map_err(io_err)
}

#[cfg(windows)]
fn write_all_at(file: &File, off: u64, data: &[u8]) -> Result<()> {
    // `seek_write` moves the handle's file pointer as a side effect, which
    // nothing in this module reads: every access is positional.
    use std::os::windows::fs::FileExt;
    let mut done = 0;
    while done < data.len() {
        let n = file
            .seek_write(&data[done..], off + done as u64)
            .map_err(io_err)?;
        if n == 0 {
            return Err(io_err(std::io::ErrorKind::WriteZero.into()));
        }
        done += n;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wal::record::Scanner;

    fn tmp(tag: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("yesno-wal-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_file(&p);
        p
    }

    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = remove_log_generations(&self.0);
            let _ = std::fs::remove_file(&self.0);
        }
    }

    /// The file is zero-filled ahead of the log, and nothing that reads the log
    /// may see the zeros. `log_bounds` and `read_log_range` must give the
    /// logical end both while the writer is live in this process and after it
    /// is gone, when they have to scan for it.
    #[test]
    fn the_log_ends_at_its_last_record_although_the_file_runs_on() {
        let p = tmp("prealloc-bounds");
        let _c = Cleanup(p.clone());
        let mut w = WalWriter::open(&p, 0).unwrap();
        for v in 1..=3 {
            w.append(RecType::ChunkDelta, v, 0, vec![v as u8; 24])
                .unwrap();
        }
        w.sync().unwrap();
        let end = w.end_lsn();
        let physical = std::fs::metadata(&p).unwrap().len();
        assert_eq!(
            physical, PREALLOC_CHUNK,
            "the file is zero-filled a chunk ahead"
        );
        assert!(end < physical);

        assert_eq!(log_bounds(&p, 0).unwrap(), (0, end), "from the live writer");
        let bytes = read_log_range(&p, 0, 0, physical as usize).unwrap();
        assert_eq!(bytes.len() as u64, end, "no zeros past the log are read");
        drop(w);
        assert_eq!(log_bounds(&p, 0).unwrap(), (0, end), "from a scan");
        let bytes = read_log_range(&p, 0, 0, physical as usize).unwrap();
        assert_eq!(bytes.len() as u64, end);
        assert_eq!(Scanner::new(&bytes, 0).count(), 3);
    }

    /// A reopen cuts the active file at its last valid record, and that cut is
    /// what keeps a crash's leftovers from coming back. Writeback can persist a
    /// later record while an earlier one is torn. Without the cut, a new
    /// record the size of the torn one ends exactly where the intact later one
    /// begins, at the offset its own header names, and a scan reads it as live.
    #[test]
    fn a_reopen_cuts_a_torn_tail_so_a_later_record_cannot_return() {
        let p = tmp("prealloc-torn");
        let _c = Cleanup(p.clone());
        let (first, torn, later) = {
            let mut w = WalWriter::open(&p, 0).unwrap();
            let first = w.append(RecType::ChunkDelta, 1, 0, vec![1; 24]).unwrap();
            let torn = w.append(RecType::ChunkDelta, 2, 0, vec![2; 24]).unwrap();
            let later = w.append(RecType::ChunkDelta, 3, 0, vec![3; 24]).unwrap();
            w.sync().unwrap();
            (first, torn, later)
        };
        // Tear the middle record's body, leaving the one after it intact.
        let f = OpenOptions::new().write(true).open(&p).unwrap();
        write_all_at(&f, torn + 48, &[0xff; 8]).unwrap();
        drop(f);

        let mut w = WalWriter::open(&p, 0).unwrap();
        assert_eq!(w.end_lsn(), torn, "the log ends before the torn record");
        let again = w.append(RecType::ChunkDelta, 4, 0, vec![4; 24]).unwrap();
        assert_eq!(again, torn);
        assert_eq!(
            w.end_lsn(),
            later,
            "the new record ends where the intact one began"
        );
        w.sync().unwrap();
        let bytes = w.read_all().unwrap();
        let versions: Vec<u64> = Scanner::new(&bytes, 0)
            .map(|r| r.unwrap().commit_version)
            .collect();
        assert_eq!(
            versions,
            vec![1, 4],
            "version 3 came back from behind the cut"
        );
        let _ = first;
    }

    /// A sealed generation's length is its log, with no zeros, because the
    /// contiguity check and every reader take a sealed file's length as its end.
    #[test]
    fn rotation_trims_the_zeros_before_sealing() {
        let p = tmp("prealloc-rotate");
        let _c = Cleanup(p.clone());
        let mut w = WalWriter::open(&p, 0).unwrap();
        w.append(RecType::ChunkDelta, 1, 0, vec![1; 24]).unwrap();
        let end = w.end_lsn();
        w.rotate().unwrap();
        let sealed = generation_path(&p, 0);
        assert_eq!(std::fs::metadata(&sealed).unwrap().len(), end);
        w.append(RecType::ChunkDelta, 2, 0, vec![2; 24]).unwrap();
        let after = w.end_lsn();
        assert_eq!(log_bounds(&p, 0).unwrap(), (0, after));
        drop(w);
        assert_eq!(log_bounds(&p, 0).unwrap(), (0, after));
        assert_eq!(WalWriter::open(&p, 0).unwrap().end_lsn(), after);
    }

    #[test]
    fn an_appended_record_scans_back_at_the_lsn_it_reported() {
        let p = tmp("roundtrip");
        let _c = Cleanup(p.clone());
        let mut w = WalWriter::open(&p, 0).unwrap();

        let a = w
            .append(RecType::ChunkDelta, 1, 0, vec![1, 2, 3, 4])
            .unwrap();
        let b = w.append(RecType::ShardCommit, 1, 0, Vec::new()).unwrap();
        assert_eq!(a, 0, "the first record starts at zero");
        assert!(b > a, "the second starts past the first");
        w.sync().unwrap();

        let bytes = w.read_all().unwrap();
        let got: Vec<Record> = Scanner::new(&bytes, 0).map(|r| r.unwrap()).collect();
        assert_eq!(got.len(), 2);
        // The lsn in the header must equal the offset the record occupies —
        // that redundancy is how a scan detects lost framing.
        assert_eq!(got[0].lsn, a);
        assert_eq!(got[1].lsn, b);
    }

    #[test]
    fn reopening_continues_from_the_existing_length() {
        let p = tmp("reopen");
        let _c = Cleanup(p.clone());
        let first_end = {
            let mut w = WalWriter::open(&p, 0).unwrap();
            w.append(RecType::ChunkDelta, 1, 0, vec![9; 16]).unwrap();
            w.sync().unwrap();
            w.len()
        };

        let mut w = WalWriter::open(&p, 0).unwrap();
        assert_eq!(w.len(), first_end, "reopen must not restart at zero");
        let lsn = w.append(RecType::ChunkDelta, 2, 0, vec![7; 8]).unwrap();
        assert_eq!(
            lsn, first_end,
            "the next record appends, it does not overwrite"
        );
        w.sync().unwrap();

        let bytes = w.read_all().unwrap();
        assert_eq!(Scanner::new(&bytes, 0).count(), 2);
    }

    #[test]
    fn truncation_drops_the_suffix_and_keeps_the_prefix() {
        let p = tmp("truncate");
        let _c = Cleanup(p.clone());
        let mut w = WalWriter::open(&p, 0).unwrap();
        w.append(RecType::ChunkDelta, 1, 0, vec![1; 8]).unwrap();
        let second = w.append(RecType::ChunkDelta, 2, 0, vec![2; 8]).unwrap();
        w.sync().unwrap();

        // Recovery truncates at the first record above `global_cv`.
        w.truncate_to(second).unwrap();
        assert_eq!(w.len(), second);

        let bytes = w.read_all().unwrap();
        let got: Vec<Record> = Scanner::new(&bytes, 0).map(|r| r.unwrap()).collect();
        assert_eq!(got.len(), 1, "only the record below the cut survives");
        assert_eq!(got[0].commit_version, 1);

        // And the next append lands at the cut, not past the old end.
        assert_eq!(
            w.append(RecType::ChunkDelta, 3, 0, vec![3; 8]).unwrap(),
            second
        );
    }

    /// Generation rollover carries the shard's LSN sequence across files.
    ///
    /// Both halves matter and only the second is obvious. If the base lived
    /// solely in memory, every reopen would restart LSNs at zero and the cut
    /// would be undone by the next `open` — so the first record of the next
    /// generation is what a reopen reads, and this asserts a reopen with a
    /// **wrong** fallback still gets the right answer from the file.
    #[test]
    fn generation_rollover_carries_the_base_and_the_log_remembers_it() {
        let p = tmp("prefix-cut");
        let _c = Cleanup(p.clone());

        let (cut_at, second) = {
            let mut w = WalWriter::open(&p, 0).unwrap();
            w.append(RecType::ChunkDelta, 1, 0, vec![1; 64]).unwrap();
            w.append(RecType::ChunkDelta, 2, 0, vec![2; 64]).unwrap();
            w.sync().unwrap();
            let end = w.end_lsn();
            assert_eq!(w.base(), 0, "a fresh log starts at the origin");

            w.rotate().unwrap();
            w.reclaim_through(end).unwrap();
            assert_eq!(w.base(), end, "the cut must advance the base");
            assert_eq!(w.len(), 0, "and leave no bytes");
            assert_eq!(w.end_lsn(), end, "so the next lsn is unchanged by it");

            // Not zero: the sequence continues.
            let second = w.append(RecType::ChunkDelta, 3, 0, vec![3; 32]).unwrap();
            assert_eq!(second, end);
            w.sync().unwrap();
            (end, second)
        };

        // Reopened with a deliberately wrong fallback. The file outranks it.
        let w = WalWriter::open(&p, 999_999).unwrap();
        assert_eq!(
            w.base(),
            cut_at,
            "a reopen must take the base from the log's own first record"
        );
        assert_eq!(w.end_lsn(), second + Record::framed_len(32) as u64);

        let bytes = w.read_all().unwrap();
        let got: Vec<Record> = Scanner::new(&bytes, w.base()).map(|r| r.unwrap()).collect();
        assert_eq!(got.len(), 1, "only the post-cut record is still here");
        assert_eq!(
            got[0].lsn, second,
            "and it scans back at the lsn it was written at"
        );
    }

    #[test]
    fn a_logical_read_crosses_from_a_sealed_generation_into_the_active_one() {
        let p = tmp("generation-range");
        let _c = Cleanup(p.clone());
        let mut w = WalWriter::open(&p, 0).unwrap();
        w.append(RecType::ChunkDelta, 1, 0, vec![1; 24]).unwrap();
        let boundary = w.end_lsn();
        w.rotate().unwrap();
        w.append(RecType::ChunkDelta, 2, 0, vec![2; 24]).unwrap();
        w.sync().unwrap();

        assert!(generation_path(&p, 0).exists());
        // The sealed generation is exactly the first record, and the bounds
        // run through the active one. Not the active file's length, which runs
        // on in zeros past the log.
        assert_eq!(
            std::fs::metadata(generation_path(&p, 0)).unwrap().len(),
            boundary
        );
        assert_eq!(log_bounds(&p, 0).unwrap(), (0, w.end_lsn()));
        let bytes = read_log_range(&p, 0, 0, w.end_lsn() as usize).unwrap();
        let got: Vec<Record> = Scanner::new(&bytes, 0).map(|r| r.unwrap()).collect();
        assert_eq!(
            got.iter()
                .map(|record| record.commit_version)
                .collect::<Vec<_>>(),
            vec![1, 2]
        );
    }

    #[test]
    fn open_repairs_the_crash_window_between_sealing_and_creating_active() {
        let p = tmp("generation-crash-window");
        let _c = Cleanup(p.clone());
        let end = {
            let mut w = WalWriter::open(&p, 0).unwrap();
            w.append(RecType::ChunkDelta, 1, 0, vec![1; 24]).unwrap();
            w.sync().unwrap();
            w.end_lsn()
        };
        // `rotate` trims the zeros written ahead and then renames, so a crash
        // after the rename finds a generation that is exactly its log.
        OpenOptions::new()
            .write(true)
            .open(&p)
            .unwrap()
            .set_len(end)
            .unwrap();
        std::fs::rename(&p, generation_path(&p, 0)).unwrap();

        let w = WalWriter::open(&p, 999_999).unwrap();
        assert!(p.exists(), "open did not recreate the active generation");
        assert_eq!(w.base(), 0);
        assert_eq!(w.end_lsn(), end);
        assert_eq!(Scanner::new(&w.read_all().unwrap(), 0).count(), 1);
    }

    #[test]
    fn recovery_can_cut_a_suffix_that_starts_inside_a_sealed_generation() {
        let p = tmp("generation-recovery-cut");
        let _c = Cleanup(p.clone());
        let mut w = WalWriter::open(&p, 0).unwrap();
        w.append(RecType::ChunkDelta, 1, 0, vec![1; 24]).unwrap();
        w.rotate().unwrap();
        w.append(RecType::ChunkDelta, 2, 0, vec![2; 24]).unwrap();
        let cut = w.end_lsn();
        w.append(RecType::ChunkDelta, 3, 0, vec![3; 24]).unwrap();
        w.rotate().unwrap();
        w.append(RecType::ChunkDelta, 4, 0, vec![4; 24]).unwrap();

        w.truncate_to(cut).unwrap();
        let bytes = w.read_all().unwrap();
        let got: Vec<Record> = Scanner::new(&bytes, 0).map(|r| r.unwrap()).collect();
        assert_eq!(
            got.iter()
                .map(|record| record.commit_version)
                .collect::<Vec<_>>(),
            vec![1, 2]
        );
        drop(w);
        assert_eq!(WalWriter::open(&p, cut).unwrap().end_lsn(), cut);
    }

    /// An empty log cannot answer for itself, which is exactly what a cut leaves
    /// behind — so the fallback is what stops a checkpointed shard restarting.
    #[test]
    fn an_emptied_log_takes_its_base_from_the_fallback() {
        let p = tmp("empty-base");
        let _c = Cleanup(p.clone());
        {
            let mut w = WalWriter::open(&p, 0).unwrap();
            w.append(RecType::ChunkDelta, 1, 0, vec![1; 64]).unwrap();
            let end = w.end_lsn();
            w.rotate().unwrap();
            w.reclaim_through(end).unwrap();
        }
        let mut w = WalWriter::open(&p, 4_096).unwrap();
        assert_eq!(w.base(), 4_096);
        assert_eq!(
            w.append(RecType::ChunkDelta, 2, 0, vec![2; 8]).unwrap(),
            4_096,
            "the first record after a cut continues the sequence"
        );
    }

    #[test]
    fn truncating_past_the_end_is_a_no_op() {
        let p = tmp("truncate-noop");
        let _c = Cleanup(p.clone());
        let mut w = WalWriter::open(&p, 0).unwrap();
        w.append(RecType::ChunkDelta, 1, 0, vec![1; 8]).unwrap();
        let len = w.len();
        w.truncate_to(len + 1_000).unwrap();
        assert_eq!(w.len(), len);
    }

    #[test]
    fn a_redundant_sync_costs_nothing() {
        let p = tmp("resync");
        let _c = Cleanup(p.clone());
        let mut w = WalWriter::open(&p, 0).unwrap();
        w.append(RecType::ChunkDelta, 1, 0, vec![1; 8]).unwrap();
        w.sync().unwrap();
        // Every participant in a batch calls this unconditionally, so it has to
        // be free when there is nothing outstanding.
        w.sync().unwrap();
        w.sync().unwrap();
        assert_eq!(w.len(), w.synced);
    }
}
