//! Unix: `pwrite`, `flock` through `std`, `kill`, and Linux's `fallocate`.

use std::fs::{File, TryLockError};
use std::path::Path;

pub(crate) fn write_all_at(file: &File, data: &[u8], offset: u64) -> std::io::Result<()> {
    use std::os::unix::fs::FileExt;
    file.write_all_at(data, offset)
}

pub(crate) fn sync_dir(dir: &Path) -> std::io::Result<()> {
    File::open(dir)?.sync_all()
}

pub(crate) fn try_lock_exclusive(file: &File) -> Result<(), TryLockError> {
    file.try_lock()
}

/// `EPERM` is 1 on every Unix this crate targets: glibc, musl, Darwin and the
/// BSDs agree on the value.
const EPERM: i32 = 1;

pub(crate) fn process_is_live(pid: u64) -> bool {
    if pid == 0 || pid > i32::MAX as u64 {
        return false;
    }
    // SAFETY: `kill` with signal 0 performs error checking only and sends
    // nothing; it takes two integers and touches no memory of ours.
    let rc = unsafe { kill(pid as i32, 0) };
    // `std` reads `errno` through whichever accessor this libc exports. Until
    // 2026-12-04 `yesno-core` declared the accessor itself, and the accessor's
    // **name** differs: glibc and musl export `__errno_location`, Darwin and
    // the BSDs `__error`. Hardcoding the first made the crate fail to link on
    // macOS, found on 2026-09-18 on an Intel Mac. Asking `std` removes both the
    // declaration and its `unsafe`.
    rc == 0 || std::io::Error::last_os_error().raw_os_error() == Some(EPERM)
}

// Declared here rather than taking a `libc` dependency; the crate header gives
// the reason. `pid_t` is `i32` on every Unix target Rust supports.
extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

/// Punch a hole: deallocate `[offset, offset + len)` and keep the file length.
/// `Ok(false)` where the platform has no such call.
pub(crate) fn punch_hole(file: &File, offset: u64, len: u64) -> std::io::Result<bool> {
    #[cfg(target_os = "linux")]
    {
        linux::punch_hole(file, offset, len)
    }
    #[cfg(not(target_os = "linux"))]
    {
        // No portable equivalent. Not an error: the caller is returning space
        // it no longer needs, and failing to do so costs only space.
        let _ = (file, offset, len);
        Ok(false)
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::fs::File;
    use std::os::fd::AsRawFd;

    // `off_t` is `i64` on every 64-bit Linux target, but on 32-bit ones it is
    // `i32` unless built with large-file support -- and glibc redirects
    // `fallocate` to `fallocate64` under `_FILE_OFFSET_BITS=64` -- so a hand
    // declaration taking `i64` there would pass arguments the callee reads at
    // the wrong width and punch a hole at the wrong offset. That is silent data
    // loss, so the assertion below makes such a target a **compile error**
    // rather than a wrong answer. The `libc` crate is what normally insulates a
    // caller from this; declaring the symbol ourselves means owning it, and the
    // honest way to own it is to refuse the case we have not thought through.
    // Every target this crate is built for is 64-bit.
    const _: () = assert!(
        std::mem::size_of::<usize>() == 8,
        "punch_hole hand-declares fallocate with 64-bit off_t; a 32-bit Linux \
         target needs fallocate64 or the libc crate before this can be trusted"
    );

    /// Keep the file length; the punched range becomes a hole, not a truncation.
    const FALLOC_FL_KEEP_SIZE: i32 = 0x01;
    /// Deallocate the range. Reads back as zeroes. Requires `KEEP_SIZE`.
    const FALLOC_FL_PUNCH_HOLE: i32 = 0x02;

    extern "C" {
        fn fallocate(fd: i32, mode: i32, offset: i64, len: i64) -> i32;
    }

    pub(super) fn punch_hole(file: &File, offset: u64, len: u64) -> std::io::Result<bool> {
        let (Ok(offset), Ok(len)) = (i64::try_from(offset), i64::try_from(len)) else {
            return Err(std::io::ErrorKind::InvalidInput.into());
        };
        // SAFETY: `fallocate` takes a borrowed descriptor and three integers
        // and writes no memory of ours. `file` outlives the call, and the mode
        // keeps the file length, so no mapped page is withdrawn.
        let rc = unsafe {
            fallocate(
                file.as_raw_fd(),
                FALLOC_FL_KEEP_SIZE | FALLOC_FL_PUNCH_HOLE,
                offset,
                len,
            )
        };
        if rc != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(true)
    }
}
