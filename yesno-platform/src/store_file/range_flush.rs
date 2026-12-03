//! The Windows durability path. The parent module's "Durability on Windows" is
//! the design; this is its bookkeeping. Its one `unsafe` block is the flush of
//! a view, which rests on the `MappedViews` contract.

use std::fs::{File, OpenOptions};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

use super::MappedViews;
use crate::sys::windows::{flush_view, valid_data_length, write_all_at};

/// How far a write past the valid data length pads it ahead.
///
/// Each crossing costs one full flush and a synchronous NTFS zero-fill of the
/// gap it pads over, measured at about 0.35 ms per MiB. 8 MiB is four of the
/// page store's 2 MiB slabs: a growing store pays a full flush about once per
/// 8 MiB instead of once per checkpoint, and a zero-fill of a few milliseconds
/// each time.
pub(super) const VDL_STEP: u64 = 8 << 20;

/// The padding write: one whole page. A single zero byte past the valid data
/// length was measured not to move it; a whole page of zeroes did.
const PAD: u64 = 4096;

pub(super) struct RangeFlush {
    /// The never-mapped file whose flush flushes the drive. `None` if it could
    /// not be created, and then every sync is a full one.
    sentinel: Option<File>,
    /// The highest offset any write has reached, and the floor below which
    /// padding may not go. At open it is the queried valid data length, above
    /// which the file reads as zeroes; `u64::MAX`, which disables padding, if
    /// that query failed. The lock also serializes every write that does not
    /// take the fast path, so padding never lands under a write in flight.
    written_hi: Mutex<u64>,
    /// A valid data length queried before a full flush that completed. A write
    /// ending at or below it changes no metadata.
    durable_vdl: AtomicU64,
    /// Set by a write past `durable_vdl` and by growth; the next sync is a full
    /// one. Starts set, so the first sync makes the length durable.
    meta_dirty: AtomicBool,
    /// `( start, len )` written since the last sync, coalesced when adjacent.
    pending: Mutex<Vec<(u64, u64)>>,
    #[cfg(test)]
    full_flushes: AtomicU64,
    #[cfg(test)]
    range_flushes: AtomicU64,
}

impl RangeFlush {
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
        RangeFlush {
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

    fn record(&self, start: u64, len: u64) {
        let mut pending = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        match pending.last_mut() {
            Some((s, l)) if *s + *l == start => *l += len,
            _ => pending.push((start, len)),
        }
    }

    pub(super) fn write(&self, file: &File, offset: u64, data: &[u8]) -> std::io::Result<()> {
        let end = offset + data.len() as u64;
        if end <= self.durable_vdl.load(Ordering::Acquire) {
            let r = write_all_at(file, data, offset);
            // Recorded after the write, never before: a sync that took the
            // range first would flush nothing and drop it.
            self.record(offset, data.len() as u64);
            return r;
        }
        let mut hi = self.written_hi.lock().unwrap_or_else(|e| e.into_inner());
        let r = write_all_at(file, data, offset);
        // Set after the write, failed or not: a sync between a store made
        // before it and the write's completion would clear it and flush too
        // early, leaving the length the write moved unflushed.
        self.meta_dirty.store(true, Ordering::Release);
        self.record(offset, data.len() as u64);
        *hi = (*hi).max(end);
        r?;
        self.pad(file, &mut hi, end);
        Ok(())
    }

    /// Move the valid data length ahead to the next `VDL_STEP` boundary, when
    /// there is room above every byte ever written.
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
        if write_all_at(file, &[0u8; PAD as usize], target - PAD).is_ok() {
            *hi = target;
            self.record(target - PAD, PAD);
        }
    }

    pub(super) fn sync(&self, file: &File, views: &dyn MappedViews) -> std::io::Result<()> {
        let ranges = std::mem::take(&mut *self.pending.lock().unwrap_or_else(|e| e.into_inner()));
        let dirty = self.meta_dirty.swap(false, Ordering::AcqRel);
        let r = if dirty {
            self.full(file)
        } else if ranges.is_empty() {
            Ok(())
        } else {
            self.ranged(file, views, &ranges)
        };
        if r.is_err() {
            // The ranges taken above are gone; a full flush covers them.
            self.meta_dirty.store(true, Ordering::Release);
        }
        r
    }

    fn full(&self, file: &File) -> std::io::Result<()> {
        // Queried **before** the flush, so whatever it reports is covered by
        // the flush that follows. A write racing the flush is past this value
        // and has set `meta_dirty` again.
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
        views: &dyn MappedViews,
        ranges: &[(u64, u64)],
    ) -> std::io::Result<()> {
        let Some(sentinel) = &self.sentinel else {
            return self.full(file);
        };
        for &(start, len) in ranges {
            let end = start + len;
            let mut at = start;
            while at < end {
                let Some(view) = views.view_at(at) else {
                    // Not mapped here: nothing to flush a range through.
                    return self.full(file);
                };
                let view_end = view.offset.saturating_add(view.len as u64);
                if at < view.offset || at >= view_end {
                    // A view that does not contain what it was asked for.
                    return self.full(file);
                }
                let off = (at - view.offset) as usize;
                let n = (end.min(view_end) - at) as usize;
                // SAFETY: `MappedViews`' contract makes `view` a live mapping of
                // this file, `len` bytes from `ptr`, for the whole sync. The
                // check above puts `[off, off + n)` inside it.
                unsafe { flush_view(view.ptr.wrapping_add(off), n)? };
                at += n as u64;
            }
        }
        // Dirtied first, so NTFS has something to flush and certainly sends the
        // drive its cache flush.
        write_all_at(sentinel, &[0], 0)?;
        sentinel.sync_data()?;
        #[cfg(test)]
        self.range_flushes.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{tmp, Cleanup, Whole};
    use super::*;
    use crate::StoreFile;

    fn counts(f: &StoreFile) -> (u64, u64) {
        let r = f
            .range_flush
            .as_ref()
            .expect("a writable open flushes ranges");
        (
            r.full_flushes.load(Ordering::Relaxed),
            r.range_flushes.load(Ordering::Relaxed),
        )
    }

    fn durable_vdl(f: &StoreFile) -> u64 {
        f.range_flush
            .as_ref()
            .unwrap()
            .durable_vdl
            .load(Ordering::Acquire)
    }

    fn read(path: &Path, at: u64, len: usize) -> Vec<u8> {
        let bytes = std::fs::read(path).unwrap();
        bytes[at as usize..at as usize + len].to_vec()
    }

    /// The range path is taken exactly when no metadata changed: after the
    /// first full flush makes the valid data length durable, a write below it
    /// syncs by range, and a write past it, or growth, forces a full flush.
    #[test]
    fn sync_flushes_ranges_only_below_the_durable_valid_length() {
        let path = tmp("win-range");
        let _c = Cleanup(path.clone());
        let f = StoreFile::open(&path, true).unwrap();
        f.grow(VDL_STEP * 2).unwrap();
        let views = Whole::of(&f);

        // Fresh: metadata is dirty, so the first sync is full, and the write
        // padded the valid data length out to the first `VDL_STEP` boundary.
        f.write_all_at(&[1u8; 4096], 4096).unwrap();
        f.sync(&views).unwrap();
        assert_eq!(counts(&f), (1, 0));
        let durable = durable_vdl(&f);
        assert_eq!(
            durable, VDL_STEP,
            "the padding did not move the valid data length"
        );

        // Below it: the range path, repeatedly.
        for i in 0..3u8 {
            f.write_all_at(&[i; 4096], 4096 + 8192).unwrap();
            f.sync(&views).unwrap();
        }
        assert_eq!(counts(&f), (1, 3));

        // Nothing written: nothing flushed.
        f.sync(&views).unwrap();
        assert_eq!(counts(&f), (1, 3));

        // Past it: full again.
        f.write_all_at(&[9u8; 4096], durable + 4096).unwrap();
        f.sync(&views).unwrap();
        assert_eq!(counts(&f), (2, 3));

        // Growth is a metadata change even with nothing written.
        drop(views);
        f.grow(VDL_STEP * 3).unwrap();
        let views = Whole::of(&f);
        f.sync(&views).unwrap();
        assert_eq!(counts(&f), (3, 3));

        // A range no view covers falls back to a full flush.
        f.write_all_at(&[4u8; 16], 4096).unwrap();
        f.sync(&NoViews).unwrap();
        assert_eq!(counts(&f), (4, 3));

        drop(views);
        drop(f);
        assert_eq!(
            read(&path, 4096, 4096),
            vec![4u8; 16]
                .into_iter()
                .chain([1u8; 4080])
                .collect::<Vec<_>>()
        );
        assert_eq!(read(&path, 4096 + 8192, 4096), vec![2u8; 4096]);
        assert_eq!(read(&path, durable + 4096, 4096), vec![9u8; 4096]);
    }

    struct NoViews;
    // SAFETY: returns no view at all.
    unsafe impl MappedViews for NoViews {
        fn view_at(&self, _: u64) -> Option<super::super::View> {
            None
        }
    }

    /// The padding floor at open is the **queried** valid data length, not an
    /// assumed one. Live bytes in the page just below a `VDL_STEP` boundary are
    /// exactly where a low write after a reopen would pad if the floor were
    /// taken as zero; they must survive it. Verified by sabotage on 2026-12-03:
    /// with the floor at open forced to 0, this test fails and the property
    /// below did not.
    #[test]
    fn a_reopen_pads_only_above_what_is_on_disk() {
        let path = tmp("win-reopen");
        let _c = Cleanup(path.clone());
        {
            let f = StoreFile::open(&path, true).unwrap();
            f.grow(4 * VDL_STEP).unwrap();
            let views = Whole::of(&f);
            // Ends exactly on the boundary, so it pads nothing itself.
            f.write_all_at(&[5u8; 4096], VDL_STEP - 4096).unwrap();
            f.sync(&views).unwrap();
        }
        let probe = File::open(&path).unwrap();
        let len = probe.metadata().unwrap().len();
        assert_eq!(valid_data_length(&probe, len).unwrap(), VDL_STEP);

        let f = StoreFile::open(&path, true).unwrap();
        let views = Whole::of(&f);
        // Below everything on disk, and past `durable_vdl`, which a fresh open
        // starts at 0: this write takes the padding branch.
        f.write_all_at(&[6u8; 100], 4096).unwrap();
        f.sync(&views).unwrap();
        assert_eq!(
            &views.0[(VDL_STEP - 4096) as usize..VDL_STEP as usize],
            &[5u8; 4096][..],
            "padding landed on bytes written before the reopen"
        );
        assert_eq!(&views.0[4096..4196], &[6u8; 100][..]);

        // A write just above the old valid length pads to the next boundary.
        f.write_all_at(&[7u8; 10], VDL_STEP + 100).unwrap();
        f.sync(&views).unwrap();
        assert_eq!(valid_data_length(&probe, len).unwrap(), 2 * VDL_STEP);
        assert_eq!(
            &views.0[(VDL_STEP + 100) as usize..(VDL_STEP + 110) as usize],
            &[7u8; 10][..]
        );
    }

    mod padding {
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
        const SPAN: u64 = 4 * VDL_STEP;

        /// Uniform offsets, or writes ending just below a `VDL_STEP` boundary:
        /// the page padding targets. Uniform offsets alone almost never put live
        /// data there, and a sabotaged floor went unnoticed until this bias.
        fn at_and_len() -> impl Strategy<Value = (u64, usize)> {
            prop_oneof![
                (0..SPAN - 8192, 1usize..8192),
                (1..=3u64, 1usize..4096, 0usize..4096)
                    .prop_map(|(k, len, gap)| (k * VDL_STEP - (len + gap) as u64, len)),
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
                let mut oracle = vec![0u8; SPAN as usize];
                let mut f = StoreFile::open(&path, true).unwrap();
                f.grow(SPAN).unwrap();
                let mut views = Whole::of(&f);
                for op in ops {
                    match op {
                        Op::Write { at, len, byte } => {
                            f.write_all_at(&vec![byte; len], at).unwrap();
                            oracle[at as usize..at as usize + len].fill(byte);
                        }
                        Op::Sync => f.sync(&views).unwrap(),
                        Op::Reopen => {
                            f.sync(&views).unwrap();
                            drop(views);
                            drop(f);
                            f = StoreFile::open(&path, true).unwrap();
                            views = Whole::of(&f);
                        }
                    }
                }
                f.sync(&views).unwrap();
                let first = views.0.iter().zip(&oracle).position(|(a, b)| a != b);
                prop_assert!(first.is_none(), "first difference at byte {:?}", first);
            }
        }
    }
}
