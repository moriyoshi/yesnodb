//! A page store's file: positional writes, growth, hole punching and
//! durability.
//!
//! The store maps this file read-only and writes it only through
//! [`StoreFile::write_all_at`]; it relies on the two being coherent, which
//! holds for cached I/O on Linux, macOS and local NTFS. Making a write durable
//! is where the platforms differ.
//!
//! # Durability on Windows: flush the written ranges, not the file
//!
//! **`FlushFileBuffers` on a file with a live mapping walks the whole mapping.**
//! It costs in proportion to the file's total mapped bytes, and such flushes
//! serialize across the machine. Measured: 65 flushes per second in total
//! across 16 threads on mapped 1 GiB files, against about 3 800 unmapped; one
//! 1 GiB view and sixteen 64 MiB views cost the same. A store that syncs three
//! times per checkpoint pays that per checkpoint. WSL2 on the same machine
//! showed no such effect, so it is Windows', not the drive's.
//!
//! So on Windows, [`StoreFile::sync`] does not flush the file. It flushes
//! **exactly the ranges written since the last sync**, with `FlushViewOfFile`
//! over the caller's own read-only views, which [`MappedViews`] hands it
//! (measured to write pages `WriteFile` dirtied, one device write per page).
//! Then it flushes the drive's cache, through a one-byte companion file,
//! `<path>.flush`, that is never mapped. The byte is rewritten each time so
//! that NTFS certainly sends the flush; a drive's cache flush covers every
//! completed write, whichever file it went to.
//!
//! **Neither primitive makes NTFS metadata durable**, and the metadata that
//! matters is the valid data length. A write past it moves it, and a crash that
//! loses the move reads the write back as zeroes. So:
//!
//! - The file is not sparse. Clusters are allocated at [`StoreFile::grow`],
//!   and a write below the valid data length changes no metadata at all. That
//!   is also why [`StoreFile::punch_hole`] returns no space on Windows.
//! - A write that ends at or below the *durable* valid data length takes the
//!   range path. That length is **queried** (`FSCTL_QUERY_FILE_REGIONS`)
//!   before a full flush that then completed. It is never assumed: a single
//!   zero byte written past the valid data length was measured **not** to move
//!   it.
//! - Any other write, and any growth, marks the metadata dirty, and the next
//!   sync is a full `FlushFileBuffers`. Such a write also pads: it writes one
//!   4 KiB page of zeroes at the next 8 MiB boundary, so that the valid data
//!   length moves ahead and the syncs after it take the range path. The padding
//!   lands only above every byte ever written. At open that floor is the
//!   queried valid data length, above which the file reads as zeroes anyway,
//!   so padding never changes what the file holds.
//!
//! The price is that a Windows store file is fully allocated wherever it has
//! grown, where Linux leaves holes.
//!
//! Everywhere else [`StoreFile::sync`] is `fdatasync` and ignores the views.
//!
//! # Mapping this file is the caller's `unsafe`, and it covers this type
//!
//! This crate does not map the file; the caller does, from the raw descriptor
//! [`StoreFile`] exposes through `AsRawFd` / `AsRawHandle`. That mapping is
//! `unsafe` because the bytes under it can change while a reference into it is
//! live, and **this type's own [`StoreFile::write_all_at`] is one of the things
//! that can change them**. So the caller's `SAFETY` argument for the mapping
//! has to cover its own writes as well as everyone else's: no byte may be
//! written while a reference that reads it is live. The page store's argument
//! is its invariant I2, that a published extent is never rewritten.
//!
//! On Windows the writes include one this type makes on its own: the padding
//! page described above, which lands only above every byte ever written
//! through it and above the valid data length at open, where the file reads as
//! zeroes. A caller that reads only what it wrote, or what the file held at
//! open, never has a reference over it.
//!
//! This type never shrinks the file itself: [`StoreFile::grow`] only extends,
//! serialized so that two concurrent calls cannot leave the file shorter than
//! either asked for, and [`StoreFile::punch_hole`] keeps the length. That is
//! not a guarantee against truncation, which anyone can do by opening the same
//! path; ruling that out stays part of the mapper's own argument. Exposing a
//! raw descriptor rather than `&File` only keeps this type's own handle from
//! being used to bypass the Windows bookkeeping by accident.

use std::fs::File;
use std::path::Path;
use std::sync::Mutex;

#[cfg(windows)]
mod range_flush;

/// One read-only mapping of a [`StoreFile`]'s file: `len` bytes of the file
/// from file offset `offset`, mapped at `ptr`.
///
/// Addresses, not a slice. The range flush hands them to the operating system
/// and never reads through them, and a `&[u8]` over a whole mapping would be a
/// shared reference to bytes that other threads are writing.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub offset: u64,
    pub ptr: *const u8,
    pub len: usize,
}

/// The caller's read-only mappings of a [`StoreFile`], which the Windows range
/// flush writes back through. Not consulted on other platforms.
///
/// # Safety
///
/// Every [`View`] that [`Self::view_at`] returns while a [`StoreFile::sync`]
/// is running must describe a live mapping **of that `StoreFile`'s file**,
/// exactly as its fields say, and it must stay mapped until that `sync`
/// returns. The range flush passes those addresses to `FlushViewOfFile`, and
/// its durability claim is that the pages it flushed were this file's: a view
/// of some other file would make `sync` report success for writes it never
/// flushed.
pub unsafe trait MappedViews {
    /// The view containing file offset `offset`, or `None` if no view covers
    /// it. A range no view covers makes the sync fall back to a full flush.
    fn view_at(&self, offset: u64) -> Option<View>;
}

/// A page store's file. See the module documentation.
pub struct StoreFile {
    file: File,
    /// Serializes [`Self::grow`]'s compare and `set_len`. Without it, two
    /// growths racing from the same length could set the larger length and
    /// then the smaller one, shrinking the file under a live mapping.
    grow_lock: Mutex<()>,
    /// The Windows durability path; `None` for a read-only open.
    #[cfg(windows)]
    range_flush: Option<range_flush::RangeFlush>,
}

#[cfg(unix)]
impl std::os::fd::AsRawFd for StoreFile {
    /// For mapping. Deliberately not `AsFd`: a `BorrowedFd` can be cloned into
    /// an owned `File` in safe code, and a `File` can truncate.
    fn as_raw_fd(&self) -> std::os::fd::RawFd {
        self.file.as_raw_fd()
    }
}

#[cfg(windows)]
impl std::os::windows::io::AsRawHandle for StoreFile {
    /// For mapping. Deliberately not `AsHandle`, for the reason the Unix
    /// `AsRawFd` gives.
    fn as_raw_handle(&self) -> std::os::windows::io::RawHandle {
        self.file.as_raw_handle()
    }
}

impl StoreFile {
    /// Open `path`, creating it if `writable`. A read-only open can map the
    /// file and nothing else; every write through it fails.
    pub fn open(path: &Path, writable: bool) -> std::io::Result<Self> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(writable)
            .create(writable)
            .truncate(false)
            .open(path)?;
        Ok(StoreFile {
            grow_lock: Mutex::new(()),
            #[cfg(windows)]
            range_flush: writable.then(|| range_flush::RangeFlush::open(path, &file)),
            file,
        })
    }

    /// The file's length in bytes.
    pub fn file_len(&self) -> std::io::Result<u64> {
        Ok(self.file.metadata()?.len())
    }

    /// Extend the file to `len` bytes. Never shrinks: a mapped file that
    /// shrinks under a live view faults on the next access, so a `len` at or
    /// below the current length does nothing. Concurrent calls are serialized.
    pub fn grow(&self, len: u64) -> std::io::Result<()> {
        let _serial = self.grow_lock.lock().unwrap_or_else(|e| e.into_inner());
        if len <= self.file_len()? {
            return Ok(());
        }
        self.file.set_len(len)?;
        #[cfg(windows)]
        if let Some(range_flush) = &self.range_flush {
            range_flush.metadata_changed();
        }
        Ok(())
    }

    /// Write all of `data` at `offset`.
    ///
    /// The module header's "Mapping this file" says what a caller that maps
    /// the file owes about these writes.
    pub fn write_all_at(&self, data: &[u8], offset: u64) -> std::io::Result<()> {
        if offset.checked_add(data.len() as u64).is_none() {
            return Err(std::io::ErrorKind::InvalidInput.into());
        }
        #[cfg(windows)]
        if let Some(range_flush) = &self.range_flush {
            return range_flush.write(&self.file, offset, data);
        }
        crate::sys::write_all_at(&self.file, data, offset)
    }

    /// Return `[offset, offset + len)` to the filesystem, keeping the file
    /// length. The range reads back as zeroes afterwards.
    ///
    /// `Ok(true)` if a hole was punched; `Ok(false)` where the platform has no
    /// such call or, on Windows, where the file must not become sparse. A
    /// filesystem that does not implement punching returns an error, and a
    /// caller that only wanted space back may ignore it.
    pub fn punch_hole(&self, offset: u64, len: u64) -> std::io::Result<bool> {
        if len == 0 {
            return Ok(false);
        }
        crate::sys::punch_hole(&self.file, offset, len)
    }

    /// Make every write that returned before this call durable.
    ///
    /// On Windows the written ranges are flushed through `views`, under the
    /// contract [`MappedViews`] states; elsewhere they are not consulted.
    pub fn sync(&self, views: &dyn MappedViews) -> std::io::Result<()> {
        #[cfg(windows)]
        if let Some(range_flush) = &self.range_flush {
            return range_flush.sync(&self.file, views);
        }
        let _ = views;
        self.file.sync_data()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn tmp(name: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "yesno-platform-store-{}-{}",
            std::process::id(),
            name
        ));
        let _ = std::fs::remove_file(&p);
        p
    }

    /// Removes the file and its Windows companion.
    pub(super) struct Cleanup(pub(super) std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
            let mut flush = self.0.as_os_str().to_owned();
            flush.push(".flush");
            let _ = std::fs::remove_file(flush);
        }
    }

    /// The file mapped whole, as one view, the way a store maps it.
    pub(super) struct Whole(pub(super) memmap2::Mmap);
    impl Whole {
        pub(super) fn of(file: &StoreFile) -> Self {
            // SAFETY: `StoreFile` never shrinks the file, and nothing else
            // touches this test's own file. The tests read the mapping only
            // between writes, on the thread that writes.
            Whole(unsafe { memmap2::Mmap::map(file) }.unwrap())
        }
    }
    // SAFETY: the view is this mapping, of the `StoreFile` it was made from and
    // passed back to, and `self` keeps it mapped for the borrow.
    unsafe impl MappedViews for Whole {
        fn view_at(&self, offset: u64) -> Option<View> {
            (offset < self.0.len() as u64).then_some(View {
                offset: 0,
                ptr: self.0.as_ptr(),
                len: self.0.len(),
            })
        }
    }

    #[test]
    fn writes_read_back_through_a_mapping_and_after_a_reopen() {
        let path = tmp("roundtrip");
        let _c = Cleanup(path.clone());
        {
            let f = StoreFile::open(&path, true).unwrap();
            f.grow(1 << 20).unwrap();
            f.write_all_at(&[3u8; 4096], 8192).unwrap();
            let views = Whole::of(&f);
            assert_eq!(&views.0[8192..8192 + 4096], &[3u8; 4096][..]);
            f.sync(&views).unwrap();
        }
        let f = StoreFile::open(&path, false).unwrap();
        assert_eq!(f.file_len().unwrap(), 1 << 20);
        let views = Whole::of(&f);
        assert_eq!(&views.0[8192..8192 + 4096], &[3u8; 4096][..]);
        assert!(f.write_all_at(&[1], 0).is_err(), "a read-only open wrote");
    }

    #[test]
    fn grow_never_shrinks() {
        let path = tmp("grow");
        let _c = Cleanup(path.clone());
        let f = StoreFile::open(&path, true).unwrap();
        f.grow(1 << 16).unwrap();
        f.grow(1 << 12).unwrap();
        assert_eq!(f.file_len().unwrap(), 1 << 16);
    }

    /// Concurrent growths never leave the file shorter than any of them asked
    /// for. Without `grow_lock`, two calls that both read the old length can
    /// apply their `set_len`s in the opposite order and shrink the file, which
    /// is the fault a live mapping cannot survive.
    #[test]
    fn concurrent_growth_never_shrinks() {
        let path = tmp("grow-race");
        let _c = Cleanup(path.clone());
        let f = StoreFile::open(&path, true).unwrap();
        let threads = 8u64;
        let rounds = 2000u64;
        std::thread::scope(|scope| {
            for t in 0..threads {
                let f = &f;
                scope.spawn(move || {
                    for r in 0..rounds {
                        let want = (r * threads + t + 1) * 4096;
                        f.grow(want).unwrap();
                        let have = f.file_len().unwrap();
                        assert!(have >= want, "asked for {want}, found {have}");
                    }
                });
            }
        });
        assert_eq!(f.file_len().unwrap(), rounds * threads * 4096);
    }

    /// A punched range reads as zeroes and the length is kept, where the
    /// platform punches at all.
    #[test]
    fn a_punched_range_reads_as_zeroes_and_keeps_the_length() {
        let path = tmp("punch");
        let _c = Cleanup(path.clone());
        let f = StoreFile::open(&path, true).unwrap();
        f.grow(1 << 20).unwrap();
        f.write_all_at(&[9u8; 1 << 16], 0).unwrap();
        // Unsupported by the filesystem is not a failure of this crate.
        let Ok(punched) = f.punch_hole(0, 1 << 16) else {
            return;
        };
        let views = Whole::of(&f);
        assert_eq!(f.file_len().unwrap(), 1 << 20);
        let want = if punched { 0u8 } else { 9u8 };
        assert!(views.0[..1 << 16].iter().all(|&b| b == want));
        if cfg!(target_os = "linux") || cfg!(windows) {
            assert_eq!(punched, cfg!(target_os = "linux"));
        }
    }
}
