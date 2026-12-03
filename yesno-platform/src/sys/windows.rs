//! Windows: hand-declared `kernel32` calls, each behind a safe function.
//!
//! Declared here rather than taking a `windows-sys` dependency; the crate
//! header gives the reason.

use std::fs::{File, OpenOptions, TryLockError};
use std::os::windows::fs::{FileExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::Path;

type Handle = *mut core::ffi::c_void;

pub(crate) fn write_all_at(file: &File, data: &[u8], offset: u64) -> std::io::Result<()> {
    let mut done = 0;
    while done < data.len() {
        let n = file.seek_write(&data[done..], offset + done as u64)?;
        if n == 0 {
            return Err(std::io::ErrorKind::WriteZero.into());
        }
        done += n;
    }
    Ok(())
}

pub(crate) fn sync_dir(dir: &Path) -> std::io::Result<()> {
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(dir)?
        .sync_all()
}

/// The file is not sparse, so there is no hole to punch; `crate::StoreFile`
/// explains why it must not be.
pub(crate) fn punch_hole(file: &File, offset: u64, len: u64) -> std::io::Result<bool> {
    let _ = (file, offset, len);
    Ok(false)
}

#[repr(C)]
struct Overlapped {
    internal: usize,
    internal_high: usize,
    offset: u32,
    offset_high: u32,
    event: Handle,
}

/// What `LockFileEx` reports for a range someone else holds. `std` maps it to
/// `WouldBlock` for its own `try_lock`, and so must this, or a held database
/// is reported as an I/O error instead of as already open.
const ERROR_LOCK_VIOLATION: i32 = 33;

pub(crate) fn try_lock_exclusive(file: &File) -> Result<(), TryLockError> {
    const LOCKFILE_FAIL_IMMEDIATELY: u32 = 0x1;
    const LOCKFILE_EXCLUSIVE_LOCK: u32 = 0x2;
    // Offset 2^63 - 1, length 1.
    let mut overlapped = Overlapped {
        internal: 0,
        internal_high: 0,
        offset: u32::MAX,
        offset_high: 0x7fff_ffff,
        event: std::ptr::null_mut(),
    };
    // SAFETY: the handle is `file`'s, which outlives the call; the
    // `OVERLAPPED` is a local that outlives it too, and the call is
    // synchronous, because the file was not opened for overlapped I/O and
    // `LOCKFILE_FAIL_IMMEDIATELY` never waits. Released by closing the handle,
    // so `UnlockFileEx` is not needed.
    let ok = unsafe {
        LockFileEx(
            file.as_raw_handle(),
            LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
            0,
            1,
            0,
            &mut overlapped,
        )
    };
    if ok != 0 {
        return Ok(());
    }
    let error = std::io::Error::last_os_error();
    Err(if error.raw_os_error() == Some(ERROR_LOCK_VIOLATION) {
        TryLockError::WouldBlock
    } else {
        TryLockError::Error(error)
    })
}

pub(crate) fn process_is_live(pid: u64) -> bool {
    if pid == 0 || pid > u32::MAX as u64 {
        return false;
    }
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const ERROR_INVALID_PARAMETER: u32 = 87;
    const STILL_ACTIVE: u32 = 259;
    // SAFETY: `OpenProcess` takes integers and returns a handle or null;
    // `GetLastError` reads this thread's error; `GetExitCodeProcess` writes one
    // `u32` through a pointer to a local that outlives the call; and the handle
    // is closed exactly once, on the only path that obtained one.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid as u32);
        if handle.is_null() {
            return GetLastError() != ERROR_INVALID_PARAMETER;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(handle, &mut code);
        CloseHandle(handle);
        ok == 0 || code == STILL_ACTIVE
    }
}

/// Write the dirty pages of `[ptr, ptr + len)` to the drive and wait for them.
///
/// # Safety
///
/// The range must lie inside one live mapped view, which stays mapped for the
/// call. `FlushViewOfFile` reads no memory through the pointer; it asks the
/// memory manager to write that range's dirty pages to their file. What it
/// does for an address that is not a mapped view is not something this crate
/// has measured, so it is not offered.
pub(crate) unsafe fn flush_view(ptr: *const u8, len: usize) -> std::io::Result<()> {
    // SAFETY: the caller's contract above.
    if unsafe { FlushViewOfFile(ptr.cast(), len) } != 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// `FSCTL_QUERY_FILE_REGIONS` and its `FILE_REGION_USAGE_VALID_CACHED_DATA`.
const FSCTL_QUERY_FILE_REGIONS: u32 = 0x0009_0284;
const FILE_REGION_USAGE_VALID_CACHED_DATA: u32 = 1;

/// The file's valid data length, from `FSCTL_QUERY_FILE_REGIONS`, over a file
/// `len` bytes long.
///
/// For a file that is not sparse the valid data is a prefix, so the answer is
/// a valid region at offset 0, or an invalid one meaning 0. Anything else is
/// reported as an error, and the caller takes the conservative branch.
pub(crate) fn valid_data_length(file: &File, len: u64) -> std::io::Result<u64> {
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
    // SAFETY: both buffers are locals sized by their own types, alive and not
    // otherwise borrowed across the call, which is synchronous (no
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

#[link(name = "kernel32")]
extern "system" {
    fn LockFileEx(
        file: Handle,
        flags: u32,
        reserved: u32,
        len_low: u32,
        len_high: u32,
        overlapped: *mut Overlapped,
    ) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
    fn GetExitCodeProcess(process: Handle, code: *mut u32) -> i32;
    fn CloseHandle(handle: Handle) -> i32;
    fn GetLastError() -> u32;
    fn FlushViewOfFile(base: *const core::ffi::c_void, len: usize) -> i32;
    fn DeviceIoControl(
        device: Handle,
        code: u32,
        input: *const core::ffi::c_void,
        input_len: u32,
        output: *mut core::ffi::c_void,
        output_len: u32,
        returned: *mut u32,
        overlapped: *mut core::ffi::c_void,
    ) -> i32;
}
