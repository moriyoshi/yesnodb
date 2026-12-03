//! Neither Unix nor Windows. Nothing here is tested; it exists so the crate
//! compiles, and every answer is the conservative one.

use std::fs::{File, TryLockError};
use std::path::Path;

fn unsupported() -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "positional file I/O needs a unix or windows target",
    )
}

pub(crate) fn write_all_at(file: &File, data: &[u8], offset: u64) -> std::io::Result<()> {
    let _ = (file, data, offset);
    Err(unsupported())
}

pub(crate) fn sync_dir(dir: &Path) -> std::io::Result<()> {
    let _ = dir;
    Err(unsupported())
}

pub(crate) fn try_lock_exclusive(file: &File) -> Result<(), TryLockError> {
    file.try_lock()
}

/// Live: the caller's safe direction when it cannot tell.
pub(crate) fn process_is_live(pid: u64) -> bool {
    pid != 0
}

pub(crate) fn punch_hole(file: &File, offset: u64, len: u64) -> std::io::Result<bool> {
    let _ = (file, offset, len);
    Ok(false)
}
