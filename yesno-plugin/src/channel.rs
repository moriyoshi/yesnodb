//! The server side of the out-of-process plugin channel.
//!
//! yesnod stays the only process that opens the database. A peer connects over a
//! Unix socket, is handed a shared arena as a file descriptor, and asks for data.
//! The protocol is [`crate::ipc`]; the reasoning behind its shape is in
//! that module's header.
//!
//! # Protocol logic is separated from the socket, deliberately
//!
//! [`Session::handle`] takes a frame and answers a frame. It never reads or writes
//! the socket, so every behaviour worth testing -- an unknown handle, a block
//! advanced twice, a snapshot closed while lanes derived from it live -- is a
//! function call in a test rather than a conversation through a file descriptor.
//! [`serve_blocking`] is the thin loop that owns the socket, and there is almost
//! nothing in it to get wrong.
//!
//! # The arena is sparse, which is what makes fixed slots affordable
//!
//! Each handle reserves `max_lanes * LANE_BYTES` regardless of how many lanes it
//! asked for, so its offset is `index * slot` and there is no allocator. That looks
//! wasteful -- a three-lane handle reserving two megabytes -- and is not: the arena
//! is a `memfd`, so a page costs nothing until it is written. The reservation is
//! address space, and the resident cost is the lanes actually used.
//!
//! # Liveness is the connection
//!
//! A `Session` owns the snapshots it opened. Dropping it drops them, and the socket
//! closing is what drops it -- peer exit, crash, container stop, `SIGKILL`. So
//! reclamation needs no cooperation from the peer and no pid, which is the property
//! the in-process ABI cannot have, where only `ReaderSlot::drop` frees a lease.

use std::collections::HashMap;

pub use yesno_channel::read_frame;

use crate::ipc::{
    Block as WireBlock, Frame, Kind, Lane, LaneKind, Role as WireRole, LANE_BYTES,
    MAX_INLINE_PAYLOAD, MAX_LANES, MAX_PAGE,
};
use yesno_core::{Container, KeyLanes, Snapshot};

use crate::abi::{Role, Status};
use crate::Host;

/// How many concurrent lane handles one session may hold, and how wide each may be.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_handles: usize,
    pub max_lanes: usize,
    /// Blocks one response may carry, and therefore sub-slots per handle.
    ///
    /// The whole point of a batch is fewer notifications: measurement put the
    /// per-block cost almost entirely in round trips rather than in the copy, so
    /// this is the factor that moves it. One is the unbatched behaviour.
    pub max_blocks: usize,
    /// Snapshots one session may hold open at once.
    ///
    /// **Unlike the three above, this one does not bound the arena.** Every
    /// snapshot claims a slot in the process-wide reader registry -- 4096 for the
    /// whole database -- and pins the reclamation floor, so an unbounded session
    /// does not merely cost itself: it exhausts a table the server's own queries
    /// draw from and stops space being reclaimed while it holds on. A peer needs
    /// one per query in flight.
    pub max_snapshots: usize,
    /// Entries one `Apply` frame may carry.
    ///
    /// **Clamped to what the frame can hold, not merely to configuration.** This is the
    /// field whose advertised value was unreachable: `MAX_WRITES` was published while
    /// `Apply` was capped like a descriptor frame, so a peer trusting the constant got
    /// `TooLarge` from its own encoder. `Session::with_arena` clamps this the way it already
    /// clamps lanes, and for the reason recorded there -- an advertised limit the transport
    /// cannot honour is worse than a low one, because the peer cannot negotiate past it.
    pub max_writes: usize,
    /// Bytes one pushed-down set expression may carry, or **0 to evaluate none**.
    ///
    /// Zero is a real configuration and not merely a disabled default: a
    /// deployment that does not want peers buying server-side evaluation sets it
    /// and the greeting says so, which is what lets a peer decline to push a
    /// filter down rather than discover the refusal at execution.
    ///
    /// Clamped to `ipc::MAX_EXPR_BYTES` by `Session`, for the reason
    /// `max_writes` records: an advertised limit the frame cannot carry is worse
    /// than a low one, because a peer cannot negotiate past it.
    pub max_expr_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_handles: 4,
            max_lanes: MAX_LANES,
            max_blocks: 1,
            max_snapshots: 64,
            max_writes: crate::ipc::MAX_WRITES,
            max_expr_bytes: crate::ipc::MAX_EXPR_BYTES,
        }
    }
}

impl Limits {
    /// Bytes one block of one handle reserves.
    fn block_bytes(&self) -> usize {
        self.max_lanes * LANE_BYTES
    }

    /// Bytes one handle reserves, across its whole batch.
    fn slot_bytes(&self) -> usize {
        self.max_blocks.max(1) * self.block_bytes()
    }

    /// Bytes the whole arena spans.
    pub fn arena_bytes(&self) -> usize {
        self.max_handles * self.slot_bytes()
    }
}

/// The shared region, and the descriptor a peer maps.
pub struct Arena {
    map: memmap2::MmapMut,
    /// Kept so it can be sent over the socket. Closed with the arena.
    fd: std::os::fd::OwnedFd,
}

impl Arena {
    /// Create an anonymous shared region of `bytes`, sized once and sealed.
    ///
    /// # Why a `memfd` and not POSIX or System V shared memory
    ///
    /// All three would work on one host. The differences decide it:
    ///
    /// - **It crosses a container boundary.** A `memfd` travels as a descriptor over
    ///   the control socket, so it needs no shared filesystem and no shared
    ///   namespace. POSIX `shm_open` lives in `/dev/shm`, which Docker gives each
    ///   container privately ( and caps at 64 MiB by default ); System V segments
    ///   live in the IPC namespace, which containers also get separately. Either
    ///   would need a deployment to share something extra, and a deployment that
    ///   forgot would fail at connect time rather than at review time.
    /// - **It cannot leak.** The region is freed when the last descriptor closes and
    ///   the last mapping goes. A POSIX segment outlives a crashed creator until
    ///   `shm_unlink` or reboot, and a System V segment outlives it until `ipcrm` --
    ///   both survivable with discipline ( unlink or `IPC_RMID` immediately after
    ///   creation ), and both a discipline that a crash between two lines defeats.
    /// - **It has no name to guess.** Only the peer we handed the descriptor to can
    ///   reach it. A POSIX path exists in the filesystem for at least a moment, and
    ///   a System V key is reachable by anything in the namespace.
    ///
    /// The one thing they have and this does not is portability: `memfd_create` is
    /// Linux-only. If a non-Linux host is ever needed, POSIX `shm_open` with an
    /// immediate `shm_unlink` is the fallback, and it gives up the size and
    /// namespace properties above rather than correctness.
    ///
    /// # Sealing, which neither alternative offers
    ///
    /// `F_SEAL_SHRINK` is the point. A mapping whose file is truncated underneath it
    /// raises `SIGBUS` on the next touch, and that is not catchable as a `Result` --
    /// the same hazard invariant I6 states for the shard files, arriving here by a
    /// different route. Sealing makes the size immutable for **both** sides, so a
    /// bug on either end cannot produce it. `F_SEAL_GROW` pairs with it so the peer's
    /// mapping length stays the whole region, and `F_SEAL_SEAL` stops anything
    /// adding further seals later -- notably `F_SEAL_WRITE`, which would break the
    /// host's own writes.
    #[cfg(target_os = "linux")]
    pub fn new(bytes: usize) -> std::io::Result<Arena> {
        use std::os::fd::FromRawFd;
        let name = c"yesno-plugin-arena";
        // SAFETY: `name` is a valid NUL-terminated C string that outlives the call,
        // and the flags are documented ones. ALLOW_SEALING is required at creation;
        // a memfd made without it can never be sealed.
        let raw = unsafe {
            libc::memfd_create(name.as_ptr(), libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING)
        };
        if raw < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: `raw` is a fresh descriptor this call owns.
        let fd = unsafe { std::os::fd::OwnedFd::from_raw_fd(raw) };
        let file = std::fs::File::from(fd.try_clone()?);
        file.set_len(bytes as u64)?;
        // Sealed after sizing and before anyone else can hold it, which is the only
        // moment both halves of that are true.
        let seals = libc::F_SEAL_SHRINK | libc::F_SEAL_GROW | libc::F_SEAL_SEAL;
        // SAFETY: `fd` is a live memfd created with MFD_ALLOW_SEALING.
        let rc = unsafe {
            libc::fcntl(
                std::os::fd::AsRawFd::as_raw_fd(&fd),
                libc::F_ADD_SEALS,
                seals,
            )
        };
        if rc != 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: the descriptor is a memfd sized to `bytes` above, and nothing
        // else has it yet.
        let map = unsafe { memmap2::MmapOptions::new().len(bytes).map_mut(&file)? };
        Ok(Arena { map, fd })
    }

    #[cfg(not(target_os = "linux"))]
    pub fn new(_bytes: usize) -> std::io::Result<Arena> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "the plugin channel's shared arena needs memfd_create, which is Linux-only",
        ))
    }

    /// The descriptor to send to a peer.
    pub fn as_fd(&self) -> std::os::fd::BorrowedFd<'_> {
        std::os::fd::AsFd::as_fd(&self.fd)
    }

    /// Write into the arena. Exposed for tests that assert the region a peer
    /// receives is the same memory rather than a copy of it.
    #[doc(hidden)]
    pub fn write_at_for_test(&mut self, off: usize, bytes: &[u8]) {
        self.write_at(off, bytes)
    }

    /// Encode a container **directly into** the lane slot at `off`.
    ///
    /// Bounds are the session's arithmetic, checked here rather than trusted for the
    /// same reason [`Arena::write_at`] checks them: a slot offset is derived from a
    /// handle index this crate assigned, so a failure means this file is wrong and
    /// not that a peer sent something. An out-of-range slot yields an `Absent` lane
    /// rather than panicking or -- as the `write_at` path did -- describing a lane
    /// whose bytes were silently never written, which would have the peer read
    /// whatever the slot held before.
    fn encode_at(&mut self, off: usize, c: &Container) -> Lane {
        let end = off + LANE_BYTES;
        debug_assert!(end <= self.map.len(), "a lane wrote past the arena");
        if end > self.map.len() {
            return Lane {
                kind: LaneKind::Absent,
                count: 0,
            };
        }
        encode_into(&mut self.map[off..end], c)
    }

    fn write_at(&mut self, off: usize, bytes: &[u8]) {
        let end = off + bytes.len();
        // Bounds are the session's arithmetic, checked here rather than trusted: a
        // slot offset is derived from a handle index the session assigned, so a
        // failure means this file is wrong, not that a peer sent something.
        debug_assert!(end <= self.map.len(), "a lane wrote past the arena");
        if end <= self.map.len() {
            self.map[off..end].copy_from_slice(bytes);
        }
    }
}

/// One acquired lanes handle.
struct Handle {
    lanes: KeyLanes,
    /// Which fixed slot of the arena this handle owns.
    index: usize,
    arity: usize,
    block_open: bool,
    /// The snapshot id this came from, so closing that snapshot can refuse while
    /// handles derived from it are live.
    snapshot: u64,
}

/// One peer's conversation.
pub struct Session {
    host: Host,
    /// `None` on a transport with no shared region, where payloads travel in the
    /// frames instead. See [`Session::new_inline`].
    arena: Option<Arena>,
    limits: Limits,
    snapshots: HashMap<u64, Snapshot>,
    handles: HashMap<u64, Handle>,
    /// Which arena slots are in use, by index.
    slots: Vec<bool>,
    next_id: u64,
    greeted: bool,
}

impl Session {
    pub fn new(host: Host, arena: Arena, limits: Limits) -> Session {
        Session::with_arena(host, Some(arena), limits)
    }

    /// A session for a transport that cannot share memory.
    ///
    /// Payloads then travel inside the response frames. This is what makes the
    /// channel portable: the protocol is bytes and makes no system calls, the
    /// stream is whatever the platform offers, and **only the shared region is
    /// platform-specific**. Where one cannot be had, this path still works and
    /// costs a second copy and a smaller batch.
    pub fn new_inline(host: Host, limits: Limits) -> Session {
        Session::with_arena(host, None, limits)
    }

    /// Most lanes one inline block can carry.
    ///
    /// An inline block puts every present lane's payload in the frame, so the worst
    /// case is `lanes * LANE_BYTES` and it must fit [`MAX_INLINE_PAYLOAD`]. With the
    /// arena this does not arise: a `Block` frame carries only descriptors, five
    /// bytes each, so a thousand lanes is five kilobytes.
    pub const INLINE_MAX_LANES: usize = MAX_INLINE_PAYLOAD / LANE_BYTES;

    fn with_arena(host: Host, arena: Option<Arena>, mut limits: Limits) -> Session {
        // **Inline capacity is a property of the transport, so the advertised limits
        // have to come from it.** Configuration alone produced a greeting that
        // promised more than the frame could hold: at the default 1024 lanes, one
        // block of bitmap lanes is 8 MiB against a 1 MiB cap, so `Frame::encode`
        // refused and the connection died -- for a configuration the server itself
        // advertised as legal.
        //
        // Clamped here rather than only in the greeting, so that what is advertised,
        // what `lanes_acquire` enforces, and what can actually be encoded are one
        // number and cannot drift apart.
        if arena.is_none() {
            limits.max_lanes = limits.max_lanes.clamp(1, Self::INLINE_MAX_LANES);
            // Whatever is left of the budget after the lanes, at least one block.
            let per_batch = Self::INLINE_MAX_LANES / limits.max_lanes.max(1);
            limits.max_blocks = limits.max_blocks.clamp(1, per_batch.max(1));
        }
        // **The same clamp, for writes, and the paragraph above is why it is here.** An
        // `Apply` payload is in the frame in both transports -- the arena carries lane
        // payloads, never writes -- so unlike lanes this bound does not depend on which
        // transport is in use. It is clamped regardless, because the failure it prevents is
        // not about the arena: it is advertising an entry limit the frame cannot carry,
        // which is what shipped on 2026-10-03 and what a consumer found by exceeding it.
        limits.max_writes = limits.max_writes.clamp(1, crate::ipc::MAX_WRITES);
        // **`min`, not `clamp`**, and that is the whole difference between this
        // and the line above: zero is a legal configuration here -- it is how a
        // deployment says "evaluate no expressions" -- so a lower bound of one
        // would turn that off into a one-byte allowance, which encodes no
        // expression and which the greeting would advertise as a capability.
        limits.max_expr_bytes = limits.max_expr_bytes.min(crate::ipc::MAX_EXPR_BYTES);
        Session {
            host,
            arena,
            limits,
            snapshots: HashMap::new(),
            handles: HashMap::new(),
            slots: vec![false; limits.max_handles],
            // Ids start at 1 so zero is never a valid handle, which makes an
            // uninitialised field in a peer fail immediately rather than address
            // something.
            next_id: 1,
            greeted: false,
        }
    }

    /// The greeting to send before any request is answered.
    pub fn hello(&self) -> Frame {
        Frame::ServerHello {
            protocol: crate::ipc::VERSION as u32,
            generation: self.host.generation(),
            role: match self.host.role() {
                Role::Leader => WireRole::Leader,
                Role::Follower => WireRole::Follower,
            },
            shards: self.host.db().map(|d| d.shard_count() as u32).unwrap_or(0),
            // Zero is the advertisement that there is no shared region, so a peer
            // knows to expect inline payloads without a second negotiation field.
            arena_bytes: match self.arena {
                Some(_) => self.limits.arena_bytes() as u64,
                None => 0,
            },
            max_lanes: self.limits.max_lanes as u32,
            max_handles: self.limits.max_handles as u32,
            max_blocks: self.limits.max_blocks.max(1) as u32,
            max_writes: self.limits.max_writes as u32,
            max_expr_bytes: self.limits.max_expr_bytes as u32,
        }
    }

    /// Whether this session has a shared region at all.
    pub fn has_arena(&self) -> bool {
        self.arena.is_some()
    }

    /// The arena descriptor to send the peer, when there is one.
    ///
    /// The socket loop passes this with `SCM_RIGHTS` once, right after the greeting.
    /// A peer maps it read-only and never writes: every byte in it is produced by
    /// this side, so a writable mapping on the peer would let a bug there corrupt
    /// what the next block reports.
    pub fn arena_fd(&self) -> Option<std::os::fd::BorrowedFd<'_>> {
        self.arena.as_ref().map(|a| a.as_fd())
    }

    /// Snapshots and handles this session is holding.
    pub fn outstanding(&self) -> (usize, usize) {
        (self.snapshots.len(), self.handles.len())
    }

    fn fault(status: Status, message: &str) -> Frame {
        Frame::Fault {
            status: status as u32,
            message: message.to_string(),
        }
    }

    /// Answer one request.
    ///
    /// A frame that is not a request is refused by its kind rather than interpreted:
    /// the protocol puts requests, responses and notifications in separate
    /// discriminant ranges precisely so this check is one comparison.
    pub fn handle(&mut self, frame: Frame) -> Frame {
        if frame.kind().direction() != crate::ipc::Direction::Request {
            return Self::fault(
                Status::InvalidArgument,
                "only request frames are accepted here",
            );
        }
        match frame {
            Frame::ClientHello { protocol, .. } => {
                if protocol != crate::ipc::VERSION as u32 {
                    return Self::fault(Status::AbiMismatch, "unsupported protocol version");
                }
                self.greeted = true;
                Frame::Done
            }
            _ if !self.greeted => Self::fault(
                Status::InvalidArgument,
                "the first frame must be ClientHello",
            ),
            Frame::SnapshotOpen => self.snapshot_open(),
            Frame::Apply { writes } => self.apply(&writes),
            Frame::ChunkPut { writes } => self.chunk_put(&writes),
            Frame::SnapshotClose { snapshot } => self.snapshot_close(snapshot),
            Frame::LanesAcquire { snapshot, keys } => {
                // The unbounded request is the widest window rather than a second
                // path, so the two acquisitions cannot drift apart in anything but
                // their endpoints.
                self.lanes_acquire(snapshot, &keys, 0, yesno_core::PREFIX_EXCLUSIVE_END)
            }
            Frame::LanesAcquireRange {
                snapshot,
                keys,
                lo,
                hi,
            } => self.lanes_acquire(snapshot, &keys, lo, hi),
            Frame::BlockSeekMany { lanes, prefixes } => self.block_seek_many(lanes, &prefixes),
            Frame::LanesRelease { lanes } => self.lanes_release(lanes),
            Frame::BlockAdvance { lanes } => self.block_advance(lanes),
            Frame::BlockRelease { lanes } => self.block_release(lanes),
            Frame::BlockAdvanceMany { lanes, max_blocks } => {
                self.block_advance_many(lanes, max_blocks)
            }
            Frame::SnapshotCardinality { snapshot, key } => self.with_snapshot(snapshot, |s| {
                s.cardinality(key).map(|value| Frame::Count { value })
            }),
            Frame::SnapshotContains {
                snapshot,
                key,
                ordinal,
            } => self.with_snapshot(snapshot, |s| {
                s.contains(key, ordinal).map(|yes| Frame::Bool {
                    value: u8::from(yes),
                })
            }),
            Frame::SnapshotMax { snapshot, key } => self.with_snapshot(snapshot, |s| {
                s.max(key).map(|m| Frame::Ordinal {
                    present: u8::from(m.is_some()),
                    value: m.unwrap_or(0),
                })
            }),
            Frame::SnapshotLoad {
                snapshot,
                key,
                after,
                has_after,
                limit,
            } => {
                let after = (has_after == 1).then_some(after);
                let want = (limit as usize).clamp(1, MAX_PAGE);
                self.with_snapshot(snapshot, |s| load_page(s, key, after, want))
            }
            Frame::SnapshotEvalCardinality { snapshot, expr } => {
                match self.decode_pushed_down(&expr) {
                    Err(fault) => fault,
                    Ok(e) => self.with_snapshot(snapshot, |s| {
                        yesno_eval::cardinality(&e, s).map(|value| Frame::Count { value })
                    }),
                }
            }
            Frame::SnapshotEvalLoad {
                snapshot,
                expr,
                after,
                has_after,
                limit,
            } => {
                let after = (has_after == 1).then_some(after);
                let want = (limit as usize).clamp(1, MAX_PAGE);
                match self.decode_pushed_down(&expr) {
                    Err(fault) => fault,
                    Ok(e) => self.with_snapshot(snapshot, |s| eval_page(s, &e, after, want)),
                }
            }
            Frame::SnapshotKeyRange {
                snapshot,
                lo,
                hi,
                limit,
            } => {
                let want = (limit as usize).clamp(1, MAX_PAGE);
                self.with_snapshot(snapshot, |s| {
                    // One extra, so "is there another page" is answered by what the
                    // engine returned rather than by guessing from a full page.
                    //
                    // **Bounded in the engine, not here.** This used to call
                    // `key_range` and truncate, so a one-key request cost a
                    // whole-range enumeration of every shard -- a peer could buy a
                    // full scan for the price of the smallest possible page, which a
                    // 2026-09-29 security review named as request amplification.
                    let mut keys = s.key_range_limited(lo, hi, want.saturating_add(1))?;
                    let more = keys.len() > want;
                    keys.truncate(want);
                    Ok(Frame::Keys {
                        values: keys,
                        more: u8::from(more),
                    })
                })
            }
            // Every request kind is handled above; the range check made this
            // unreachable, and an unreachable arm is cheaper than a panic.
            other => Self::fault(
                Status::Internal,
                &format!("unhandled request kind {:?}", other.kind()),
            ),
        }
    }

    /// Apply a batch of writes as one commit.
    ///
    /// # The two refusals, and why they are refusals rather than best effort
    ///
    /// **A follower does not accept writes.** A replica that applied a local write would
    /// diverge from its leader with nothing in the system able to detect it: replication
    /// ships the leader's log, so the extra data is neither overwritten nor reported, it
    /// simply exists on one side. `Status::WrongRole` already exists for exactly this and
    /// the peer already learns about changes through the `RoleChanged` notification, so a
    /// peer that was a writer and stops being one finds out.
    ///
    /// **An empty slot is `Unavailable`, not a wait.** The slot is empty while a follower
    /// rebootstraps, and the honest answer is that the write did not happen. Blocking would
    /// hold a serving thread across an operation with no bound.
    ///
    /// # Validated in full, then applied
    ///
    /// Nothing reaches the batch until every entry has passed, which matters more here than
    /// the equivalent on the Flight path: `WriteBatch` has no rollback, so a half-validated
    /// batch would have to be committed or dropped, and dropping it after reporting an error
    /// is the behaviour that let a Flight caller commit work the server had refused. The
    /// bounds `insert`/`remove` themselves reject -- an out-of-range ordinal -- are left to
    /// the engine, which reports them through the batch's own error.
    fn apply(&mut self, writes: &[crate::ipc::Write]) -> Frame {
        use crate::ipc::WriteOp;

        if self.host.role() != crate::abi::Role::Leader {
            return Self::fault(
                Status::WrongRole,
                "a follower does not accept writes; send them to the leader",
            );
        }
        // **Against what the greeting advertised**, which is the server's configured limit
        // after clamping, not the protocol ceiling. Checking the ceiling here would accept
        // a batch a lower-configured server had told the peer not to send, so the advertised
        // number would again be something other than the enforced one.
        if writes.len() > self.limits.max_writes {
            return Self::fault(
                Status::InvalidArgument,
                &format!(
                    "write batch of {} exceeds the advertised maximum of {}",
                    writes.len(),
                    self.limits.max_writes
                ),
            );
        }
        let Some(db) = self.host.db() else {
            return Self::fault(
                Status::Unavailable,
                "no database in the slot; the write did not happen",
            );
        };

        // Validation first, so an invalid entry cannot leave earlier ones staged.
        for (i, w) in writes.iter().enumerate() {
            let bad = |why: &str| -> Option<Frame> {
                Some(Self::fault(
                    Status::InvalidArgument,
                    &format!("write {i}: {why}"),
                ))
            };
            let refusal = match w.op {
                WriteOp::Insert | WriteOp::Remove if w.lo != w.hi => {
                    bad("a point operation must have lo == hi; use a range op for a range")
                }
                WriteOp::InsertRange | WriteOp::RemoveRange if w.lo > w.hi => {
                    // The engine would treat an inverted range as empty and do nothing,
                    // which is a silent no-op for what is almost always a transposed pair.
                    bad("an inverted range; bounds are inclusive and ascending")
                }
                WriteOp::DeleteKey if w.lo != 0 || w.hi != 0 => {
                    bad("a whole-key delete names no range; send lo == hi == 0")
                }
                _ => None,
            };
            if let Some(f) = refusal {
                return f;
            }
        }

        let mut wb = db.batch();
        for w in writes {
            match w.op {
                WriteOp::Insert => wb.insert(w.key, w.lo),
                WriteOp::Remove => wb.remove(w.key, w.lo),
                WriteOp::InsertRange => wb.insert_range(w.key, w.lo, w.hi),
                WriteOp::RemoveRange => wb.remove_range(w.key, w.lo, w.hi),
                WriteOp::DeleteKey => wb.delete_key(w.key),
            };
        }
        match wb.commit() {
            Ok(c) => Frame::Committed {
                version: c.version,
                changed: c.changed,
            },
            Err(e) => Self::fault(status_from_core(&e), "the write failed"),
        }
    }

    /// Write whole chunks as container payloads, in one commit.
    ///
    /// The dense counterpart of [`Self::apply`], and the refusals are deliberately the
    /// same two: a follower accepting a local write would diverge from its leader with
    /// nothing to detect it, and an empty slot has nowhere to put one. Both are
    /// properties of writing at all rather than of the encoding, so they are stated here
    /// in the same order and with the same statuses.
    ///
    /// **Bounded by the protocol constant and by nothing configurable.** `apply` checks
    /// the *advertised* `max_writes` rather than the ceiling, because an `Apply` batch is
    /// unbounded in the ordinals it can carry and a server may want a smaller number than
    /// the protocol allows. A `ChunkPut` is self-bounding: `MAX_CHUNK_WRITES` chunks at
    /// `CHUNK_PAYLOAD_MAX` each is a fixed ~514 KiB, already enforced as the frame's
    /// payload cap before this function sees it. So there is no knob, and adding one
    /// later means a greeting field exactly as `max_writes` has -- not a check here
    /// against a number the peer was never told.
    ///
    /// Every payload goes through `codec::decode`, which is a fuzz target by contract:
    /// for any input it returns an error or a container satisfying its invariants, and
    /// never panics. A hostile peer's payload is therefore an `InvalidArgument` naming
    /// which chunk, inherited rather than re-implemented here.
    fn chunk_put(&mut self, writes: &[crate::ipc::ChunkWrite]) -> Frame {
        use crate::ipc::LaneKind;
        use yesno_core::container::ContainerKind;

        if self.host.role() != crate::abi::Role::Leader {
            return Self::fault(
                Status::WrongRole,
                "a follower does not accept writes; send them to the leader",
            );
        }
        if writes.len() > crate::ipc::MAX_CHUNK_WRITES {
            return Self::fault(
                Status::InvalidArgument,
                &format!(
                    "chunk batch of {} exceeds the maximum of {}",
                    writes.len(),
                    crate::ipc::MAX_CHUNK_WRITES
                ),
            );
        }
        let Some(db) = self.host.db() else {
            return Self::fault(
                Status::Unavailable,
                "no database in the slot; the write did not happen",
            );
        };

        // Decoded in full before anything is staged, exactly as `apply` validates first:
        // a payload that fails to decode halfway through must not leave the earlier
        // chunks of the same frame committed.
        let mut decoded = Vec::with_capacity(writes.len());
        for (i, w) in writes.iter().enumerate() {
            let kind = match w.kind {
                LaneKind::Array => ContainerKind::Array,
                LaneKind::Bitmap => ContainerKind::Bitmap,
                LaneKind::Run => ContainerKind::Run,
                // Unreachable through a decoded frame, which refuses it, but stated
                // rather than unwrapped: this function is also reachable in-process.
                LaneKind::Absent => {
                    return Self::fault(
                        Status::InvalidArgument,
                        &format!("chunk {i}: an absent lane is not a chunk to write"),
                    );
                }
            };
            // Runs arrive in the wire's `[ start, end ]` form and must be converted;
            // arrays and bitmaps are byte-identical on both sides. See
            // `run_codec_bytes`.
            let bytes = match w.kind {
                LaneKind::Run => match run_codec_bytes(&w.payload, w.count) {
                    Some(b) => std::borrow::Cow::Owned(b),
                    None => {
                        return Self::fault(
                            Status::InvalidArgument,
                            &format!("chunk {i}: run intervals are not ascending pairs"),
                        );
                    }
                },
                _ => std::borrow::Cow::Borrowed(w.payload.as_slice()),
            };
            match yesno_core::container::codec::decode(kind, &bytes, w.card) {
                Ok(c) => decoded.push((w.key, w.prefix, c)),
                // `InvalidArgument`, not `status_from_core`. **Every input to this
                // decode is the peer's**: the kind, the cardinality and the bytes. The
                // decoder is a fuzz target by contract, so for any input it returns an
                // error or a valid container, which makes every error it returns here
                // attributable to those three and none of them to the engine --
                // `BadLength`, `BadCardinality`, `BadRunCount` and `OutOfBounds` are all
                // statements about the frame. `status_from_core` called all four
                // internal, so a peer that sent a malformed payload was told its request
                // was fine and the server was broken, while the message beside it said
                // the opposite. The engine's own text is appended because it names which
                // rule failed, and a peer can only fix what it is told.
                Err(e) => {
                    return Self::fault(
                        Status::InvalidArgument,
                        &format!("chunk {i}: the payload is not a {kind:?} container: {e}"),
                    );
                }
            }
        }

        // An empty clear set, so a chunk write **unions** into the key rather than
        // replacing it. That is what `Apply`'s inserts already mean, and it is what makes
        // the two encodings interchangeable: the same final set is reachable either way,
        // which is the property the differential test asserts.
        let empty = yesno_core::Container::new_array();
        let mut wb = db.batch();
        for (key, prefix, set) in &decoded {
            wb.patch_chunk(*key, *prefix, &empty, set);
        }
        match wb.commit() {
            Ok(c) => Frame::Committed {
                version: c.version,
                changed: c.changed,
            },
            Err(e) => Self::fault(status_from_core(&e), "the chunk write failed"),
        }
    }

    /// Run `f` against a named snapshot, turning a core error into a fault.
    ///
    /// Shared by every read below so that "no such snapshot" and
    /// `SNAPSHOT_TOO_OLD` are reported one way rather than five, and so adding a
    /// sixth read cannot get the mapping wrong.
    fn with_snapshot(
        &self,
        id: u64,
        f: impl FnOnce(&Snapshot) -> yesno_core::Result<Frame>,
    ) -> Frame {
        let Some(snap) = self.snapshots.get(&id) else {
            return Self::fault(Status::InvalidArgument, "no such snapshot");
        };
        match f(snap) {
            Ok(frame) => frame,
            Err(e) => Self::fault(status_from_core(&e), "the read failed"),
        }
    }

    /// Decode an expression a peer pushed down, or the fault to answer with.
    ///
    /// # Both refusals are checked here even though the greeting answered them
    ///
    /// A peer learns `max_expr_bytes` before it sends anything, and
    /// `yesno-channel`'s client refuses locally on both counts. This checks
    /// again because **the advertisement must be the authority on what this
    /// server does**, not a hint a peer may decline to read: a server that
    /// advertised zero and then evaluated anyway would make the field describe
    /// nothing, and the operator who set it to zero would have no way to know.
    ///
    /// `InvalidArgument` for a malformed expression rather than `Internal`. It
    /// is the peer's bytes that are wrong, and the distinction is what tells an
    /// operator whether to look at their own client or at the server.
    fn decode_pushed_down(&self, bytes: &[u8]) -> Result<yesno_wire::SetExpr, Frame> {
        if self.limits.max_expr_bytes == 0 {
            return Err(Self::fault(
                Status::InvalidArgument,
                "this server evaluates no set expressions; its greeting advertised \
                 max_expr_bytes 0",
            ));
        }
        if bytes.len() > self.limits.max_expr_bytes {
            return Err(Self::fault(
                Status::InvalidArgument,
                &format!(
                    "this expression is {} bytes and this server accepts {}",
                    bytes.len(),
                    self.limits.max_expr_bytes
                ),
            ));
        }
        yesno_wire::SetExpr::decode(bytes).map_err(|e| {
            Self::fault(
                Status::InvalidArgument,
                &format!("this is not a decodable set expression: {e}"),
            )
        })
    }

    fn snapshot_open(&mut self) -> Frame {
        if self.snapshots.len() >= self.limits.max_snapshots {
            // Refused rather than evicting an older one: the peer holds handles
            // that name these, and silently invalidating one would turn a quota
            // into a wrong answer on a snapshot the peer still believes in.
            return Self::fault(
                Status::InvalidArgument,
                "too many open snapshots on this connection; close one first",
            );
        }
        let Some(db) = self.host.db() else {
            return Self::fault(Status::Unavailable, "no database is open");
        };
        let snap = match db.snapshot() {
            Ok(s) => s,
            Err(e) => return Self::fault(status_from_core(&e), "cannot take a snapshot"),
        };
        let id = self.next_id;
        self.next_id += 1;
        let version = snap.version();
        self.snapshots.insert(id, snap);
        Frame::SnapshotOpened {
            snapshot: id,
            version,
        }
    }

    fn snapshot_close(&mut self, id: u64) -> Frame {
        if self.handles.values().any(|h| h.snapshot == id) {
            // Refused rather than allowed-and-ignored. A peer closing a snapshot
            // whose lanes it still holds has a bug, and the in-process ABI's answer
            // -- derived handles keep the version alive -- is not available here
            // because the session owns the snapshot, not the handle.
            return Self::fault(
                Status::InvalidArgument,
                "lane handles derived from this snapshot are still open",
            );
        }
        if self.snapshots.remove(&id).is_none() {
            return Self::fault(Status::InvalidArgument, "no such snapshot");
        }
        Frame::Done
    }

    /// Open a handle over the half-open prefix window `[lo, hi)`.
    ///
    /// Every quota the unbounded path enforces is enforced here, because this *is*
    /// the unbounded path: `0 .. PREFIX_EXCLUSIVE_END` is the widest window, not a
    /// separate case. A window narrows which chunks the handle will resolve and
    /// changes nothing about what a handle costs the session -- it still claims an
    /// arena slot of the same size, still counts against `max_handles`, and still
    /// keeps its snapshot open -- so a bounded acquisition must not be a way around
    /// any of the three.
    fn lanes_acquire(&mut self, snapshot: u64, keys: &[u64], lo: u64, hi: u64) -> Frame {
        if keys.len() > self.limits.max_lanes {
            return Self::fault(Status::InvalidArgument, "too many lanes for this server");
        }
        // Asked before constructing, so a window the engine would reject is
        // reported as the caller's error rather than as an internal one; see
        // `KeyLanes::check_prefix_range` for why the constructor still checks.
        if let Err(e) = KeyLanes::check_prefix_range(lo, hi) {
            return Self::fault(Status::InvalidArgument, &e.to_string());
        }
        let Some(snap) = self.snapshots.get(&snapshot) else {
            return Self::fault(Status::InvalidArgument, "no such snapshot");
        };
        let Some(index) = self.slots.iter().position(|used| !used) else {
            return Self::fault(Status::InvalidArgument, "no free arena slot");
        };
        let lanes = match KeyLanes::in_prefix_range(snap, keys, lo, hi) {
            Ok(l) => l,
            Err(e) => return Self::fault(status_from_core(&e), "cannot open the lanes"),
        };
        self.slots[index] = true;
        let id = self.next_id;
        self.next_id += 1;
        self.handles.insert(
            id,
            Handle {
                lanes,
                index,
                arity: keys.len(),
                block_open: false,
                snapshot,
            },
        );
        Frame::LanesAcquired {
            lanes: id,
            arena_off: (index * self.limits.slot_bytes()) as u64,
        }
    }

    fn lanes_release(&mut self, id: u64) -> Frame {
        match self.handles.remove(&id) {
            Some(h) => {
                self.slots[h.index] = false;
                Frame::Done
            }
            None => Self::fault(Status::InvalidArgument, "no such lane handle"),
        }
    }

    fn block_advance(&mut self, id: u64) -> Frame {
        let slot_bytes = self.limits.slot_bytes();
        let Some(h) = self.handles.get_mut(&id) else {
            return Self::fault(Status::InvalidArgument, "no such lane handle");
        };
        if h.block_open {
            return Self::fault(
                Status::BlockState,
                "release the open block before advancing; its arena slice is still lent",
            );
        }
        let advanced = match h.lanes.advance() {
            Ok(a) => a,
            Err(e) => return Self::fault(status_from_core(&e), "cannot advance"),
        };
        let Some(prefix) = advanced else {
            return Frame::BlockDone;
        };
        h.block_open = true;
        let base = h.index * slot_bytes;
        let arity = h.arity;
        // Collected before touching the arena, because writing needs `&mut self`
        // while the containers are borrowed from the handle.
        // Encoded straight into the destination. `self.handles` and `self.arena` are
        // different fields of `self`, so the handle's containers stay borrowed across
        // a write through the arena without an intermediate payload vector.
        let absent = Lane {
            kind: LaneKind::Absent,
            count: 0,
        };
        let mut lanes = Vec::with_capacity(arity);
        match self.arena.as_mut() {
            Some(arena) => {
                for i in 0..arity {
                    lanes.push(match h.lanes.lane(i) {
                        None => absent,
                        Some(c) => arena.encode_at(base + i * LANE_BYTES, c),
                    });
                }
                Frame::Block { prefix, lanes }
            }
            None => {
                let mut payload = Vec::new();
                // `[u64; _]` viewed as bytes, so the destination is word-aligned and
                // `encode_into`'s bitmap fast path is taken deterministically. A
                // `[u8; LANE_BYTES]` has alignment 1 by type yet may still land 8-aligned
                // by luck, which would make *which arm runs* a property of the stack
                // rather than of this file.
                let mut words = [0u64; LANE_BYTES / 8];
                let scratch: &mut [u8] = bytemuck::cast_slice_mut(&mut words);
                for i in 0..arity {
                    lanes.push(match h.lanes.lane(i) {
                        None => absent,
                        Some(c) => {
                            let lane = encode_into(scratch, c);
                            let n = lane.kind.payload_bytes(lane.count);
                            payload.extend_from_slice(&scratch[..n]);
                            lane
                        }
                    });
                }
                Frame::BlocksInline {
                    blocks: vec![WireBlock { prefix, lanes }],
                    payload,
                }
            }
        }
    }

    /// Advance up to `want` blocks, releasing the previous batch implicitly.
    ///
    /// The implicit release is what makes a batch worth having: keeping a separate
    /// round trip to say "done with the last one" would spend one notification per
    /// batch restating what asking for the next batch already proves.
    fn block_advance_many(&mut self, id: u64, want: u32) -> Frame {
        let block_bytes = self.limits.block_bytes();
        let slot_bytes = self.limits.slot_bytes();
        let cap = self.limits.max_blocks.max(1).min(want.max(1) as usize);
        let Some(h) = self.handles.get_mut(&id) else {
            return Self::fault(Status::InvalidArgument, "no such lane handle");
        };
        h.block_open = false;
        let base = h.index * slot_bytes;
        let arity = h.arity;
        let mut out: Vec<WireBlock> = Vec::with_capacity(cap);
        let absent = Lane {
            kind: LaneKind::Absent,
            count: 0,
        };
        // Encoded into the destination as each container is reached, rather than
        // collected first. The comment here used to say payloads had to be gathered
        // before the arena was touched "because writing needs `&mut self` while the
        // containers are borrowed from the handle" -- but `self.handles` and
        // `self.arena` are *different fields*, so borrowing both at once is allowed
        // and the intermediate `Vec<( usize, Vec<u8> )>` bought nothing. Removing it
        // is what a haiiie measurement attributed about 20% of `yesnod`'s CPU and
        // some 9 MiB of peak RSS to, on a 265-lane arena workload.
        //
        // Inline order stays ( block, lane ), which is the order the walk visits, so
        // concatenating needs no sort and no offsets.
        let mut payload = Vec::new();
        // `[u64; _]` viewed as bytes, so the destination is word-aligned and
        // `encode_into`'s bitmap fast path is taken deterministically. A
        // `[u8; LANE_BYTES]` has alignment 1 by type yet may still land 8-aligned
        // by luck, which would make *which arm runs* a property of the stack
        // rather than of this file.
        let mut words = [0u64; LANE_BYTES / 8];
        let scratch: &mut [u8] = bytemuck::cast_slice_mut(&mut words);
        for j in 0..cap {
            let advanced = match h.lanes.advance() {
                Ok(a) => a,
                Err(e) => return Self::fault(status_from_core(&e), "cannot advance"),
            };
            let Some(prefix) = advanced else { break };
            let mut lanes = Vec::with_capacity(arity);
            for i in 0..arity {
                lanes.push(match h.lanes.lane(i) {
                    None => absent,
                    Some(c) => match self.arena.as_mut() {
                        Some(arena) => arena.encode_at(base + j * block_bytes + i * LANE_BYTES, c),
                        None => {
                            let lane = encode_into(scratch, c);
                            let n = lane.kind.payload_bytes(lane.count);
                            payload.extend_from_slice(&scratch[..n]);
                            lane
                        }
                    },
                });
            }
            out.push(WireBlock { prefix, lanes });
        }
        // A batch that returned anything leaves the last block's payloads lent until
        // the next request, which is what `block_open` records for the single-block
        // path and what the implicit release handles here.
        if !out.is_empty() {
            h.block_open = true;
        }
        if self.arena.is_some() {
            Frame::Blocks { blocks: out }
        } else {
            Frame::BlocksInline {
                blocks: out,
                payload,
            }
        }
    }

    /// Read exactly these prefixes, one block each, in the order asked for.
    ///
    /// The target counterpart of [`Self::block_advance_many`], and it shares that
    /// method's implicit release of the previous batch for the same reason: over a
    /// request-response channel, asking for the next batch is what ends the last
    /// one.
    ///
    /// # Where the batch limit comes from, and why exceeding it is a fault
    ///
    /// `max_blocks`, the number already in the greeting -- not a bound of this
    /// method's own. With an arena that is exactly how many sub-slots the handle's
    /// slice was sized for, so a longer batch has nowhere to land; inline, the same
    /// number was clamped down from the payload cap by `with_arena`, so a longer
    /// batch would be refused by this server's own encoder after the work was done.
    /// One number covers both transports because both derived it from the same
    /// capacity.
    ///
    /// It is **refused rather than truncated**, which is the opposite of
    /// `block_advance_many`. There, a short reply means the scan ended and a peer
    /// asks again. Here every target must come back, so a truncated reply would
    /// silently drop targets -- and a dropped target is indistinguishable from a
    /// target at which no lane holds anything, which is a legitimate answer this
    /// method must also be able to give.
    ///
    /// # Validation precedes every mutation
    ///
    /// The whole batch is checked before the first seek, so a batch whose later
    /// target is backwards or outside the window costs nothing: the handle keeps
    /// its position, its open block and its payloads. An **operational** failure
    /// partway through is the other case entirely -- it cannot be undone, so it
    /// poisons the handle and the peer gets a fault instead of the blocks already
    /// gathered. A partial reply would be a correct-looking answer to a different
    /// question.
    fn block_seek_many(&mut self, id: u64, prefixes: &[u64]) -> Frame {
        let block_bytes = self.limits.block_bytes();
        let slot_bytes = self.limits.slot_bytes();
        let cap = self.limits.max_blocks.max(1);
        if prefixes.len() > cap {
            return Self::fault(
                Status::InvalidArgument,
                "more target prefixes than the advertised max_blocks",
            );
        }
        let Some(h) = self.handles.get_mut(&id) else {
            return Self::fault(Status::InvalidArgument, "no such lane handle");
        };
        // Poisoning is asked about separately, and first. `check_targets` refuses a
        // poisoned handle with the same `Invariant` it uses for a batch the peer
        // composed badly, and those two must not reach the peer as one status: this
        // method takes care everywhere else to keep caller input and operational
        // failure apart, and routing a dead handle through the arm below told a peer
        // whose engine read had failed that its own input was wrong. `block_advance`
        // and `block_advance_many` report the same handle as `Internal` because
        // their refusal comes back through `status_from_core`, so asking here is
        // what keeps the three paths saying the same thing about one handle.
        if h.lanes.poisoned() {
            return Self::fault(
                Status::Internal,
                "these key lanes were poisoned by an earlier failure",
            );
        }
        // The whole batch, before anything moves. The engine's message names which
        // rule failed, and it is the caller's input either way -- `status_from_core`
        // would call an `Invariant` internal, which is right for an engine fault
        // and wrong for a batch the peer composed.
        if let Err(e) = h.lanes.check_targets(prefixes) {
            return Self::fault(Status::InvalidArgument, &e.to_string());
        }
        h.block_open = false;
        let base = h.index * slot_bytes;
        let arity = h.arity;
        let mut out: Vec<WireBlock> = Vec::with_capacity(prefixes.len());
        let absent = Lane {
            kind: LaneKind::Absent,
            count: 0,
        };
        let mut payload = Vec::new();
        // Word-aligned for the reason `block_advance_many` records: it is what makes
        // `encode_into`'s bitmap fast path a property of this file rather than of
        // the stack.
        let mut words = [0u64; LANE_BYTES / 8];
        let scratch: &mut [u8] = bytemuck::cast_slice_mut(&mut words);
        for (j, &target) in prefixes.iter().enumerate() {
            if let Err(e) = h.lanes.seek_block(target) {
                // Poisoned by the engine already; the peer gets nothing rather than
                // the blocks gathered so far.
                return Self::fault(status_from_core(&e), "cannot seek to a target prefix");
            }
            let mut lanes = Vec::with_capacity(arity);
            for i in 0..arity {
                lanes.push(match h.lanes.lane(i) {
                    None => absent,
                    Some(c) => match self.arena.as_mut() {
                        Some(arena) => arena.encode_at(base + j * block_bytes + i * LANE_BYTES, c),
                        None => {
                            let lane = encode_into(scratch, c);
                            let n = lane.kind.payload_bytes(lane.count);
                            payload.extend_from_slice(&scratch[..n]);
                            lane
                        }
                    },
                });
            }
            // `target`, not the handle's prefix: they are equal by construction and
            // the target is what the peer asked for, so a block is attributable to
            // its request even if that construction ever changed.
            out.push(WireBlock {
                prefix: target,
                lanes,
            });
        }
        // Every target produced a block, so the last one's payloads are lent until
        // the next request -- the same state the batched advance leaves behind. The
        // emptiness check the advance needs is absent here because a nonempty batch
        // always yields a nonempty reply.
        h.block_open = true;
        if self.arena.is_some() {
            Frame::Blocks { blocks: out }
        } else {
            Frame::BlocksInline {
                blocks: out,
                payload,
            }
        }
    }

    fn block_release(&mut self, id: u64) -> Frame {
        match self.handles.get_mut(&id) {
            Some(h) => {
                h.block_open = false;
                h.lanes.release_block();
                Frame::Done
            }
            None => Self::fault(Status::InvalidArgument, "no such lane handle"),
        }
    }
}

/// Encode one lane's payload into `dst` and describe it.
///
/// **One encoder, two destinations.** `dst` is either the peer's arena slot -- so
/// the container is serialized straight into a page the peer already maps, with no
/// intermediate `Vec` and no second copy -- or a scratch buffer whose bytes are
/// then concatenated into an inline frame. It used to return `( Lane, Vec<u8> )`
/// and every caller copied out of that vector; the direct-to-arena form came from
/// a haiiie measurement ( 2026-09-30 ) showing about 20% less `yesnod` CPU and
/// roughly 9 MiB less peak RSS on a 265-lane arena workload.
///
/// The conversion is here rather than duplicated per transport **because it is
/// where a silent wire bug already lived once**: see the run arm below.
///
/// `dst` must be at least [`LANE_BYTES`] long, which is a true upper bound for
/// every container kind rather than a convention -- `ipc`'s header does that
/// arithmetic ( 8192, 8192 and 8128 bytes ). Returns the number of bytes written
/// implicitly, as `lane.kind.payload_bytes( lane.count )`.
/// The codec's run bytes, rebuilt from the wire's `[ start, end ]` pairs.
///
/// **The one kind whose read-side form and codec form are not the same bytes.**
/// [`encode_into`] below records why from the read direction: in memory a run is
/// `( start, len_minus_1 )` -- the Roaring on-disk form, which is what makes the
/// serialized bytes identical to it -- while the wire says `[ start, end ]`, because
/// emitting the stored pairs handed a consumer a silently wrong set. A write therefore
/// has to convert back, and the codec additionally wants the interval count as a `u16`
/// prefix that a lane carries out of band in its `count`.
///
/// Array and bitmap need no conversion, and that was checked rather than assumed:
/// `decode_array` wants `2 * card` ascending `u16`s and `decode_bitmap` exactly
/// `BITMAP_BYTES` of words, which is byte for byte what a lane of each kind holds.
///
/// Returns `None` on anything it cannot convert, leaving every judgement about the
/// container itself to `codec::decode` -- a fuzz target by contract, so a hostile
/// payload is an error there rather than a panic here.
fn run_codec_bytes(payload: &[u8], count: u32) -> Option<Vec<u8>> {
    let intervals = usize::try_from(count).ok()?;
    if intervals == 0 || intervals > u16::MAX as usize || payload.len() != intervals * 4 {
        return None;
    }
    let mut out = Vec::with_capacity(2 + payload.len());
    out.extend_from_slice(&(intervals as u16).to_le_bytes());
    for pair in payload.as_chunks::<4>().0 {
        let start = u16::from_le_bytes([pair[0], pair[1]]);
        let end = u16::from_le_bytes([pair[2], pair[3]]);
        // A reversed interval is precisely the failure `encode_into`'s comment
        // describes, arriving from the other direction.
        let len_minus_1 = end.checked_sub(start)?;
        out.extend_from_slice(&start.to_le_bytes());
        out.extend_from_slice(&len_minus_1.to_le_bytes());
    }
    Some(out)
}

fn encode_into(dst: &mut [u8], c: &Container) -> Lane {
    debug_assert!(dst.len() >= LANE_BYTES, "a lane slot is LANE_BYTES");
    match c {
        Container::Array(a) => {
            let values = a.as_slice();
            for (slot, value) in dst.as_chunks_mut::<2>().0.iter_mut().zip(values) {
                slot.copy_from_slice(&value.to_le_bytes());
            }
            Lane {
                kind: LaneKind::Array,
                count: values.len() as u32,
            }
        }
        Container::Run(r) => {
            // **Converted, not copied.** In memory a run is `( start, len_minus_1 )`
            // pairs -- the Roaring spec's on-disk form, which is what makes the
            // serialized bytes identical to it -- while the wire says
            // `[ start, end ]`. Emitting the stored pairs gave a consumer following
            // the contract a silently wrong set: a run of 1000..=5999 is
            // `( 1000, 4999 )`, read as an inclusive range that is a thousand values
            // short, and a run whose start exceeds its length reads as a reversed
            // interval.
            let flat = r.as_flat();
            for (slot, pair) in dst
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(flat.as_chunks::<2>().0)
            {
                let (start, len_minus_1) = (pair[0], pair[1]);
                slot[..2].copy_from_slice(&start.to_le_bytes());
                slot[2..].copy_from_slice(&(start + len_minus_1).to_le_bytes());
            }
            Lane {
                kind: LaneKind::Run,
                count: (flat.len() / 2) as u32,
            }
        }
        Container::Bitmap(b) => {
            let words = &mut dst[..yesno_core::BITMAP_WORDS * 8];
            // **Alignment is a property of the destination, not of this function.**
            // An arena slot begins at a multiple of `LANE_BYTES` inside a
            // page-aligned mapping and is always word-aligned; a scratch `Vec<u8>`
            // is aligned to 1. So the fast path is attempted and the portable one
            // is the fallback, rather than the alignment being asserted -- an
            // assertion here would hold for the arena and panic the server on the
            // inline path.
            match bytemuck::try_cast_slice_mut::<u8, u64>(words) {
                Ok(native) if cfg!(target_endian = "little") => {
                    let ok = b.copy_words_into(native);
                    debug_assert!(ok, "a bitmap payload is always BITMAP_WORDS long");
                }
                _ => {
                    let mut buf = [0u64; yesno_core::BITMAP_WORDS];
                    let ok = b.copy_words_into(&mut buf);
                    debug_assert!(ok, "a bitmap payload is always BITMAP_WORDS long");
                    for (slot, word) in words.as_chunks_mut::<8>().0.iter_mut().zip(buf) {
                        slot.copy_from_slice(&word.to_le_bytes());
                    }
                }
            }
            Lane {
                kind: LaneKind::Bitmap,
                count: yesno_core::BITMAP_WORDS as u32,
            }
        }
    }
}

/// Which request kinds a session will accept before `ClientHello`.
///
/// Exposed so a test can assert the greeting requirement without reaching into the
/// session's private state.
pub fn requires_greeting(kind: Kind) -> bool {
    !matches!(kind, Kind::ClientHello)
}

/// Serve one connection to completion, blocking.
///
/// Returns when the peer closes. The caller drops the session afterwards, which is
/// what releases its snapshots -- so a peer that crashes mid-scan costs nothing
/// beyond the work already done.
///
/// Blocking rather than async, and on purpose: every request touches the engine,
/// which faults mmap pages and may read from disk, so this belongs on a blocking
/// pool exactly as `do_get` does. An async signature would invite it onto a
/// reactor thread.
/// Map a core codec error onto a channel [`Status`].
///
/// Lived on `Status` as `from_core` until the status vocabulary moved to
/// `yesno-channel`, which must not depend on the storage engine. The mapping
/// needs both, so it belongs here -- the host half -- and every caller was
/// already in this file.
fn status_from_core(e: &yesno_core::CodecError) -> Status {
    match e {
        yesno_core::CodecError::SnapshotTooOld { .. } => Status::SnapshotTooOld,
        // Overload: retryable, and nothing was granted or applied. The channel's
        // retryable status, as for an empty slot; `Internal` until 2026-11-30.
        yesno_core::CodecError::ReaderRegistryFull { .. }
        | yesno_core::CodecError::CommitRingFull => Status::Unavailable,
        // The peer's expression has no value; see `CodecError::BadExpression`.
        // The channel carries set expressions only, and none of them can reach
        // this today, so it is pinned by a unit test until arithmetic does.
        yesno_core::CodecError::BadExpression(_) => Status::InvalidArgument,
        _ => Status::Internal,
    }
}

pub fn serve_blocking<S>(session: &mut Session, mut stream: S) -> std::io::Result<()>
where
    S: std::io::Read + std::io::Write,
{
    let hello = session
        .hello()
        .encode()
        .map_err(<std::io::Error as InvalidData>::new_invalid)?;
    stream.write_all(&hello)?;
    let mut buf = Vec::new();
    while let Some(frame) = read_frame(&mut stream, &mut buf)? {
        let reply = session.handle(frame);
        let bytes = reply
            .encode()
            .map_err(<std::io::Error as InvalidData>::new_invalid)?;
        stream.write_all(&bytes)?;
    }
    Ok(())
}

/// Turn a protocol error into an `io::Error`, so the loop has one error type.
trait InvalidData {
    fn new_invalid(e: crate::ipc::IpcError) -> std::io::Error;
}

impl InvalidData for std::io::Error {
    fn new_invalid(e: crate::ipc::IpcError) -> std::io::Error {
        std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string())
    }
}

/// Send `fd` to the peer on `stream`, with one byte of payload.
///
/// # Why a byte of payload
///
/// `sendmsg` with only ancillary data and an empty `iovec` is permitted but is not
/// reliably *received*: a zero-length datagram on a stream socket is
/// indistinguishable from nothing arriving, so a reader cannot tell it apart from a
/// peer that has not spoken yet. One byte makes the descriptor's arrival an event
/// the reader can wait for.
///
/// The byte is the protocol version, so a peer that reads it and disagrees learns
/// that before it maps anything.
#[cfg(target_os = "linux")]
pub fn send_fd<S: std::os::fd::AsRawFd>(
    stream: &S,
    fd: std::os::fd::BorrowedFd<'_>,
) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;

    let mut byte = [crate::ipc::VERSION; 1];
    let mut iov = libc::iovec {
        iov_base: byte.as_mut_ptr() as *mut libc::c_void,
        iov_len: 1,
    };
    // The control buffer must be aligned for `cmsghdr`, which a plain byte array is
    // not guaranteed to be. A `u64` array gives 8-byte alignment, which is enough on
    // every platform this builds for.
    const SPACE: usize = 32;
    let mut control = [0u64; SPACE / 8];
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = control.as_mut_ptr() as *mut libc::c_void;
    msg.msg_controllen = SPACE as _;

    // SAFETY: `msg.msg_control` points at `SPACE` writable, suitably aligned bytes,
    // which is what CMSG_FIRSTHDR requires to return a usable header.
    unsafe {
        let cmsg = libc::CMSG_FIRSTHDR(&msg);
        (*cmsg).cmsg_level = libc::SOL_SOCKET;
        (*cmsg).cmsg_type = libc::SCM_RIGHTS;
        (*cmsg).cmsg_len = libc::CMSG_LEN(std::mem::size_of::<libc::c_int>() as u32) as _;
        let raw = fd.as_raw_fd();
        std::ptr::copy_nonoverlapping(
            &raw as *const libc::c_int,
            libc::CMSG_DATA(cmsg) as *mut libc::c_int,
            1,
        );
        msg.msg_controllen = (*cmsg).cmsg_len;
    }

    loop {
        // SAFETY: `msg` describes one writable byte and one well-formed control
        // message, both alive for the call.
        let n = unsafe { libc::sendmsg(stream.as_raw_fd(), &msg, 0) };
        if n >= 0 {
            return Ok(());
        }
        let e = std::io::Error::last_os_error();
        // A signal here is not a failure; anything else is.
        if e.kind() != std::io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

/// Receive a descriptor sent by [`send_fd`], with the version byte it carried.
///
/// Written here rather than left to each peer because the two are one protocol: a
/// receiver that sizes its control buffer differently, or forgets `MSG_CMSG_CLOEXEC`,
/// fails in ways that look like the sender's fault.
#[cfg(target_os = "linux")]
pub fn recv_fd<S: std::os::fd::AsRawFd>(stream: &S) -> std::io::Result<(std::os::fd::OwnedFd, u8)> {
    use std::os::fd::FromRawFd;

    let mut byte = [0u8; 1];
    let mut iov = libc::iovec {
        iov_base: byte.as_mut_ptr() as *mut libc::c_void,
        iov_len: 1,
    };
    const SPACE: usize = 32;
    let mut control = [0u64; SPACE / 8];
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = control.as_mut_ptr() as *mut libc::c_void;
    msg.msg_controllen = SPACE as _;

    let n = loop {
        // SAFETY: `msg` describes one writable byte and a control buffer of SPACE
        // aligned bytes. MSG_CMSG_CLOEXEC is what stops a received descriptor
        // leaking across an exec in the receiver.
        let n = unsafe { libc::recvmsg(stream.as_raw_fd(), &mut msg, libc::MSG_CMSG_CLOEXEC) };
        if n >= 0 {
            break n;
        }
        let e = std::io::Error::last_os_error();
        if e.kind() != std::io::ErrorKind::Interrupted {
            return Err(e);
        }
    };
    if n == 0 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "the peer closed before sending the arena descriptor",
        ));
    }
    // SAFETY: `msg` was filled by `recvmsg` above.
    let cmsg = unsafe { libc::CMSG_FIRSTHDR(&msg) };
    if cmsg.is_null() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "no descriptor accompanied the arena message",
        ));
    }
    // SAFETY: non-null, and produced by `recvmsg` for this buffer.
    unsafe {
        if (*cmsg).cmsg_level != libc::SOL_SOCKET || (*cmsg).cmsg_type != libc::SCM_RIGHTS {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "the ancillary message was not SCM_RIGHTS",
            ));
        }
        let mut raw: libc::c_int = -1;
        std::ptr::copy_nonoverlapping(libc::CMSG_DATA(cmsg) as *const libc::c_int, &mut raw, 1);
        Ok((std::os::fd::OwnedFd::from_raw_fd(raw), byte[0]))
    }
}

/// Serve one connection, writing responses through a shared, lockable writer.
///
/// [`serve_blocking`] owns the whole stream, which is right for a test and wrong for
/// a server: a notification has to reach a peer while its serving thread is blocked
/// in `read`, so the write half must be reachable from elsewhere. The lock is held
/// for exactly one frame, and a frame is the protocol's unit, so a notification may
/// land between responses but never inside one.
pub fn serve_locked<R>(
    session: &mut Session,
    mut reader: R,
    writer: &std::sync::Mutex<impl std::io::Write>,
) -> std::io::Result<()>
where
    R: std::io::Read,
{
    let write_frame = |f: &Frame| -> std::io::Result<()> {
        // A reply this side cannot encode is **our** bug, and killing the connection
        // is the worst way to report it: the peer sees a closed socket and cannot
        // tell a protocol defect from a crash or a restart. Answer a fault instead,
        // which is a status it can log and act on.
        let bytes = match f.encode() {
            Ok(b) => b,
            Err(e) => Frame::Fault {
                status: crate::abi::Status::Internal as u32,
                message: format!("the server could not encode its reply: {e}"),
            }
            .encode()
            .map_err(<std::io::Error as InvalidData>::new_invalid)?,
        };
        let mut w = writer
            .lock()
            .map_err(|_| std::io::Error::other("the channel writer lock was poisoned"))?;
        w.write_all(&bytes)
    };

    write_frame(&session.hello())?;
    let mut buf = Vec::new();
    while let Some(frame) = read_frame(&mut reader, &mut buf)? {
        let reply = session.handle(frame);
        write_frame(&reply)?;
    }
    Ok(())
}

/// One page of a key's ordinals, resuming strictly above `after`.
///
/// # Why this walks chunks instead of calling `load`
///
/// `Snapshot::load` materializes the whole set, so paging with it would
/// re-materialize the remainder for every page -- quadratic in the number of pages,
/// which is the opposite of what paging is for. `key_stream` is lazy and can `seek`,
/// so a page costs one seek plus the chunks it actually reads.
///
/// The `after` ordinal may sit in the middle of a chunk, so the chunk containing it
/// is decoded and its ordinals at or below it are skipped. Only that first chunk
/// pays that.
/// One page of the ordinals an expression selects.
///
/// # Why this materializes where [`load_page`] seeks
///
/// A key's page is a seek into a persisted stream, because the answer is on
/// disk in ascending order. **An expression's answer is computed**, so there is
/// nothing to seek into and the set has to be built. The Flight surface records
/// the same choice for the same reason.
///
/// What stops paging from costing a whole evaluation per page is the bound: the
/// expression is intersected with everything above `after` *before* it is
/// evaluated, so a later page builds only what is left. A peer reading a whole
/// filtered set should still ask for one large page rather than many small ones
/// -- one evaluation beats several -- which is what the frame's own
/// documentation tells it.
fn eval_page(
    snap: &Snapshot,
    expr: &yesno_wire::SetExpr,
    after: Option<u64>,
    want: usize,
) -> yesno_core::Result<Frame> {
    let bounded = match after {
        None => expr.clone(),
        Some(a) => match a.checked_add(1) {
            // `u64::MAX` is reserved and unstorable, so a resume from
            // `u64::MAX - 1` is the end of the set rather than an empty range
            // worth evaluating.
            None => {
                return Ok(Frame::Ordinals {
                    values: Vec::new(),
                    more: 0,
                })
            }
            Some(lo) => yesno_wire::SetExpr::And(vec![
                expr.clone(),
                yesno_wire::SetExpr::Range(lo, u64::MAX),
            ]),
        },
    };
    let set = yesno_eval::lower(&bounded, snap)?.collect_set()?;
    // One more than asked, so `more` is answered by what was found rather than
    // inferred from the page being full -- exactly as `load_page` does.
    let mut values: Vec<u64> = Vec::with_capacity(want.min(1024) + 1);
    for ordinal in set.iter() {
        values.push(ordinal);
        if values.len() > want {
            break;
        }
    }
    let more = values.len() > want;
    values.truncate(want);
    Ok(Frame::Ordinals {
        values,
        more: u8::from(more),
    })
}

fn load_page(
    snap: &Snapshot,
    key: u64,
    after: Option<u64>,
    want: usize,
) -> yesno_core::Result<Frame> {
    use yesno_core::ChunkStream;

    let mut stream = snap.key_stream(key)?;
    if let Some(a) = after {
        let (prefix, _) = yesno_core::split(a);
        stream.seek(prefix)?;
    }
    // One more than asked, so `more` is answered by what was found rather than
    // inferred from the page being full -- a full page is not evidence of another.
    let mut out: Vec<u64> = Vec::with_capacity(want.min(1024) + 1);
    'outer: while out.len() <= want {
        let Some((prefix, container)) = stream.next_chunk()? else {
            break;
        };
        for low in container.iter() {
            let ordinal = yesno_core::join(prefix, low);
            if after.is_some_and(|a| ordinal <= a) {
                continue;
            }
            out.push(ordinal);
            if out.len() > want {
                break 'outer;
            }
        }
    }
    let more = out.len() > want;
    out.truncate(want);
    Ok(Frame::Ordinals {
        values: out,
        more: u8::from(more),
    })
}

#[cfg(test)]
mod tests {
    /// The copied format constant still equals the engine's.
    ///
    /// `yesno-channel` carries its own `BITMAP_WORDS` because a peer must not
    /// link the storage engine, so the value exists twice. This crate is the
    /// only one that can see both, which makes it the only place the copy can
    /// be checked -- and an unchecked copy of a format constant is how two
    /// sides of a wire quietly stop agreeing.
    #[test]
    fn the_copied_bitmap_word_count_matches_the_engine() {
        assert_eq!(
            crate::ipc::BITMAP_WORDS,
            yesno_core::BITMAP_WORDS,
            "yesno-channel's copy of BITMAP_WORDS has drifted from yesno-core's"
        );
    }

    use super::*;

    /// A lane encodes to the same bytes whether or not its destination is aligned.
    ///
    /// [`encode_into`]'s bitmap arm casts the slot to `u64` words when it can and
    /// goes byte by byte when it cannot, and which arm runs is a property of the
    /// destination address rather than of this file. Both call sites now hand it an
    /// aligned buffer, so the fallback is there for a big-endian host and for any
    /// future caller that does not -- which means nothing would otherwise exercise
    /// it, and a defect in it would surface only on hardware nobody runs the gate
    /// on. This pins the two arms against each other directly.
    #[test]
    fn a_lane_is_the_same_bytes_at_any_alignment() {
        // Above ARRAY_MAX so `from_sorted` yields a bitmap, then a run and an array,
        // so the loop is not only the arm that casts.
        let dense: Vec<u16> = (0..=(yesno_core::ARRAY_MAX as u16 + 1000)).collect();
        for c in [
            Container::from_sorted(&dense),
            Container::from_sorted(&[1000, 1001, 1002, 1003, 1004]),
            Container::from_sorted(&[7, 9, 11]),
        ] {
            let mut words = [0u64; LANE_BYTES / 8];
            let aligned: &mut [u8] = bytemuck::cast_slice_mut(&mut words);
            let lane_a = encode_into(aligned, &c);
            let n = lane_a.kind.payload_bytes(lane_a.count);
            let from_aligned = aligned[..n].to_vec();

            // Offset so the slice cannot be word-aligned, whatever the stack did.
            let mut raw = [0u8; LANE_BYTES + 8];
            // An odd address cannot be word-aligned, and needs at most two bytes of
            // slack -- the first attempt computed `8 - ptr % 8 + 1`, which reaches 9
            // and ran off the end of the buffer.
            let off = if (raw.as_ptr() as usize).is_multiple_of(2) {
                1
            } else {
                2
            };
            let misaligned = &mut raw[off..off + LANE_BYTES];
            assert!(
                !(misaligned.as_ptr() as usize).is_multiple_of(8),
                "this test is vacuous unless the destination really is misaligned"
            );
            let lane_b = encode_into(misaligned, &c);

            assert_eq!(lane_a, lane_b, "the descriptors must agree");
            assert_eq!(
                from_aligned,
                misaligned[..n].to_vec(),
                "{:?} encoded differently when the destination was misaligned",
                lane_a.kind
            );
        }
    }

    // ---- A poisoned handle, as a peer sees it ----------------------------------
    //
    // `KeyLanes` poisons itself when a seek or a payload read fails, and the
    // `Session` has to turn that into something a peer can act on. The core tests
    // cover the engine's half by calling `poison` directly; these cover this
    // file's half, which until now was asserted nowhere -- and the first thing
    // that showed up when it was asserted was a wrong status, recorded in
    // `.agents/docs/JOURNAL.md` under 2026-10-20.
    //
    // **The one thing these tests reach past the protocol for is the poisoning
    // itself**, through the private handle map. There is no frame that poisons a
    // handle and there must not be: poisoning is what an *operational* failure
    // does, and `Session::handle` offers no way to make an engine read fail. The
    // alternative considered was a `#[doc( hidden )] pub fn poison_for_test` on
    // `Session`, which would let these live beside the other protocol tests in
    // `tests/channel_session.rs` at the cost of a public method whose only
    // purpose is to break a handle. One line of private access inside the crate
    // is the cheaper of the two. Everything else here goes through `handle`.
    //
    // What is still **not** covered, and is filed as
    // `lane-handle-poisoning-is-untested-above-the-engine`: a real operational
    // failure driving the engine into this state. These start from the state, not
    // from the fault that produces it.

    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A greeted session on a two-key database, with one handle over the whole
    /// prefix space and a block already read.
    ///
    /// `max_blocks` is 4 so a target batch can be legal, and `max_handles` is 2 so
    /// a leaked arena slot is observable rather than merely likely.
    fn session_with_handle(tag: &str) -> (Cleanup, Session, u64) {
        let mut dir = std::env::temp_dir();
        dir.push(format!("yesno-poison-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let clean = Cleanup(dir.clone());

        let db = yesno_core::Db::open_with(
            &dir,
            yesno_core::DbOptions {
                shards: 1,
                ..Default::default()
            },
        )
        .unwrap();
        let mut b = db.batch();
        // key 10: chunks 0, 1 and 5. key 30: chunk 3, so some blocks have an absent
        // lane and the fixture is not uniformly present.
        for c in [0u64, 1, 5] {
            for i in 0..3u64 {
                b.insert(10, c * 65536 + 7 + i);
            }
        }
        b.insert_range(30, 3 * 65536, 3 * 65536 + 4096);
        b.commit().unwrap();
        db.checkpoint().unwrap();

        let slot = std::sync::Arc::new(std::sync::RwLock::new(Some(std::sync::Arc::new(db))));
        let host = crate::Host::new(slot, 1, crate::abi::Role::Leader);
        let limits = Limits {
            max_handles: 2,
            max_lanes: 4,
            max_blocks: 4,
            max_snapshots: 8,
            max_writes: crate::ipc::MAX_WRITES,
            max_expr_bytes: crate::ipc::MAX_EXPR_BYTES,
        };
        let arena = Arena::new(limits.arena_bytes()).expect("memfd arena");
        let mut s = Session::new(host, arena, limits);
        assert_eq!(
            s.handle(Frame::ClientHello {
                protocol: crate::ipc::VERSION as u32,
                name: "poison".into()
            }),
            Frame::Done
        );
        let snapshot = match s.handle(Frame::SnapshotOpen) {
            Frame::SnapshotOpened { snapshot, .. } => snapshot,
            other => panic!("{other:?}"),
        };
        let lanes = match s.handle(Frame::LanesAcquire {
            snapshot,
            keys: vec![10, 30],
        }) {
            Frame::LanesAcquired { lanes, .. } => lanes,
            other => panic!("{other:?}"),
        };
        (clean, s, lanes)
    }

    /// Put the handle into the state a failed seek or payload read leaves behind.
    fn poison(s: &mut Session, lanes: u64) {
        s.handles
            .get_mut(&lanes)
            .expect("the fixture's handle")
            .lanes
            .poison();
    }

    fn status_of(f: &Frame) -> u32 {
        match f {
            Frame::Fault { status, .. } => *status,
            other => panic!("expected a fault, got {other:?}"),
        }
    }

    /// A dead handle is an engine failure, not a bad request.
    ///
    /// This is a regression test for a defect this file shipped on 2026-10-19 and
    /// kept for a day: `Session::block_seek_many` asked `check_targets` first,
    /// and `check_targets` refuses a poisoned handle with the same `Invariant` it
    /// uses for a batch the peer composed badly. Every such refusal was reported
    /// as `InvalidArgument`, so a peer whose engine read had failed was told its
    /// own input was wrong -- the one distinction the method is written to
    /// preserve, lost on the path that most needed it.
    ///
    /// **The batch below is deliberately legal**: ascending, unique, inside the
    /// window and past the position. Nothing about it is refusable, so the status
    /// can only be about the handle.
    #[test]
    fn a_poisoned_handle_faults_a_target_batch_as_an_engine_failure() {
        let (_c, mut s, lanes) = session_with_handle("targets");
        poison(&mut s, lanes);
        let f = s.handle(Frame::BlockSeekMany {
            lanes,
            prefixes: vec![1, 3],
        });
        assert_eq!(
            status_of(&f),
            Status::Internal as u32,
            "a poisoned handle must not come back as the peer's input error"
        );
        assert_ne!(
            status_of(&f),
            Status::InvalidArgument as u32,
            "this is the exact confusion the check exists to prevent"
        );
    }

    /// Every later request fails, and the peer can still tidy up.
    ///
    /// The three read paths must agree about one handle, which is why this asserts
    /// the batched advance as well as the single one: they reach the poisoned
    /// state through different calls -- `advance` for both, `check_targets` for
    /// the batch -- and a status that depended on which request arrived would make
    /// a peer's retry logic depend on its own last choice of frame.
    ///
    /// `BlockRelease` is the exception and answers `Done`. It is not a read: it
    /// says "I am finished with the payloads", and a peer that has just been
    /// faulted has to be able to say that. Refusing it would leave a conscientious
    /// peer with no way to close out the handle except by releasing it.
    #[test]
    fn a_poisoned_handle_refuses_every_later_read() {
        let (_c, mut s, lanes) = session_with_handle("reads");
        assert!(matches!(
            s.handle(Frame::BlockAdvance { lanes }),
            Frame::Block { .. }
        ));
        assert_eq!(s.handle(Frame::BlockRelease { lanes }), Frame::Done);
        poison(&mut s, lanes);

        for f in [
            s.handle(Frame::BlockAdvance { lanes }),
            s.handle(Frame::BlockAdvanceMany {
                lanes,
                max_blocks: 2,
            }),
            s.handle(Frame::BlockSeekMany {
                lanes,
                prefixes: vec![5],
            }),
        ] {
            assert_eq!(
                status_of(&f),
                Status::Internal as u32,
                "all three read paths must describe the same dead handle the same way"
            );
        }
        assert_eq!(
            s.handle(Frame::BlockRelease { lanes }),
            Frame::Done,
            "a faulted peer must still be able to give the payloads back"
        );
    }

    /// Poisoning drops the containers of the block the peer was reading.
    ///
    /// Not merely "the peer cannot ask for them again" -- the handle stops holding
    /// them, so a later bug that found a way back in would find nothing rather
    /// than a half-advanced block that reads like a whole one. The engine does
    /// this; what this asserts is that the `Session` keeps no second copy of its
    /// own, which it does not and which is worth a test because both batched paths
    /// encode straight through `h.lanes.lane( i )`.
    ///
    /// The arena bytes are a separate matter and are **not** claimed here: with a
    /// shared region the last block's payloads are in the peer's own mapping and
    /// poisoning cannot erase them. What ends that lend is the response, and the
    /// response is a fault.
    #[test]
    fn poisoning_drops_the_block_the_peer_was_reading() {
        let (_c, mut s, lanes) = session_with_handle("open");
        assert!(matches!(
            s.handle(Frame::BlockAdvance { lanes }),
            Frame::Block { .. }
        ));
        let h = s.handles.get(&lanes).expect("the fixture's handle");
        assert!(h.lanes.present() > 0, "the test is vacuous without a block");
        poison(&mut s, lanes);
        let h = s
            .handles
            .get(&lanes)
            .expect("the handle is kept, not dropped");
        assert_eq!(
            h.lanes.present(),
            0,
            "a poisoned handle holds no containers"
        );
        assert_eq!(
            (0..h.arity).filter(|&i| h.lanes.lane(i).is_some()).count(),
            0,
            "and no lane of it is readable"
        );
    }

    /// Releasing a poisoned handle gives the arena slot back.
    ///
    /// A session that leaked a slot per poisoning would run out of handles and
    /// then refuse an acquisition for a reason unrelated to the failure that
    /// actually happened -- the worst kind of second-order fault, because the peer
    /// is told about a limit rather than about the engine. With `max_handles` at 2
    /// the leak is immediate and the reused offset is checkable.
    #[test]
    fn releasing_a_poisoned_handle_returns_its_arena_slot() {
        let (_c, mut s, first) = session_with_handle("slots");
        let snapshot = match s.handle(Frame::SnapshotOpen) {
            Frame::SnapshotOpened { snapshot, .. } => snapshot,
            other => panic!("{other:?}"),
        };
        let off = |f: Frame| match f {
            Frame::LanesAcquired { arena_off, .. } => arena_off,
            other => panic!("{other:?}"),
        };
        let second = off(s.handle(Frame::LanesAcquire {
            snapshot,
            keys: vec![10],
        }));
        assert_ne!(second, 0, "the second handle takes the second slot");
        assert_eq!(s.outstanding().1, 2, "both handles are live");

        poison(&mut s, first);
        assert_eq!(s.handle(Frame::LanesRelease { lanes: first }), Frame::Done);
        assert_eq!(s.outstanding().1, 1, "the poisoned handle was dropped");

        // Offset 0, because the fixture's handle was the first acquisition and so
        // took the first slot. Asserting the number rather than merely that an
        // acquisition succeeded is what makes this about the slot: with
        // `max_handles` at 2 a leaked slot would refuse outright, but a slot
        // freed and then mis-indexed would succeed and overlap the live handle.
        let again = off(s.handle(Frame::LanesAcquire {
            snapshot,
            keys: vec![30],
        }));
        assert_eq!(again, 0, "the poisoned handle's slot comes back for reuse");
        assert_ne!(again, second, "and it is not the live handle's slot");
        assert_eq!(s.outstanding().1, 2);
    }

    /// Overload is retryable and says so. Both errors were `Invariant`s and
    /// reached a peer as `Internal` until 2026-11-30, when an external load test
    /// found its client could only back off by matching the message.
    #[test]
    fn overload_is_unavailable_rather_than_internal() {
        use crate::abi::Status;
        use yesno_core::CodecError;
        let full = CodecError::ReaderRegistryFull {
            which: "the snapshot registry",
        };
        assert_eq!(super::status_from_core(&full), Status::Unavailable);
        assert_eq!(
            super::status_from_core(&CodecError::CommitRingFull),
            Status::Unavailable
        );
        assert_eq!(
            super::status_from_core(&CodecError::Invariant("anything else")),
            Status::Internal
        );
    }

    /// An expression with no value is the peer's error, not the engine's.
    #[test]
    fn a_bad_expression_is_the_peers_invalid_argument() {
        use crate::abi::Status;
        use yesno_core::CodecError;
        assert_eq!(
            super::status_from_core(&CodecError::BadExpression("division by zero")),
            Status::InvalidArgument
        );
    }
}
