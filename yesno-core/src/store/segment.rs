//! The mmap'd shard address space, and the bridge to `arrow_buffer::Buffer`.
//!
//! **The mapping `unsafe` lives here**, at exactly two call sites:
//!
//! 1. `memmap2::MmapOptions::map` — unavoidable; mapping a file is unsafe by
//!    nature because another process can truncate it underneath us.
//! 2. `Buffer::from_custom_allocation` — hands Arrow a raw pointer whose
//!    lifetime is governed by an [`ExtentGuard`].
//!
//! **This header claimed until 2026-09-14 that "all `unsafe` in the crate lives
//! in this module" and that "nothing else in `yesno-core` uses `unsafe`".**
//! Counted with `#[cfg(test)]` stripped there are **25 `unsafe` blocks and 12
//! `unsafe fn` across six files** — two here, four in `db/readers.rs` ( two more
//! mappings plus `kill` and `errno` ), and nineteen SIMD-intrinsic blocks in
//! `ops/{array,bitmap,mixed,run}.rs`. The claim was true when written and the
//! NEON arms landed afterwards. Container casts do still go through `bytemuck`'s
//! checked variants, which is the part that remains true.
//!
//! # I6: mappings are append-only
//!
//! The file is mapped in fixed-size segments. On growth a **new** segment is
//! pushed; an existing one is never `mremap`ped, never unmapped while a
//! `Buffer` may point into it, and the file never shrinks.
//!
//! - A `Buffer` derived from segment *k* holds an `Arc<MmapSegment>`, so that
//!   address range stays mapped even if hundreds more segments are added later.
//! - `SEGMENT_SIZE` is a multiple of [`SLAB_SIZE`], so **no slab — and therefore
//!   no extent — straddles a segment boundary** and a single `Buffer` never
//!   needs two guards.
//! - Space is returned by punching holes, never by truncating -- see
//!   [`SegmentedMmap::punch`], which `DbStore::reclaim_deferred` calls for each
//!   slab that empties. **This sentence described a mechanism that did not exist
//!   until 2026-09-27**; a consumer measured the consequence before any test
//!   could, because the only test of I6 asserted apparent size, which punching
//!   does not change. Truncating under
//!   a live mapping raises `SIGBUS`, which is not catchable as a `Result` and
//!   would abort the process.
//!
//! # I2: mapped pages are read-only and immutable once published
//!
//! The mapping is `PROT_READ`. All writes go through `pwrite` on a separate
//! descriptor. Two reasons, and the second is the important one:
//!
//! 1. `msync` gives no ordering control, so a writable mapping cannot express
//!    the write ordering a checkpoint needs.
//! 2. Containers hand out `&[u8]` / `&[u16]` / `&[u64]` slices aliasing the
//!    mapping. Writing through one of those while a snapshot can observe it is
//!    **undefined behaviour**, not merely a torn read. A `PROT_WRITE` mapping
//!    would turn that from impossible into merely unlikely.
//!
//! This relies on `pwrite` and `MAP_SHARED` being coherent through a unified
//! page cache. That is true on Linux and macOS, and **measured true on Windows
//! for cached I/O on local NTFS** (2026-12-03, 0 stale reads in about 170 M
//! checks across threads, processes and growth; `LTM/windows-port-feasibility.md`),
//! which is what the Windows write path below relies on.
//!
//! # Durability on Windows: flush the written ranges, not the file
//!
//! **`FlushFileBuffers` on a file with a live mapping walks the whole mapping.**
//! It costs in proportion to the file's total mapped bytes, and such flushes
//! serialize across the machine. Measured: 65 flushes per second in total
//! across 16 threads on mapped 1 GiB files, against about 3 800 unmapped; one
//! 1 GiB view and sixteen 64 MiB views cost the same. `SuperblockCommit::run`
//! syncs three times per shard checkpoint, so that is a checkpoint's cost.
//! WSL2 on the same machine showed no such effect, so it is Windows', not the
//! drive's.
//!
//! So on Windows, [`SegmentedMmap::sync`] does not flush the file. It flushes
//! **exactly the ranges written since the last sync**, with `FlushViewOfFile`
//! over this module's own read-only view (measured to write pages `WriteFile`
//! dirtied, one device write per page). Then it flushes the drive's cache,
//! through a one-byte companion file, `<shard>.flush`, that is never mapped. The
//! byte is rewritten each time so that NTFS certainly sends the flush; a
//! drive's cache flush covers every completed write, whichever file it went to.
//!
//! **Neither primitive makes NTFS metadata durable**, and the metadata that
//! matters is the valid data length. A write past it moves it, and a crash that
//! loses the move reads the write back as zeroes. So:
//!
//! - The file is not sparse. Clusters are allocated at `set_len`, and a write
//!   below the valid data length changes no metadata at all.
//! - A write that ends at or below `durable_vdl` takes the range path.
//!   `durable_vdl` is the valid data length **queried** (`FSCTL_QUERY_FILE_REGIONS`)
//!   before a full flush that then completed. It is never assumed: a single
//!   zero byte written past the valid data length was measured **not** to move
//!   it.
//! - Any other write, and any growth, marks the metadata dirty, and the next
//!   sync is a full `FlushFileBuffers`. Such a write also pads: it writes one
//!   4 KiB page of zeroes at the next `VDL_STEP` boundary, so that the valid data
//!   length moves ahead and the checkpoints after it take the range path. The
//!   padding lands only above every byte ever written. At open that floor is the
//!   queried valid data length, above which the file reads as zeroes anyway,
//!   so padding never changes what the file holds.
//!
//! The price is that a Windows shard file is fully allocated, a whole
//! `SEGMENT_SIZE` at a time, where Linux leaves holes; and `punch` returns no
//! space there.
//!
//! # Refcounting is one of three reclamation conditions, not the rule
//!
//! [`ExtentGuard`] keeps a segment mapped for as long as any `Buffer` derived
//! from it lives, which covers a `Buffer` that escaped into a result outliving
//! its snapshot. [`SegmentedMmap::any_pinned_in`] makes that observable, and it
//! is what answers reclamation **condition 3**.
//!
//! It is emphatically not sufficient on its own. A snapshot can be *entitled* to
//! an extent it has not read yet, at which moment nothing points into it and the
//! refcount is zero — freeing on that basis alone would pull the extent out from
//! under a reader that was about to materialize it. Condition 1 ( the version
//! watermark ) covers entitled-but-unread; condition 3 covers read-and-escaped.
//! Neither implies the other. See `alloc::Pending`.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::Path;
use std::ptr::NonNull;
use std::sync::{Arc, Mutex, Weak};

use arrow_buffer::alloc::Allocation;
use arrow_buffer::Buffer;

use crate::error::{CodecError, Result};
use crate::store::SLAB_SIZE;

// `fallocate`, declared here rather than through the `libc` crate.
//
// **This is a dependency-budget decision, not a style one.** `yesno-core`
// promises five direct dependencies -- README.md sells that, and the "lean core"
// CI job fails if the count grows -- and the limits are calibrated to exactly
// this tree: 5 direct, 36 transitive lines. Taking `libc` directly for this one
// call put both at 6 and 37, so the job was red from 2026-09-27 until this was
// noticed. `libc` is still *in* the tree, transitively under `memmap2`; the
// budget is about what the core reaches for on its own. `db::readers` declares
// `kill` the same way and for the same reason.
//
// # The signature, and why 32-bit must not compile
//
// `off_t` is the hazard. On 64-bit Linux it is `i64`, which is what these
// arguments are. On a 32-bit target without large-file support it is 32 bits,
// and glibc redirects `fallocate` to `fallocate64` under
// `_FILE_OFFSET_BITS=64` -- so a hand declaration taking `i64` there would pass
// arguments the callee reads at the wrong width and punch a hole at the wrong
// offset. That is silent data loss, so the assertion below makes such a target a
// **compile error** rather than a wrong answer. The `libc` crate is what
// normally insulates a caller from this; declaring the symbol ourselves means
// owning it, and the honest way to own it is to refuse the case we have not
// thought through. Every target this crate is built for is 64-bit.
#[cfg(target_os = "linux")]
const _: () = assert!(
    std::mem::size_of::<usize>() == 8,
    "punch() hand-declares fallocate with 64-bit off_t; a 32-bit Linux target \
     needs fallocate64 or the libc crate before this can be trusted"
);

/// Keep the file length; the punched range becomes a hole, not a truncation.
#[cfg(target_os = "linux")]
const FALLOC_FL_KEEP_SIZE: i32 = 0x01;
/// Deallocate the range. Reads back as zeroes. Requires `KEEP_SIZE`.
#[cfg(target_os = "linux")]
const FALLOC_FL_PUNCH_HOLE: i32 = 0x02;

#[cfg(target_os = "linux")]
extern "C" {
    fn fallocate(fd: i32, mode: i32, offset: i64, len: i64) -> i32;
}

/// Bytes per mmap segment. A multiple of [`SLAB_SIZE`] so no extent straddles a
/// segment boundary.
///
/// 1 GiB balances two costs: smaller segments mean more `Arc` clones on the read
/// path, larger ones mean a single long-lived `Buffer` pins more *virtual*
/// address space ( physical pages stay page-cache backed and evictable, so this
/// is address space, not RSS ). Do not go below 256 MiB or above 4 GiB.
pub const SEGMENT_SIZE: u64 = 1 << 30;

const _: () = assert!(
    SEGMENT_SIZE.is_multiple_of(SLAB_SIZE),
    "a slab must never straddle a segment boundary"
);

/// One mapped region of the shard file. Immutable for its whole lifetime.
pub struct MmapSegment {
    map: memmap2::Mmap,
    base: u64,
}

impl MmapSegment {
    #[inline]
    pub fn base(&self) -> u64 {
        self.base
    }

    #[inline]
    pub fn as_slice(&self) -> &[u8] {
        &self.map
    }

    /// Does this segment cover `[cell, cell + len)`?
    #[inline]
    fn covers(&self, cell: u64, len: usize) -> bool {
        cell >= self.base && cell + len as u64 <= self.base + self.map.len() as u64
    }
}

// `MmapSegment` is `Send + Sync` by derivation: `memmap2::Mmap` already is, and
// `u64` is. No hand-written `unsafe impl` is needed, and adding one would be
// worse than redundant — it would silently keep holding if a future field made
// the type genuinely thread-unsafe. Asserted so that stays true.
const _: fn() = || {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<MmapSegment>();
};

/// Keeps a segment mapped for as long as an Arrow `Buffer` points into it.
///
/// Handed to `Buffer::from_custom_allocation` as the allocation owner. The
/// `Arc<MmapSegment>` is the load-bearing field: it is what makes the pointer
/// handed to Arrow remain valid for the `Buffer`'s whole life, however far that
/// `Buffer` travels.
pub struct ExtentGuard {
    /// Never read, and that is the entire point.
    ///
    /// This field exists for its `Drop` behaviour: holding the `Arc` is what
    /// keeps the mapping alive for as long as any `Buffer` derived from it. The
    /// compiler's "never read" warning is correct and must not be resolved by
    /// deleting the field — doing so would compile cleanly and produce a
    /// dangling pointer the moment the last other reference to the segment went
    /// away.
    #[allow(dead_code)]
    seg: Arc<MmapSegment>,
}

// `Allocation` has a blanket impl for `T: RefUnwindSafe + Send + Sync`, so this
// is a bound to satisfy rather than a trait to implement. The static assertion
// keeps a future field ( a `Cell`, an `Rc` ) from silently removing the property
// and turning the `from_custom_allocation` call below into a compile error far
// from its cause.
const _: fn() = || {
    fn assert_allocation<T: Allocation>() {}
    assert_allocation::<ExtentGuard>();
};

/// The shard's address space: an append-only vector of mapped segments plus a
/// separate write descriptor.
pub struct SegmentedMmap {
    file: File,
    /// Cells with at least one live Arrow `Buffer` pointing into them.
    ///
    /// This is reclamation condition 3 made answerable. Each `buffer_at` shares
    /// one [`ExtentGuard`] per cell and records a `Weak` to it, so a cell is
    /// pinned exactly while some `Buffer` derived from it is alive — including
    /// long after the `Snapshot`, the `ShardStore`, and the `Db` are gone,
    /// which is the case the version watermark cannot see.
    ///
    /// A `BTreeMap` rather than a `HashMap` because the question asked is a
    /// *range* one: a packed page is freed at its base cell while the `Buffer`s
    /// into it point at payload offsets scattered through the page.
    pinned: Vec<Mutex<BTreeMap<u64, Weak<ExtentGuard>>>>,
    /// Append-only. Existing entries are never replaced, only added to.
    ///
    /// Held as an `Arc<Vec<_>>` rather than a bare `Vec` so that
    /// [`Self::published_segments`] is an `Arc` clone and not a copy. A reader opens one
    /// stream a lane, so a copy there is `O( lanes )` allocations for a view that almost
    /// never changes; growth pays the copy instead, under `Arc::make_mut`, and only while
    /// some reader still holds the previous snapshot.
    segs: Mutex<Arc<Vec<Arc<MmapSegment>>>>,
    /// Regions whose stored checksum has been recomputed and matched, as
    /// `file offset -> byte length`.
    ///
    /// **Keyed on file offset, deliberately, not on a page id.** A freed and
    /// reallocated node recycles its id, so an id-keyed entry would go stale
    /// *silently* — the worst possible failure for a cache that exists to catch
    /// corruption. An offset names one region of one file for as long as the
    /// file exists.
    ///
    /// Emptied for every intersecting region by [`Self::write_at`], which is the
    /// only thing in the crate that changes bytes already in the file
    /// ( `set_len` only ever grows it, under I6 ). That invalidation is *exact*
    /// rather than conservative because I2 forbids rewriting a published extent:
    /// a write can only land on space no snapshot can reach.
    verified: Vec<Mutex<VerifiedCache>>,
    /// The Windows durability path; `None` for a read-only open. See the
    /// module header, "Durability on Windows".
    #[cfg(windows)]
    win: Option<win::Durability>,
}

/// Bounded two-generation set of verified regions.
///
/// # Why this is bounded at all
///
/// It was not, until 2026-09-15. Entries were inserted on first verification
/// and removed **only** by a write that overlapped them, so the map grew with
/// the number of distinct regions ever read and nothing else ever shrank it.
/// Measured then: reading 1000 / 2000 / 3000 / 4000 distinct keys produced
/// 52 / 100 / 148 / 198 entries with no plateau. That is bounded by the
/// database's page count rather than by anything the cache controls -- a full
/// scan populates one entry per page and holds it for the life of the process.
///
/// # Why eviction is safe and staleness is not
///
/// The asymmetry is the whole design. Dropping an entry costs one recomputed
/// CRC over at most [`MAX_VERIFIED_SPAN`] bytes and can never produce a wrong
/// answer. **Keeping** an entry whose bytes have changed is exactly the failure
/// this cache exists to prevent. So the bound may evict as freely as it likes,
/// and `invalidate` must remain exact.
///
/// # Why two generations rather than LRU or clear-on-full
///
/// True LRU needs a per-entry clock the read path would have to maintain and a
/// way to find the minimum, which is a second structure. Clearing everything at
/// the cap is simplest but discards the hot set wholesale, so the next sweep
/// re-verifies **every** region at once. Two generations need no clock: a hit
/// in `old` is promoted to `young`, and when `young` fills, `old` is dropped and
/// `young` takes its place. Anything used since the last rotation survives it,
/// so the hot set persists and at most half the entries are lost at a time.
#[derive(Default)]
struct VerifiedCache {
    young: BTreeMap<u64, u32>,
    old: BTreeMap<u64, u32>,
}

/// Entries per generation; the cache holds at most twice this.
///
/// At roughly 24 bytes per `BTreeMap` entry this is about 3 MB per segment at capacity, and
/// one segment per shard. Sized for the *hot* set rather than the corpus: a miss costs a
/// single CRC over at most [`MAX_VERIFIED_SPAN`] bytes, well under a microsecond, so the
/// cache is there to stop a hot page being re-verified on every read. Deliberately a
/// constant and not a `DbOptions` knob: a knob is public API under R1 / R6 / R7.
///
/// # Raised from 16 384 on 2026-10-05, and the threshold is the point
///
/// The previous value's own comment said "nothing has yet shown a workload that needs a
/// different number". A consumer then showed one -- a repeated filtered scan of a
/// 67 M-document index -- and it reproduces on this crate alone: 70 000 bitmap extents,
/// 551 MB of payload, walked twice in one process.
///
/// ```text
///   generation   warm scan   regions re-verified   bytes      invalidate
///       16 384    156.6 ms   70 722 of 70 722      574.2 MB    87 ns/call
///       32 768    157.3 ms   70 722 of 70 722      574.2 MB    99 ns/call
///       49 152     80.6 ms   21 570                176.7 MB    80 ns/call
///       65 536     44.5 ms    5 186                 42.5 MB   106 ns/call
/// ```
///
/// **The shape is a threshold, not a curve.** Two generations hold at most `2 * N`, so the
/// cache is useless until that exceeds the working set and nearly free afterwards: 16 384
/// and 32 768 re-verify *every* region, and 65 536 re-verifies 7% of them. So this number
/// is not "better"; it is **large enough for a corpus of this scale**, and a working set an
/// order of magnitude bigger would see exactly the 16 384 behaviour again. **Do not raise it
/// again on that evidence** -- a constant that chases the corpus is the wrong mechanism, and
/// the right answer for a scan that cannot fit would be to stop caching it rather than to
/// widen the bound until it does.
///
/// # The two costs, measured rather than assumed
///
/// **Memory is not separable from allocator noise at this scale.** Anonymous growth for an
/// open-and-scan process was 7.8, 8.5, 10.9 and 8.5 MiB across the four capacities above --
/// no monotonic trend, so the cache's own share is inside the variance of everything else
/// the walk allocates. The earlier estimate of 0.8 MB per segment was computed from entry
/// size at the old capacity; 3 MB is the same arithmetic at this one, and remains an
/// estimate rather than a measurement.
///
/// **Invalidation does not get more expensive**, which is structural rather than lucky.
/// `invalidate_verified` is a `BTreeMap` range over `[start - MAX_VERIFIED_SPAN, start + len)`
/// -- a bounded *key window*, so its cost is `O( log n )` descent plus the entries actually
/// overlapping, and the overlap count does not depend on capacity. Quadrupling `N` adds two
/// levels of tree. Measured at 80-106 ns per call with no trend, 1.6-2.2 ms across 10 000
/// scattered writes and a checkpoint, against a write phase of ~1.15 s.
///
/// And in steady state it drops **nothing at all**: every one of those runs reported zero
/// entries removed, because I2 makes a published extent immutable, so a modified chunk is
/// written to a *new* cell and the lookup lands on an address no reader has cached. The
/// cache is invalidated by reuse of an address, which happens on reclamation rather than on
/// write.
const VERIFIED_GENERATION: usize = 65_536;

/// Independent locks over the verification and pin caches, striped by cell.
///
/// **Sharded, not converted, and the distinction is measured.** Read-locking these caches
/// was tried on 2026-10-06 and was *slower* -- 0.38x to 0.30x at twenty threads and 15%
/// worse single-threaded -- because an `RwLock` does not reduce contenders: twenty threads
/// still bounce one lock's state between caches and its read side costs more to acquire.
/// The backlog entry had already said so about the store lock: "what pays is fewer
/// contenders per lock, not a smaller lock." Striping is what reduces contenders.
const CACHE_SHARDS: usize = 64;

/// Entries per generation **per shard**, so the aggregate capacity is unchanged.
///
/// [`VERIFIED_GENERATION`] was raised to 65 536 on 2026-10-05 against a measured working
/// set and its comment says not to raise it again on that evidence. Striping must
/// therefore divide it rather than multiply it: 64 shards of 1 024 hold the same 65 536 a
/// generation, and the cache still holds at most twice that.
const VERIFIED_GENERATION_PER_SHARD: usize = VERIFIED_GENERATION / CACHE_SHARDS;

/// Which shard owns `cell`.
///
/// A multiplicative hash rather than low bits, because cells are slab-aligned and spaced
/// by their size class: masking low bits would put a whole class -- and therefore a whole
/// scan -- in one shard, which is the contention this exists to spread.
fn cache_shard_of(cell: u64) -> usize {
    (cell.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 58) as usize
}

const _: () = assert!(
    CACHE_SHARDS == 64,
    "cache_shard_of shifts by 58 for 64 shards"
);
const _: () = assert!(VERIFIED_GENERATION_PER_SHARD > 0);

impl VerifiedCache {
    fn is_verified(&mut self, cell: u64, len: usize) -> bool {
        if self.young.get(&cell).is_some_and(|&l| l as usize == len) {
            return true;
        }
        // A hit in the older generation is promoted, which is what lets the hot
        // set survive a rotation without any per-entry bookkeeping.
        if self.old.get(&cell).is_some_and(|&l| l as usize == len) {
            self.old.remove(&cell);
            self.insert(cell, len as u32);
            return true;
        }
        false
    }

    fn insert(&mut self, cell: u64, len: u32) {
        self.young.insert(cell, len);
        if self.young.len() >= VERIFIED_GENERATION_PER_SHARD {
            self.old = std::mem::take(&mut self.young);
        }
    }

    fn len(&self) -> usize {
        self.young.len() + self.old.len()
    }
}

/// The widest region [`SegmentedMmap::verify_once`] will ever be asked about.
///
/// Bounds the backward scan in invalidation: an entry starting more than this
/// far below a write cannot reach it. It is the widest entry in the size-class
/// ladder, which covers every family — an extent payload is at most a slot, a
/// packed page is a class of its own, and an index node is allocated through the
/// same ladder.
///
/// **This is what makes a packed page's size a write-path cost, not just a read-path
/// one.** Widening the largest page widens this scan for every write, and a region
/// *larger* than this is not cached at all ( see the length test in `verify_once` ),
/// so an oversized page would re-checksum on every read rather than once. It was 8256
/// while every slot carried its own trailer, went to 65 600 for a large packed page on
/// 2026-09-30, and came back to 8192 the same day once out-of-line trailers made that
/// class unnecessary. **The round trip is the lesson**: the wide version widened a scan
/// that runs on every write in the shard, eightfold, to buy an adjacency that a *narrower*
/// slot delivers for nothing.
const MAX_VERIFIED_SPAN: u64 = 8192;

// Against the **maximum** of the ladder, not its last entry. The assertion here read
// `CLASS_SIZES[ len - 1 ]`, which was the same thing only while every class ascended;
// packed classes sit outside that order, so a packed class added anywhere but the end
// would have satisfied it while leaving invalidation able to miss an entry.
const _: () = assert!(
    MAX_VERIFIED_SPAN >= crate::store::extent::ladder_max() as u64,
    "MAX_VERIFIED_SPAN must cover the widest size class, or invalidation can miss an entry"
);

impl SegmentedMmap {
    /// Open ( creating if absent ) the shard file.
    pub fn open(path: impl AsRef<Path>) -> std::io::Result<Self> {
        Self::open_with_access(path, true)
    }

    /// Open an **existing** shard file for reading only.
    ///
    /// `create` is deliberately absent: a reader that conjures an empty shard
    /// file has invented a database rather than found one, and every later read
    /// would answer "no such key" instead of failing. The file must exist.
    ///
    /// The mapping is still `MAP_SHARED`, which is what makes a reader see a
    /// writer's committed pages — the page cache is the shared medium. What
    /// read-only buys is that no code path in this process *can* write through
    /// it, which is the guarantee a foreign reader has to offer the writer that
    /// owns the directory.
    pub fn open_read_only(path: impl AsRef<Path>) -> std::io::Result<Self> {
        Self::open_with_access(path, false)
    }

    fn open_with_access(path: impl AsRef<Path>, writable: bool) -> std::io::Result<Self> {
        let path = path.as_ref();
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(writable)
            .create(writable)
            .truncate(false)
            .open(path)?;
        #[cfg(windows)]
        let win = writable.then(|| win::Durability::open(path, &file));
        let this = SegmentedMmap {
            #[cfg(windows)]
            win,
            file,
            segs: Mutex::new(Arc::new(Vec::new())),
            pinned: (0..CACHE_SHARDS)
                .map(|_| Mutex::new(BTreeMap::new()))
                .collect(),
            verified: (0..CACHE_SHARDS)
                .map(|_| Mutex::new(VerifiedCache::default()))
                .collect(),
        };
        this.remap_to_file_len()?;
        Ok(this)
    }

    /// Current file length in bytes.
    pub fn file_len(&self) -> std::io::Result<u64> {
        Ok(self.file.metadata()?.len())
    }

    /// Grow the file to at least `len`, rounded up to a whole segment, and map
    /// the new tail.
    ///
    /// Only ever extends. Existing segments are untouched, so any live `Buffer`
    /// keeps pointing at a valid mapping.
    pub fn grow_to(&self, len: u64) -> std::io::Result<()> {
        let want = len.div_ceil(SEGMENT_SIZE) * SEGMENT_SIZE;
        let have = self.file_len()?;
        if want > have {
            self.file.set_len(want)?;
            #[cfg(windows)]
            if let Some(win) = &self.win {
                win.metadata_changed();
            }
        }
        self.remap_to_file_len()
    }

    /// Map any segments the file has grown to cover. Never unmaps.
    fn remap_to_file_len(&self) -> std::io::Result<()> {
        let file_len = self.file_len()?;
        let mut guard = self.segs.lock().unwrap();
        if (guard.len() as u64) * SEGMENT_SIZE >= file_len {
            return Ok(());
        }
        // Copy-on-write: this clones the list only when a reader is holding the
        // previous snapshot, which is the one case where mutating in place would
        // be wrong anyway.
        let segs = Arc::make_mut(&mut *guard);
        while (segs.len() as u64) * SEGMENT_SIZE < file_len {
            let base = segs.len() as u64 * SEGMENT_SIZE;
            let len = SEGMENT_SIZE.min(file_len - base) as usize;
            // SAFETY: mapping a file read-only. The usual mmap caveat applies —
            // external truncation of this file would make later access raise
            // SIGBUS — which is why I6 forbids ever shrinking it, and why the
            // docs restrict deployment to local filesystems.
            let map = unsafe {
                memmap2::MmapOptions::new()
                    .offset(base)
                    .len(len)
                    .map(&self.file)?
            };
            segs.push(Arc::new(MmapSegment { map, base }));
        }
        Ok(())
    }

    /// Number of mapped segments. Test scaffolding — the growth and
    /// no-remap properties are what it exists to assert.
    #[cfg(test)]
    pub fn segment_count(&self) -> usize {
        self.segs.lock().unwrap().len()
    }

    fn segment_for(&self, cell: u64, len: usize) -> Result<Arc<MmapSegment>> {
        let segs = self.segs.lock().unwrap();
        segment_for_in(&segs, cell, len)
    }

    /// A snapshot of the segment list, for a reader that cannot take the lock.
    ///
    /// **This is what removes the last per-read lock from the chunk path.** `segment_for`
    /// takes `segs` on every `buffer_at`, and an ablation on 2026-10-06 measured that one
    /// mutex at **2.7x** of twenty-thread throughput ( 1 223 -> 3 321 Kr/s ) -- more than
    /// the published reader and the striping of the other two caches put together.
    ///
    /// Safe to hold because the list is append-only and an `Arc<MmapSegment>` keeps its
    /// mapping alive independently of it: growth pushes, so a held snapshot stops covering
    /// newly added cells but never dangles and never has an entry change meaning. A plan
    /// names only cells that existed when it was built, and the reader slot pins them, so
    /// a snapshot taken at open covers everything that plan will ask for -- the same
    /// argument the class map in `PublishedChunks` already rests on.
    ///
    /// An `Arc` clone, not a copy. It was a copy for one day, and that made one stream
    /// open cost two `Vec` allocations: a reader with one stream a lane paid `O( lanes )`
    /// for a view every lane shares, which a consumer's allocation guard caught on
    /// 2026-10-07.
    pub(crate) fn published_segments(&self) -> Arc<Vec<Arc<MmapSegment>>> {
        Arc::clone(&self.segs.lock().unwrap())
    }

    /// [`Self::buffer_at`], against a pre-resolved segment list when one is supplied.
    pub(crate) fn buffer_at_in(
        &self,
        segs: Option<&[Arc<MmapSegment>]>,
        cell: u64,
        len: usize,
    ) -> Result<Buffer> {
        match segs {
            Some(segs) => self.buffer_from(segment_for_in(segs, cell, len)?, cell, len),
            None => self.buffer_at(cell, len),
        }
    }

    /// [`Self::read_at`], against a pre-resolved segment list when one is supplied.
    pub(crate) fn read_at_in(
        &self,
        segs: Option<&[Arc<MmapSegment>]>,
        cell: u64,
        len: usize,
    ) -> Result<Vec<u8>> {
        let seg = match segs {
            Some(segs) => segment_for_in(segs, cell, len)?,
            None => self.segment_for(cell, len)?,
        };
        let off = (cell - seg.base()) as usize;
        Ok(seg.as_slice()[off..off + len].to_vec())
    }
}

/// The segment covering `[cell, cell + len)`, from a list rather than from the lock.
///
/// One copy of this lookup, called both under `segs` and from a published snapshot: two
/// implementations drifting would let a reader address bytes outside the mapping it
/// checked.
fn segment_for_in(segs: &[Arc<MmapSegment>], cell: u64, len: usize) -> Result<Arc<MmapSegment>> {
    let idx = (cell / SEGMENT_SIZE) as usize;
    let seg = segs.get(idx).ok_or(CodecError::OutOfBounds {
        off: cell as usize,
        len,
        buf_len: segs.len() * SEGMENT_SIZE as usize,
    })?;
    if !seg.covers(cell, len) {
        // Only possible if an extent straddles a segment boundary, which the
        // SEGMENT_SIZE % SLAB_SIZE assertion is meant to make impossible.
        return Err(CodecError::Invariant("extent straddles a segment boundary"));
    }
    Ok(seg.clone())
}

impl SegmentedMmap {
    /// A zero-copy [`Buffer`] over `[cell, cell + len)`.
    ///
    /// The returned buffer keeps the underlying mapping alive independently of
    /// this `SegmentedMmap` and of any snapshot.
    pub fn buffer_at(&self, cell: u64, len: usize) -> Result<Buffer> {
        self.buffer_from(self.segment_for(cell, len)?, cell, len)
    }

    /// [`Self::buffer_at`] with the segment already resolved.
    ///
    /// Split so a published reader can supply the segment from its own snapshot and take
    /// no lock at all; everything below the lookup is unchanged and shared by both.
    fn buffer_from(&self, seg: Arc<MmapSegment>, cell: u64, len: usize) -> Result<Buffer> {
        let off = (cell - seg.base()) as usize;
        let ptr = seg.as_slice()[off..off + len].as_ptr();
        // One guard per cell, shared by every live Buffer over it, so that a
        // `Weak` to it answers "is this cell still being read?".
        let guard = {
            // One shard, chosen by cell, for the same reason as the verification cache:
            // `buffer_at` runs once per chunk read, so an unstriped lock here serializes
            // concurrent readers of one key however cheap its critical section is.
            let mut pinned = self.pinned[cache_shard_of(cell)].lock().unwrap();
            match pinned.get(&cell).and_then(Weak::upgrade) {
                Some(g) => g,
                None => {
                    let g = Arc::new(ExtentGuard { seg: seg.clone() });
                    pinned.insert(cell, Arc::downgrade(&g));
                    g
                }
            }
        };

        let nn = NonNull::new(ptr as *mut u8).ok_or(CodecError::Invariant("null mapping"))?;
        // SAFETY:
        // - `ptr` points `off` bytes into `seg`'s mapping and `seg.covers(cell,
        //   len)` was checked above, so `[ptr, ptr + len)` lies entirely within
        //   that mapping.
        // - `guard` holds an `Arc<MmapSegment>` for that same mapping, and
        //   `Buffer` keeps the allocation owner alive for its own lifetime, so
        //   the pointer cannot dangle however far the `Buffer` travels.
        // - The region is immutable: the mapping is PROT_READ, and I2 forbids
        //   rewriting a published extent, so no `&mut` to these bytes exists.
        // - `MmapSegment` is `Send + Sync`, so the `Allocation` bound holds.
        Ok(unsafe { Buffer::from_custom_allocation(nn, len, guard) })
    }

    /// Is any cell in `[start, start + len)` still being read?
    ///
    /// **Reclamation condition 3.** A `Buffer` is `'static`, so it can outlive
    /// every structure that produced it — a `RecordBatch` handed to a query
    /// engine is the ordinary case — and the version watermark cannot see that.
    /// Freeing a slot while this returns true is precisely the bug
    /// `tests/zero_copy_mvcc.rs` exists to catch.
    ///
    /// The range form matters: a packed page is freed at its base cell, but the
    /// `Buffer`s into it point at payload offsets scattered through the page, so
    /// an exact-match lookup would report a busy page as free.
    pub fn any_pinned_in(&self, start: u64, len: u64) -> bool {
        // **Every shard.** `cache_shard_of` hashes, so a cell range is spread across all
        // of them and none can be ruled out -- the same consequence striping has for
        // `invalidate_verified`, and paid on the same path: reclamation, not reads.
        let hi = start.saturating_add(len);
        self.pinned.iter().any(|shard| {
            let mut pinned = shard.lock().unwrap();
            // Dropping a Buffer cannot remove its own entry, so dead weaks
            // accumulate. Sweeping here keeps the map proportional to live readers
            // rather than to reads ever performed.
            pinned.retain(|_, w| w.strong_count() > 0);
            pinned.range(start..hi).next().is_some()
        })
    }

    /// How many cells are currently pinned. Diagnostics and tests.
    pub fn pinned_count(&self) -> usize {
        self.pinned
            .iter()
            .map(|shard| {
                let mut pinned = shard.lock().unwrap();
                pinned.retain(|_, w| w.strong_count() > 0);
                pinned.len()
            })
            .sum()
    }

    /// Read a range by copying, for callers that cannot accept the aliasing
    /// contract or that hit a misaligned extent.
    pub fn read_at(&self, cell: u64, len: usize) -> Result<Vec<u8>> {
        let seg = self.segment_for(cell, len)?;
        let off = (cell - seg.base()) as usize;
        Ok(seg.as_slice()[off..off + len].to_vec())
    }

    /// Recompute a stored checksum over `[cell, cell + len)`, at most once per
    /// faulted region.
    ///
    /// # Why this is a cache and not just a check
    ///
    /// The stored CRCs were written and never recomputed by a read. Doing it per
    /// read would charge every point lookup an `O( payload )` pass; doing it once
    /// per region and remembering costs that pass the first time a region is
    /// touched and nothing afterwards. Under I2 a published extent is immutable,
    /// so "has not changed since it verified" is a property the store already
    /// guarantees rather than one this has to police.
    ///
    /// # The caller supplies the verification, and that is the whole design
    ///
    /// This module cannot decide what covers what. It is handed a payload length
    /// for an extent and a node size for an index node and **cannot tell them
    /// apart**, and an extent's CRC lives in a trailer *outside* the range being
    /// read. So the region is the cache key and the caller owns the meaning:
    /// `db/store.rs` knows which family it is reading and passes the check.
    ///
    /// `verify` runs **outside** the lock. Holding a mutex across a CRC pass over
    /// up to 8 KiB would serialise every reader behind the first one to touch a
    /// cold region; the cost of the race is that two threads may verify the same
    /// region concurrently and agree, which is idempotent.
    pub fn verify_once(
        &self,
        cell: u64,
        len: usize,
        verify: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        // One shard, chosen by cell. `KeyStream::next_chunk` calls this once per chunk,
        // and with the outer `Mutex<ShardStore>` gone this is the bottleneck that held
        // 20-thread scaling at 0.38x. Striping spreads it over `CACHE_SHARDS` locks
        // rather than making one lock cheaper, which measurement showed does not work.
        let shard = &self.verified[cache_shard_of(cell)];
        if shard.lock().unwrap().is_verified(cell, len) {
            return Ok(());
        }
        verify()?;
        // A region wider than the scan bound could never be invalidated, so it
        // must not be cached. Nothing produces one today -- the assertion on
        // `MAX_VERIFIED_SPAN` pins that against the ladder -- and a silent
        // stale entry is exactly what this cache exists to prevent.
        if len as u64 <= MAX_VERIFIED_SPAN {
            shard.lock().unwrap().insert(cell, len as u32);
        }
        Ok(())
    }

    /// How many regions are currently remembered as verified. Tests.
    #[cfg(test)]
    pub fn verified_count(&self) -> usize {
        self.verified.iter().map(|s| s.lock().unwrap().len()).sum()
    }

    /// Forget every verified region intersecting `[start, start + len)`.
    fn invalidate_verified(&self, start: u64, len: u64) {
        // **Every shard.** `cache_shard_of` hashes, so a contiguous key range is spread
        // across all of them and no subset can be ruled out. Invalidation therefore costs
        // `CACHE_SHARDS` bounded scans instead of one -- paid on the write path only,
        // which is the trade striping is for.
        for v in &self.verified {
            Self::invalidate_verified_shard(v, start, len);
        }
    }

    fn invalidate_verified_shard(shard: &Mutex<VerifiedCache>, start: u64, len: u64) {
        let mut v = shard.lock().unwrap();
        if v.len() == 0 {
            return;
        }
        let hi = start.saturating_add(len);
        // An entry beginning more than `MAX_VERIFIED_SPAN` below the write
        // cannot reach into it, which is what bounds this scan.
        let lo = start.saturating_sub(MAX_VERIFIED_SPAN);
        // Both generations: an entry surviving in `old` is just as stale as one
        // in `young`, and invalidation is the half of this cache that must stay
        // exact.
        let VerifiedCache { young, old } = &mut *v;
        for gen in [young, old] {
            let doomed: Vec<u64> = gen
                .range(lo..hi)
                .filter(|(&s, &l)| s + l as u64 > start)
                .map(|(&s, _)| s)
                .collect();
            for k in doomed {
                gen.remove(&k);
            }
        }
    }

    /// Return `[cell, cell + len)` to the filesystem, leaving the file's
    /// apparent size alone.
    ///
    /// # Why punching and not truncating
    ///
    /// Truncating under a live mapping is **SIGBUS**, uncatchable as a `Result`,
    /// and invariant I6 exists to prevent it. `FALLOC_FL_PUNCH_HOLE` with
    /// `FALLOC_FL_KEEP_SIZE` deallocates blocks without moving the end of the
    /// file, so every mapped address stays mapped and no fault is possible.
    ///
    /// # What a reader sees
    ///
    /// A punched range reads back as **zeroes**, through the mapping and through
    /// `pread` alike. That is the fail-safe direction: a caller that punched a
    /// range something still referenced would get a checksum failure on the next
    /// read rather than plausible stale bytes. It is not a licence to be careless
    /// -- the caller owes the same guarantee `write_at` documents, that the range
    /// is unreachable from any published snapshot -- but the consequence of
    /// breaking it is a refusal rather than a wrong answer.
    ///
    /// # Not an error to ignore, and not one to fail a checkpoint over
    ///
    /// Filesystems that do not implement punching return `EOPNOTSUPP`, and a
    /// short or refused punch loses nothing but space. Callers therefore treat
    /// the result as advisory. Returning `io::Result` rather than swallowing it
    /// here keeps that decision at the call site, where the tracing lives.
    pub fn punch(&self, cell: u64, len: u64) -> std::io::Result<()> {
        if len == 0 {
            return Ok(());
        }
        #[cfg(target_os = "linux")]
        {
            use std::os::fd::AsRawFd;
            // SAFETY: `fallocate` takes a borrowed descriptor and two integers
            // and writes no memory. `self.file` outlives the call, and the mode
            // keeps the file length so no mapped page is withdrawn.
            let rc = unsafe {
                fallocate(
                    self.file.as_raw_fd(),
                    FALLOC_FL_KEEP_SIZE | FALLOC_FL_PUNCH_HOLE,
                    cell as i64,
                    len as i64,
                )
            };
            if rc != 0 {
                return Err(std::io::Error::last_os_error());
            }
            // **The same reason `write_at` invalidates, and the same ordering.**
            // A punched range reads as zeroes, so any cached verdict that its
            // checksum was good is now false. Afterwards, not before: doing it
            // first leaves a window where a reader re-verifies the old bytes and
            // caches a verdict the punch then falsifies.
            self.invalidate_verified(cell, len);
            Ok(())
        }
        #[cfg(not(target_os = "linux"))]
        {
            // No portable equivalent. Not an error: the caller is returning
            // space it no longer needs, and failing to do so costs only space.
            let _ = (cell, len);
            Ok(())
        }
    }

    /// Write bytes at `cell` through the write descriptor.
    ///
    /// Never writes through the mapping. Callers must only target space not
    /// reachable from any published snapshot — I2 is a contract this function
    /// cannot enforce.
    pub fn write_at(&self, cell: u64, data: &[u8]) -> std::io::Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileExt;
            let r = self.file.write_all_at(data, cell);
            // **After the write, not before.** Invalidating first leaves a
            // window in which a concurrent reader verifies the *old* bytes and
            // caches that verdict, which the write then falsifies -- a stale
            // entry that survives, the one outcome this cache must never
            // produce. Invalidating afterwards can only discard a verdict that
            // is still true, which costs one re-verification.
            self.invalidate_verified(cell, data.len() as u64);
            r
        }
        #[cfg(windows)]
        {
            let r = match &self.win {
                Some(win) => win.write(&self.file, cell, data),
                None => win::write_all(&self.file, data, cell),
            };
            // After the write, for the reason the Unix arm gives.
            self.invalidate_verified(cell, data.len() as u64);
            r
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = (cell, data);
            Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "the page store needs a unix or windows target",
            ))
        }
    }

    /// Make every write that returned before this call durable.
    ///
    /// On Windows this is the range flush the module header describes, or a
    /// full flush when metadata changed; elsewhere it is `fdatasync`.
    pub fn sync(&self) -> std::io::Result<()> {
        #[cfg(windows)]
        if let Some(win) = &self.win {
            return win.sync(&self.file, &self.published_segments());
        }
        self.file.sync_data()
    }
}

/// The Windows durability path. The module header's "Durability on Windows"
/// is the design; this is its bookkeeping.
#[cfg(windows)]
mod win {
    use std::fs::{File, OpenOptions};
    use std::os::windows::fs::FileExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    use super::{MmapSegment, SEGMENT_SIZE};

    /// How far a write past the valid data length pads it ahead.
    ///
    /// Each crossing costs one full flush and a synchronous NTFS zero-fill of
    /// the gap it pads over, measured at about 0.35 ms per MiB. 8 MiB is four
    /// slabs: a growing shard pays a full flush about once per 8 MiB instead of
    /// once per checkpoint, and a zero-fill of a few milliseconds each time.
    pub(super) const VDL_STEP: u64 = 8 << 20;

    /// The padding write: one whole page. A single zero byte past the valid
    /// data length was measured not to move it; a whole page of zeroes did.
    const PAD: u64 = 4096;

    /// `FSCTL_QUERY_FILE_REGIONS` and its `FILE_REGION_USAGE_VALID_CACHED_DATA`.
    const FSCTL_QUERY_FILE_REGIONS: u32 = 0x0009_0284;
    const FILE_REGION_USAGE_VALID_CACHED_DATA: u32 = 1;

    pub(super) fn write_all(file: &File, data: &[u8], off: u64) -> std::io::Result<()> {
        let mut done = 0;
        while done < data.len() {
            let n = file.seek_write(&data[done..], off + done as u64)?;
            if n == 0 {
                return Err(std::io::ErrorKind::WriteZero.into());
            }
            done += n;
        }
        Ok(())
    }

    pub(super) struct Durability {
        /// The never-mapped file whose flush flushes the drive. `None` if it
        /// could not be created, and then every sync is a full one.
        sentinel: Option<File>,
        /// The highest offset any write has reached, and the floor below which
        /// padding may not go. At open it is the queried valid data length,
        /// above which the file reads as zeroes; `u64::MAX`, which disables
        /// padding, if that query failed. The lock also serializes every write
        /// that does not take the fast path, so padding never lands under a
        /// write in flight.
        written_hi: Mutex<u64>,
        /// A valid data length queried before a full flush that completed. A
        /// write ending at or below it changes no metadata.
        durable_vdl: AtomicU64,
        /// Set by a write past `durable_vdl` and by growth; the next sync is a
        /// full one. Starts set, so the first sync makes the length durable.
        meta_dirty: AtomicBool,
        /// `( start, len )` written since the last sync, coalesced when
        /// adjacent.
        pending: Mutex<Vec<(u64, u64)>>,
        #[cfg(test)]
        pub(super) full_flushes: AtomicU64,
        #[cfg(test)]
        pub(super) range_flushes: AtomicU64,
    }

    impl Durability {
        pub(super) fn open(path: &Path, file: &File) -> Self {
            let written_hi = match file.metadata() {
                Ok(m) => valid_data_length(file, m.len()).unwrap_or(u64::MAX),
                Err(_) => u64::MAX,
            };
            let mut sentinel = path.as_os_str().to_owned();
            sentinel.push(".flush");
            let sentinel = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(sentinel)
                .ok();
            Durability {
                sentinel,
                written_hi: Mutex::new(written_hi),
                durable_vdl: AtomicU64::new(0),
                meta_dirty: AtomicBool::new(true),
                pending: Mutex::new(Vec::new()),
                #[cfg(test)]
                full_flushes: AtomicU64::new(0),
                #[cfg(test)]
                range_flushes: AtomicU64::new(0),
            }
        }

        pub(super) fn metadata_changed(&self) {
            self.meta_dirty.store(true, Ordering::Release);
        }

        #[cfg(test)]
        pub(super) fn durable_vdl(&self) -> u64 {
            self.durable_vdl.load(Ordering::Acquire)
        }

        fn record(&self, start: u64, len: u64) {
            let mut pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
            match pending.last_mut() {
                Some((s, l)) if *s + *l == start => *l += len,
                _ => pending.push((start, len)),
            }
        }

        pub(super) fn write(&self, file: &File, cell: u64, data: &[u8]) -> std::io::Result<()> {
            let end = cell + data.len() as u64;
            if end <= self.durable_vdl.load(Ordering::Acquire) {
                let r = write_all(file, data, cell);
                // Recorded after the write, never before: a sync that took the
                // range first would flush nothing and drop it.
                self.record(cell, data.len() as u64);
                return r;
            }
            let mut hi = self.written_hi.lock().unwrap_or_else(|e| e.into_inner());
            let r = write_all(file, data, cell);
            // Set after the write, failed or not: a sync between a store made
            // before it and the write's completion would clear it and flush too
            // early, leaving the length the write moved unflushed.
            self.meta_dirty.store(true, Ordering::Release);
            self.record(cell, data.len() as u64);
            *hi = (*hi).max(end);
            r?;
            self.pad(file, &mut hi, end);
            Ok(())
        }

        /// Move the valid data length ahead to the next `VDL_STEP` boundary,
        /// when there is room above every byte ever written.
        fn pad(&self, file: &File, hi: &mut u64, end: u64) {
            let Ok(len) = file.metadata().map(|m| m.len()) else {
                return;
            };
            let target = end.next_multiple_of(VDL_STEP).min(len);
            let target = target - target % PAD;
            let Some(floor) = hi.checked_add(PAD) else {
                return;
            };
            if target < floor {
                return;
            }
            if write_all(file, &[0u8; PAD as usize], target - PAD).is_ok() {
                *hi = target;
                self.record(target - PAD, PAD);
            }
        }

        pub(super) fn sync(
            &self,
            file: &File,
            segs: &Arc<Vec<Arc<MmapSegment>>>,
        ) -> std::io::Result<()> {
            let ranges =
                std::mem::take(&mut *self.pending.lock().unwrap_or_else(|e| e.into_inner()));
            let dirty = self.meta_dirty.swap(false, Ordering::AcqRel);
            let r = if dirty {
                self.full(file)
            } else if ranges.is_empty() {
                Ok(())
            } else {
                self.ranged(file, segs, &ranges)
            };
            if r.is_err() {
                // The ranges taken above are gone; a full flush covers them.
                self.meta_dirty.store(true, Ordering::Release);
            }
            r
        }

        fn full(&self, file: &File) -> std::io::Result<()> {
            // Queried **before** the flush, so whatever it reports is covered by
            // the flush that follows. A write racing the flush is past this
            // value and has set `meta_dirty` again.
            let vdl = file
                .metadata()
                .and_then(|m| valid_data_length(file, m.len()));
            file.sync_data()?;
            if let Ok(vdl) = vdl {
                self.durable_vdl.fetch_max(vdl, Ordering::AcqRel);
            }
            #[cfg(test)]
            self.full_flushes.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }

        fn ranged(
            &self,
            file: &File,
            segs: &[Arc<MmapSegment>],
            ranges: &[(u64, u64)],
        ) -> std::io::Result<()> {
            let Some(sentinel) = &self.sentinel else {
                return self.full(file);
            };
            for &(start, len) in ranges {
                let end = start + len;
                let mut at = start;
                while at < end {
                    let Some(seg) = segs
                        .get((at / SEGMENT_SIZE) as usize)
                        .filter(|seg| seg.covers(at, 1))
                    else {
                        // Not mapped here: nothing to flush a range through.
                        return self.full(file);
                    };
                    let seg_end = seg.base() + seg.as_slice().len() as u64;
                    let off = (at - seg.base()) as usize;
                    let n = (end.min(seg_end) - at) as usize;
                    flush_view(&seg.as_slice()[off..off + n])?;
                    at += n as u64;
                }
            }
            // Dirtied first, so NTFS has something to flush and certainly sends
            // the drive its cache flush.
            write_all(sentinel, &[0], 0)?;
            sentinel.sync_data()?;
            #[cfg(test)]
            self.range_flushes.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
    }

    /// Write the dirty pages under `bytes` to the drive and wait for them.
    fn flush_view(bytes: &[u8]) -> std::io::Result<()> {
        // SAFETY: `bytes` borrows a live mapping (the caller holds its
        // `Arc<MmapSegment>`), so the whole range is mapped for the duration of
        // the call. `FlushViewOfFile` writes no memory in this process: it asks
        // the memory manager to write that range's dirty pages to the file.
        if unsafe { FlushViewOfFile(bytes.as_ptr().cast(), bytes.len()) } != 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    }

    /// The file's valid data length, from `FSCTL_QUERY_FILE_REGIONS`.
    ///
    /// For a file that is not sparse the valid data is a prefix, so the answer
    /// is a valid region at offset 0, or an invalid one meaning 0. Anything
    /// else is reported as an error, and the caller takes the conservative
    /// branch.
    pub(super) fn valid_data_length(file: &File, len: u64) -> std::io::Result<u64> {
        if len == 0 {
            // The FSCTL refuses a zero-length range with `ERROR_INVALID_PARAMETER`.
            return Ok(0);
        }
        #[repr(C)]
        struct Input {
            offset: i64,
            length: i64,
            usage: u32,
            reserved: u32,
        }
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct Region {
            offset: i64,
            length: i64,
            usage: u32,
            reserved: u32,
        }
        #[repr(C)]
        struct Output {
            flags: u32,
            total: u32,
            count: u32,
            reserved: u32,
            regions: [Region; 4],
        }
        let input = Input {
            offset: 0,
            length: len as i64,
            usage: FILE_REGION_USAGE_VALID_CACHED_DATA,
            reserved: 0,
        };
        let empty = Region {
            offset: 0,
            length: 0,
            usage: 0,
            reserved: 0,
        };
        let mut out = Output {
            flags: 0,
            total: 0,
            count: 0,
            reserved: 0,
            regions: [empty; 4],
        };
        let mut returned = 0u32;
        // SAFETY: both buffers are locals sized by their own types, alive and
        // not otherwise borrowed across the call, which is synchronous (no
        // `OVERLAPPED`). The handle is `file`'s, which outlives the call.
        let ok = unsafe {
            DeviceIoControl(
                file.as_raw_handle(),
                FSCTL_QUERY_FILE_REGIONS,
                (&input as *const Input).cast(),
                std::mem::size_of::<Input>() as u32,
                (&mut out as *mut Output).cast(),
                std::mem::size_of::<Output>() as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let regions = &out.regions[..(out.count as usize).min(out.regions.len())];
        let unexpected = || std::io::Error::other("unexpected valid-data regions");
        let first = regions.first().ok_or_else(unexpected)?;
        if first.offset != 0 || first.length < 0 {
            return Err(unexpected());
        }
        if first.usage & FILE_REGION_USAGE_VALID_CACHED_DATA == 0 {
            return Ok(0);
        }
        if regions[1..]
            .iter()
            .any(|r| r.usage & FILE_REGION_USAGE_VALID_CACHED_DATA != 0)
        {
            return Err(unexpected());
        }
        Ok(first.length as u64)
    }

    // Declared here rather than taking a `windows-sys` dependency: `yesno-core`
    // promises five direct dependencies (`db/readers.rs` gives the history).
    #[link(name = "kernel32")]
    extern "system" {
        fn FlushViewOfFile(base: *const core::ffi::c_void, len: usize) -> i32;
        fn DeviceIoControl(
            device: *mut core::ffi::c_void,
            code: u32,
            input: *const core::ffi::c_void,
            input_len: u32,
            output: *mut core::ffi::c_void,
            output_len: u32,
            returned: *mut u32,
            overlapped: *mut core::ffi::c_void,
        ) -> i32;
    }
}

// `check_alignment<T>( &Buffer ) -> Result<()>` lived here and was deleted on
// 2026-08-26. It had no caller outside its own two tests, and its premise was
// wrong as well as unwired: it existed "so that a corrupt or foreign file
// produces an `Err` rather than the panic `ScalarBuffer::new` would raise", but
// production does not error on a misaligned payload — `container::codec::decode`
// **copies** ( `None => decode( kind, &buf.as_slice()[..], card )` ), which is a
// better outcome than either. The alignment decision is made at the two places
// that actually reinterpret bytes: `U16Store::try_shared_from_bytes` returns
// `None`, and `BitStore` is alignment-agnostic with a copying fallback in
// `words()`. A third implementation, reachable from nothing, could only drift.
//
// Do not reintroduce it to "encode alignment in the API" ( plan risk 4 ).
// That risk is about the *allocator* silently producing 8-byte-aligned bitmap
// slots; what guards it is `slot_offsets_yield_64_byte_aligned_buffers` below,
// which checks the ladder's promise against a real mapping, plus
// `validate_ladder`. Deleting this also removed one of the six R1 baseline
// violations, since it took an `arrow_buffer::Buffer` in a public signature.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{SLAB_META, SLAB_SIZE};

    fn tmp(name: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("yesno-seg-test-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_file(&p);
        p
    }

    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
            // The Windows durability path's companion file.
            let mut flush = self.0.as_os_str().to_owned();
            flush.push(".flush");
            let _ = std::fs::remove_file(flush);
        }
    }

    #[cfg(windows)]
    fn win_counts(m: &SegmentedMmap) -> (u64, u64) {
        use std::sync::atomic::Ordering;
        let w = m
            .win
            .as_ref()
            .expect("a writable open has the durability path");
        (
            w.full_flushes.load(Ordering::Relaxed),
            w.range_flushes.load(Ordering::Relaxed),
        )
    }

    /// The range path is taken exactly when no metadata changed: after the
    /// first full flush makes the valid data length durable, a write below it
    /// syncs by range, and a write past it, or growth, forces a full flush.
    #[cfg(windows)]
    #[test]
    fn windows_sync_flushes_ranges_only_below_the_durable_valid_length() {
        let path = tmp("win-range");
        let _c = Cleanup(path.clone());
        let m = SegmentedMmap::open(&path).unwrap();
        m.grow_to(SLAB_SIZE).unwrap();

        // Fresh: metadata is dirty, so the first sync is full, and the write
        // padded the valid data length out to the first `VDL_STEP` boundary.
        m.write_at(SLAB_META, &[1u8; 4096]).unwrap();
        m.sync().unwrap();
        assert_eq!(win_counts(&m), (1, 0));
        let durable = m.win.as_ref().unwrap().durable_vdl();
        assert_eq!(
            durable,
            win::VDL_STEP,
            "the padding did not move the valid data length"
        );

        // Below it: the range path, repeatedly.
        for i in 0..3u8 {
            m.write_at(SLAB_META + 8192, &[i; 4096]).unwrap();
            m.sync().unwrap();
        }
        assert_eq!(win_counts(&m), (1, 3));

        // Nothing written: nothing flushed.
        m.sync().unwrap();
        assert_eq!(win_counts(&m), (1, 3));

        // Past it: full again.
        m.write_at(durable + 4096, &[9u8; 4096]).unwrap();
        m.sync().unwrap();
        assert_eq!(win_counts(&m), (2, 3));

        // Growth is a metadata change even with nothing written.
        m.grow_to(SEGMENT_SIZE + SLAB_SIZE).unwrap();
        m.sync().unwrap();
        assert_eq!(win_counts(&m), (3, 3));

        // And everything written reads back.
        assert_eq!(m.read_at(SLAB_META, 4096).unwrap(), vec![1u8; 4096]);
        assert_eq!(m.read_at(SLAB_META + 8192, 4096).unwrap(), vec![2u8; 4096]);
        assert_eq!(m.read_at(durable + 4096, 4096).unwrap(), vec![9u8; 4096]);
    }

    /// The padding floor at open is the **queried** valid data length, not an
    /// assumed one. Live bytes in the page just below a `VDL_STEP` boundary are
    /// exactly where a low write after a reopen would pad if the floor were
    /// taken as zero; they must survive it. Verified by sabotage: with the floor
    /// at open forced to 0, this test fails and the property below did not.
    #[cfg(windows)]
    #[test]
    fn windows_a_reopen_pads_only_above_what_is_on_disk() {
        let path = tmp("win-reopen");
        let _c = Cleanup(path.clone());
        let step = win::VDL_STEP;
        {
            let m = SegmentedMmap::open(&path).unwrap();
            m.grow_to(SLAB_SIZE).unwrap();
            // Ends exactly on the boundary, so it pads nothing itself.
            m.write_at(step - 4096, &[5u8; 4096]).unwrap();
            m.sync().unwrap();
        }
        let file = std::fs::File::open(&path).unwrap();
        let len = file.metadata().unwrap().len();
        assert_eq!(win::valid_data_length(&file, len).unwrap(), step);

        let m = SegmentedMmap::open(&path).unwrap();
        // Below everything on disk, and past `durable_vdl`, which a fresh open
        // starts at 0: this write takes the padding branch.
        m.write_at(SLAB_META, &[6u8; 100]).unwrap();
        m.sync().unwrap();
        assert_eq!(
            m.read_at(step - 4096, 4096).unwrap(),
            vec![5u8; 4096],
            "padding landed on bytes written before the reopen"
        );
        assert_eq!(m.read_at(SLAB_META, 100).unwrap(), vec![6u8; 100]);

        // A write just above the old valid length pads to the next boundary.
        m.write_at(step + 100, &[7u8; 10]).unwrap();
        m.sync().unwrap();
        assert_eq!(win::valid_data_length(&file, len).unwrap(), 2 * step);
        assert_eq!(m.read_at(step + 100, 10).unwrap(), vec![7u8; 10]);
    }

    #[cfg(windows)]
    mod windows_padding {
        use super::*;
        use proptest::prelude::*;

        #[derive(Debug, Clone)]
        enum Op {
            /// Write `len` copies of `byte` at `at`. A zero `byte` is the case
            /// that does not move the valid data length.
            Write {
                at: u64,
                len: usize,
                byte: u8,
            },
            Sync,
            Reopen,
        }

        /// Four `VDL_STEP`s, so writes land below, across and above padding.
        const SPAN: u64 = 4 * win::VDL_STEP;

        /// Uniform offsets, or writes ending just below a `VDL_STEP` boundary:
        /// the page padding targets. Uniform offsets alone almost never put live
        /// data there, and a sabotaged floor went unnoticed until this bias.
        fn at_and_len() -> impl Strategy<Value = (u64, usize)> {
            prop_oneof![
                (0..SPAN - 8192, 1usize..8192),
                (1..=3u64, 1usize..4096, 0usize..4096)
                    .prop_map(|(k, len, gap)| (k * win::VDL_STEP - (len + gap) as u64, len)),
            ]
        }

        fn op() -> impl Strategy<Value = Op> {
            prop_oneof![
                6 => (at_and_len(), prop_oneof![Just(0u8), 1u8..])
                    .prop_map(|((at, len), byte)| Op::Write { at, len, byte }),
                2 => Just(Op::Sync),
                2 => Just(Op::Reopen),
            ]
        }

        proptest! {
            #![proptest_config(ProptestConfig { cases: 32, ..ProptestConfig::default() })]

            /// **Padding never changes what the file holds.** Every byte reads
            /// back as the last write to it put there, or zero, through syncs
            /// and reopens. A padding write that landed under a live byte, or
            /// a floor taken from an assumed rather than a queried length,
            /// fails this.
            #[test]
            fn padding_never_changes_what_the_file_holds(ops in prop::collection::vec(op(), 1..40)) {
                let path = tmp("win-pad-prop");
                let _c = Cleanup(path.clone());
                let _ = std::fs::remove_file(&path);
                let mut oracle = vec![0u8; SPAN as usize];
                let mut m = SegmentedMmap::open(&path).unwrap();
                m.grow_to(SPAN).unwrap();
                for op in ops {
                    match op {
                        Op::Write { at, len, byte } => {
                            m.write_at(at, &vec![byte; len]).unwrap();
                            oracle[at as usize..at as usize + len].fill(byte);
                        }
                        Op::Sync => m.sync().unwrap(),
                        Op::Reopen => {
                            m.sync().unwrap();
                            drop(m);
                            m = SegmentedMmap::open(&path).unwrap();
                        }
                    }
                }
                m.sync().unwrap();
                let got = m.read_at(0, SPAN as usize).unwrap();
                let first = got.iter().zip(&oracle).position(|(a, b)| a != b);
                prop_assert!(first.is_none(), "first difference at byte {:?}", first);
            }
        }
    }

    #[test]
    fn segment_size_never_splits_a_slab() {
        assert_eq!(SEGMENT_SIZE % SLAB_SIZE, 0);
        // Every slab must sit wholly inside one segment.
        for slab in [0u64, 1, 511, 512, 1000] {
            let start = slab * SLAB_SIZE;
            let end = start + SLAB_SIZE - 1;
            assert_eq!(
                start / SEGMENT_SIZE,
                end / SEGMENT_SIZE,
                "slab {slab} straddles a segment boundary"
            );
        }
    }

    #[test]
    fn write_then_read_back_zero_copy() {
        let path = tmp("roundtrip");
        let _c = Cleanup(path.clone());
        let m = SegmentedMmap::open(&path).unwrap();
        m.grow_to(SLAB_SIZE).unwrap();

        let cell = SLAB_META;
        let data: Vec<u8> = (0..256u32).map(|i| i as u8).collect();
        m.write_at(cell, &data).unwrap();
        m.sync().unwrap();

        let buf = m.buffer_at(cell, data.len()).unwrap();
        assert_eq!(buf.as_slice(), &data[..]);
        assert_eq!(m.read_at(cell, data.len()).unwrap(), data);
    }

    #[test]
    fn buffer_outlives_the_segmented_mmap() {
        // The property the whole ExtentGuard design exists for: a Buffer that
        // escaped into a long-lived result must stay valid after the store that
        // produced it is gone.
        let path = tmp("outlive");
        let _c = Cleanup(path.clone());
        let data = vec![0xABu8; 512];

        let buf = {
            let m = SegmentedMmap::open(&path).unwrap();
            m.grow_to(SLAB_SIZE).unwrap();
            m.write_at(SLAB_META, &data).unwrap();
            m.buffer_at(SLAB_META, data.len()).unwrap()
        }; // SegmentedMmap dropped here

        assert_eq!(buf.as_slice(), &data[..], "mapping must still be live");

        // And a slice of it, which is what an Arrow kernel would keep.
        let sliced = buf.slice_with_length(64, 128);
        drop(buf);
        assert!(sliced.as_slice().iter().all(|&b| b == 0xAB));
    }

    #[test]
    fn growth_adds_segments_without_disturbing_existing_buffers() {
        let path = tmp("growth");
        let _c = Cleanup(path.clone());
        let m = SegmentedMmap::open(&path).unwrap();
        m.grow_to(SLAB_SIZE).unwrap();
        assert_eq!(m.segment_count(), 1);

        let data = vec![0x5Au8; 128];
        m.write_at(SLAB_META, &data).unwrap();
        let buf = m.buffer_at(SLAB_META, data.len()).unwrap();

        // Grow past the first segment. Under I6 this must push a new mapping,
        // not remap the old one.
        m.grow_to(SEGMENT_SIZE + SLAB_SIZE).unwrap();
        assert_eq!(m.segment_count(), 2, "growth must append a segment");
        assert_eq!(
            buf.as_slice(),
            &data[..],
            "existing buffer must be undisturbed"
        );

        // The new segment is addressable.
        let far = SEGMENT_SIZE + SLAB_META;
        m.write_at(far, &data).unwrap();
        assert_eq!(m.buffer_at(far, data.len()).unwrap().as_slice(), &data[..]);
    }

    /// The verified set must not grow without limit.
    ///
    /// Until 2026-09-15 it did: entries were inserted on first verification and
    /// removed only by an overlapping write, so the set grew with the number of
    /// distinct regions ever read. A full scan of a large database populated one
    /// entry per page and held it for the life of the process.
    ///
    /// The assertion is the **bound**, not a particular size, so the constant
    /// can be retuned without editing this test.
    #[test]
    fn the_verified_set_is_bounded_however_many_regions_are_read() {
        let path = tmp("verified-bounded");
        let _c = Cleanup(path.clone());
        let m = SegmentedMmap::open(&path).unwrap();

        // Four generations' worth of distinct regions, none overlapping, plus a
        // few so the test does not land exactly on a rotation boundary -- at an
        // exact multiple `young` is empty and the count is the generation size
        // to the entry, which is a state no assertion should straddle.
        let n = VERIFIED_GENERATION * 4 + 7;
        for i in 0..n {
            let cell = (i as u64 + 1) * MAX_VERIFIED_SPAN;
            m.verify_once(cell, 64, || Ok(())).unwrap();
        }

        // CONTROL: without this the test would pass against a cache that
        // silently stored nothing at all.
        assert!(
            m.verified_count() > VERIFIED_GENERATION / 2,
            "the cache stored almost nothing ({}); it is not being exercised",
            m.verified_count()
        );
        assert!(
            m.verified_count() <= 2 * VERIFIED_GENERATION,
            "verified set grew to {} after {n} distinct regions, above the {} bound",
            m.verified_count(),
            2 * VERIFIED_GENERATION
        );
    }

    /// The cache retains a working set that fits, and retains nothing when it does not.
    ///
    /// # Why this and not an assertion on the constant
    ///
    /// The capacity is a **threshold**: two generations hold at most `2 * N`, so the cache
    /// is useless below the working set and nearly free above it. A test naming 65 536 would
    /// pin the number; this pins the behaviour the number was chosen for, so retuning stays
    /// a one-line change and the property it has to preserve stays checked.
    ///
    /// The measurement behind the current value is in `VERIFIED_GENERATION`'s own comment:
    /// 70 000 extents re-verified in full at 16 384 and 32 768, and 7% of them at 65 536.
    /// This is the same shape at a size a unit test can afford.
    #[test]
    fn a_working_set_that_fits_is_retained_and_one_that_does_not_is_not() {
        let path = tmp("verified-threshold");
        let _c = Cleanup(path.clone());
        let m = SegmentedMmap::open(&path).unwrap();

        let walk = |m: &SegmentedMmap, n: usize| {
            for i in 0..n {
                let cell = (i as u64 + 1) * MAX_VERIFIED_SPAN;
                m.verify_once(cell, 64, || Ok(())).unwrap();
            }
        };

        // A working set comfortably inside one generation: after a second pass every region
        // is still remembered, so a warm walk re-verifies nothing.
        let fits = VERIFIED_GENERATION / 2;
        walk(&m, fits);
        let after_first = m.verified_count();
        walk(&m, fits);
        assert_eq!(
            m.verified_count(),
            after_first,
            "a working set inside one generation must be retained across a second walk"
        );
        assert!(
            after_first >= fits,
            "the cache stored {after_first} of {fits} regions; it is not being exercised"
        );

        // And one that cannot fit: more distinct regions than the cache can hold, so the
        // earliest are necessarily gone. This is the 16 384-against-70 000 case, and it is
        // the half that shows the bound is a bound.
        let p2 = tmp("verified-overflow");
        let _c2 = Cleanup(p2.clone());
        let m2 = SegmentedMmap::open(&p2).unwrap();
        walk(&m2, VERIFIED_GENERATION * 2 + 1_000);
        // **Asked through the public behaviour rather than by peeking.** A miss is exactly
        // "the closure ran again", which is what a caller pays for, so that is what this
        // observes -- no accessor for cache internals is needed or added.
        let reverified = std::cell::Cell::new(false);
        m2.verify_once(MAX_VERIFIED_SPAN, 64, || {
            reverified.set(true);
            Ok(())
        })
        .unwrap();
        assert!(
            reverified.get(),
            "a working set larger than the cache must have lost its earliest region, \
             so re-reading it must re-verify"
        );
        assert!(
            m2.verified_count() <= 2 * VERIFIED_GENERATION,
            "the bound must still hold at {}",
            m2.verified_count()
        );
    }

    /// A region still in use survives a rotation.
    ///
    /// This is what two generations buy over clearing at the cap, and it is the
    /// half that a bound alone does not give: an entry touched since the last
    /// rotation is promoted, so the hot set is not discarded wholesale.
    #[test]
    fn a_region_touched_since_the_last_rotation_survives_it() {
        let path = tmp("verified-promote");
        let _c = Cleanup(path.clone());
        let m = SegmentedMmap::open(&path).unwrap();

        let hot = MAX_VERIFIED_SPAN;
        let calls = std::cell::Cell::new(0usize);
        let touch_hot = || {
            m.verify_once(hot, 64, || {
                calls.set(calls.get() + 1);
                Ok(())
            })
            .unwrap()
        };

        touch_hot();
        assert_eq!(calls.get(), 1, "first touch verifies");

        // Fill one generation, re-touching the hot region as we go so it is
        // promoted rather than aging out.
        for i in 0..(VERIFIED_GENERATION * 2 + 8) {
            let cell = (i as u64 + 2) * MAX_VERIFIED_SPAN;
            m.verify_once(cell, 64, || Ok(())).unwrap();
            if i % 64 == 0 {
                touch_hot();
            }
        }

        touch_hot();
        assert_eq!(
            calls.get(),
            1,
            "a region touched throughout was evicted and had to re-verify"
        );
    }

    /// The cache verifies once per region, and a write to that region forgets it.
    ///
    /// # What each half would miss alone
    ///
    /// Without the **re-read** assertion, an implementation that verified on
    /// every read would pass -- correct, just not a cache, and the point is that
    /// the `O( payload )` pass is paid per faulted region rather than per read.
    ///
    /// Without the **invalidation** assertions, an implementation that never
    /// forgot would pass, and that is the dangerous one: it would keep answering
    /// "verified" for bytes since overwritten. It is also why the design insists
    /// the key be a **file offset** rather than a page id -- a recycled id makes
    /// a stale entry look live and nothing downstream would notice.
    ///
    /// The unrelated-write case is what stops "invalidate everything" passing.
    #[test]
    fn verify_once_caches_and_a_write_invalidates_exactly_the_overlap() {
        let path = tmp("verify-once");
        let _c = Cleanup(path.clone());
        let m = SegmentedMmap::open(&path).unwrap();
        m.grow_to(SLAB_SIZE).unwrap();

        let cell = 4096u64;
        m.write_at(cell, &[9u8; 64]).unwrap();

        let calls = std::cell::Cell::new(0usize);
        let run = || {
            m.verify_once(cell, 64, || {
                calls.set(calls.get() + 1);
                Ok(())
            })
            .unwrap()
        };

        run();
        assert_eq!(calls.get(), 1, "first touch must verify");
        run();
        run();
        assert_eq!(calls.get(), 1, "a verified region must not verify again");
        assert_eq!(m.verified_count(), 1);

        // Outside the region: must not disturb it. Without this, an
        // invalidation that simply cleared the map would still pass.
        m.write_at(cell + 4096, &[1u8; 8]).unwrap();
        run();
        assert_eq!(calls.get(), 1, "an unrelated write must not invalidate");

        // Overlapping from inside.
        m.write_at(cell + 32, &[7u8; 8]).unwrap();
        run();
        assert_eq!(calls.get(), 2, "a write into the region must re-verify");

        // Overlapping from below: begins before the region and reaches into it.
        // This is the case the backward scan bound exists for.
        m.write_at(cell - 8, &[3u8; 16]).unwrap();
        run();
        assert_eq!(
            calls.get(),
            3,
            "a write overlapping from below must invalidate"
        );

        // Touching but not overlapping, on both sides.
        m.write_at(cell - 8, &[3u8; 8]).unwrap();
        m.write_at(cell + 64, &[3u8; 8]).unwrap();
        run();
        assert_eq!(calls.get(), 3, "an adjacent write must not invalidate");
    }

    /// A failed verification is **not** remembered as a success.
    #[test]
    fn a_failed_verification_is_not_cached() {
        let path = tmp("verify-fail");
        let _c = Cleanup(path.clone());
        let m = SegmentedMmap::open(&path).unwrap();
        m.grow_to(SLAB_SIZE).unwrap();
        m.write_at(4096, &[9u8; 64]).unwrap();

        for _ in 0..3 {
            assert!(m
                .verify_once(4096, 64, || Err(CodecError::Invariant("bad")))
                .is_err());
        }
        assert_eq!(
            m.verified_count(),
            0,
            "a region that failed its checksum must never be cached as verified"
        );
    }

    #[test]
    fn out_of_range_access_errors_rather_than_panicking() {
        let path = tmp("oob");
        let _c = Cleanup(path.clone());
        let m = SegmentedMmap::open(&path).unwrap();
        m.grow_to(SLAB_SIZE).unwrap();

        assert!(
            m.buffer_at(SEGMENT_SIZE * 4, 16).is_err(),
            "unmapped segment"
        );
        assert!(m.read_at(SEGMENT_SIZE * 4, 16).is_err());
        // A length running past the end of a mapped segment.
        assert!(
            m.buffer_at(SEGMENT_SIZE - 8, 64).is_err(),
            "straddles a boundary"
        );
    }

    #[test]
    fn slot_offsets_yield_64_byte_aligned_buffers() {
        // The ladder promises this; here it is checked against a real mapping,
        // because it is what keeps `typed_data::<u64>()` from panicking.
        let path = tmp("align");
        let _c = Cleanup(path.clone());
        let m = SegmentedMmap::open(&path).unwrap();
        m.grow_to(SLAB_SIZE * 2).unwrap();

        for class in 1..=10u8 {
            for slot in [0u32, 1, 5] {
                let cell = crate::store::alloc::slot_offset(0, class, slot);
                let sz = crate::store::extent::class_size(class).unwrap() as usize;
                if cell + sz as u64 > SLAB_SIZE * 2 {
                    continue;
                }
                let buf = m.buffer_at(cell, sz).unwrap();
                let addr = buf.as_ptr() as usize;
                assert_eq!(
                    addr % 64,
                    0,
                    "class {class} slot {slot} at {cell} breaks 64-byte alignment"
                );
                // 64-byte alignment subsumes both of the ones the container
                // stores need, which is the property the ladder exists to give.
                assert_eq!(addr % std::mem::align_of::<u64>(), 0);
                assert_eq!(addr % std::mem::align_of::<u16>(), 0);
            }
        }
    }

    // `misaligned_extent_errors_instead_of_panicking` lived here and was deleted
    // on 2026-08-26 as **vacuous in two directions at once**. Its subject,
    // `check_alignment`, had no production caller, so it could not have failed
    // however production behaved; and the policy it asserted — misalignment is
    // an `Err` — is not the policy production has. What production does is fall
    // back to a copying decode and return a correct container, which is better
    // than an error and better than the panic both were guarding against.
    //
    // That real property is covered by `decode_buffer_handles_a_misaligned_payload`
    // in `container::codec`, which is where it belongs: the subject is
    // `decode_buffer`, not the segment map. Checked non-vacuous — replacing
    // the array arm's copying fallback with an `Err` fails it.

    #[test]
    fn file_never_shrinks_on_reopen() {
        let path = tmp("noshrink");
        let _c = Cleanup(path.clone());
        {
            let m = SegmentedMmap::open(&path).unwrap();
            m.grow_to(SEGMENT_SIZE + 1).unwrap();
            assert_eq!(m.file_len().unwrap(), SEGMENT_SIZE * 2);
        }
        let m = SegmentedMmap::open(&path).unwrap();
        assert_eq!(m.file_len().unwrap(), SEGMENT_SIZE * 2, "I6: never shrink");
        assert_eq!(m.segment_count(), 2);
        // grow_to with a smaller length must be a no-op, not a truncation.
        m.grow_to(1024).unwrap();
        assert_eq!(m.file_len().unwrap(), SEGMENT_SIZE * 2);
    }

    #[test]
    fn buffers_are_send_across_threads() {
        let path = tmp("send");
        let _c = Cleanup(path.clone());
        let m = SegmentedMmap::open(&path).unwrap();
        m.grow_to(SLAB_SIZE).unwrap();
        let data = vec![7u8; 64];
        m.write_at(SLAB_META, &data).unwrap();
        let buf = m.buffer_at(SLAB_META, 64).unwrap();

        let h = std::thread::spawn(move || buf.as_slice().iter().map(|&b| b as u32).sum::<u32>());
        assert_eq!(h.join().unwrap(), 7 * 64);
    }

    /// Condition 3, directly: a cell reads as pinned exactly while a `Buffer`
    /// over it is alive, and stops the moment the last one drops.
    #[test]
    fn a_cell_is_pinned_while_a_buffer_over_it_lives() {
        let p = tmp("pinned");
        let _c = Cleanup(p.clone());
        let m = SegmentedMmap::open(&p).unwrap();
        m.grow_to(SLAB_SIZE).unwrap();
        let data = vec![7u8; 64];
        m.write_at(SLAB_META, &data).unwrap();

        assert!(!m.any_pinned_in(SLAB_META, 64), "nothing read yet");
        let buf = m.buffer_at(SLAB_META, 64).unwrap();
        assert!(
            m.any_pinned_in(SLAB_META, 64),
            "a live Buffer must pin its cell"
        );
        drop(buf);
        assert!(
            !m.any_pinned_in(SLAB_META, 64),
            "the pin must clear on drop"
        );
    }

    /// Two reads of one cell share a guard, so the pin outlives the first drop.
    #[test]
    fn a_pin_survives_until_the_last_reader_drops() {
        let p = tmp("pinned-two");
        let _c = Cleanup(p.clone());
        let m = SegmentedMmap::open(&p).unwrap();
        m.grow_to(SLAB_SIZE).unwrap();
        m.write_at(SLAB_META, &[3u8; 64]).unwrap();

        let a = m.buffer_at(SLAB_META, 64).unwrap();
        let b = m.buffer_at(SLAB_META, 64).unwrap();
        drop(a);
        assert!(m.any_pinned_in(SLAB_META, 64), "one reader remains");
        drop(b);
        assert!(!m.any_pinned_in(SLAB_META, 64));
    }

    /// The range form is what makes packed pages safe.
    ///
    /// A page is freed at its base cell while `Buffer`s into it point at payload
    /// offsets scattered through it, so an exact-match check would report a busy
    /// page as reclaimable — reusing it under a live reader.
    #[test]
    fn a_pin_inside_a_page_marks_the_whole_page_busy() {
        let p = tmp("pinned-range");
        let _c = Cleanup(p.clone());
        let m = SegmentedMmap::open(&p).unwrap();
        m.grow_to(SLAB_SIZE).unwrap();
        m.write_at(SLAB_META, &[1u8; 4096]).unwrap();

        let page = SLAB_META;
        let payload = page + 40; // a packed payload, not the page base
        let buf = m.buffer_at(payload, 16).unwrap();

        assert!(!m.any_pinned_in(page, 0), "an empty range pins nothing");
        assert!(
            m.any_pinned_in(page, 4096),
            "a payload pin must make its whole page busy"
        );
        assert!(
            !m.any_pinned_in(page + 4096, 4096),
            "the next page is unaffected"
        );
        drop(buf);
        assert!(!m.any_pinned_in(page, 4096));
    }

    /// The registry must not grow with reads performed, only with live readers.
    #[test]
    fn dead_pins_are_swept_rather_than_accumulating() {
        let p = tmp("pinned-sweep");
        let _c = Cleanup(p.clone());
        let m = SegmentedMmap::open(&p).unwrap();
        m.grow_to(SLAB_SIZE).unwrap();
        m.write_at(SLAB_META, &[9u8; 4096]).unwrap();

        for i in 0..200u64 {
            let _ = m.buffer_at(SLAB_META + i * 8, 8).unwrap();
        }
        assert_eq!(
            m.pinned_count(),
            0,
            "every reader dropped; nothing may remain"
        );

        let held: Vec<_> = (0..5u64)
            .map(|i| m.buffer_at(SLAB_META + i * 8, 8).unwrap())
            .collect();
        assert_eq!(m.pinned_count(), 5);
        drop(held);
        assert_eq!(m.pinned_count(), 0);
    }
}
