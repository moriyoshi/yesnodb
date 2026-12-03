//! The database's exclusive lock.

use std::fs::{File, TryLockError};

/// Take an exclusive, non-blocking lock that excludes every other open of
/// `file`, in this process or another, and is released when the handle is
/// closed or its process dies.
///
/// On Unix this is `std`'s `File::try_lock`, which is `flock( LOCK_EX |
/// LOCK_NB )`: the lock belongs to the open file description, so a second open
/// in the same process is refused too.
///
/// **On Windows a lock is mandatory**, and `std`'s `try_lock` locks the whole
/// file, so while a database is open no other process could even *read* the
/// lock file. That broke every plain copy of an open data directory, which is
/// what a crash image or a cold backup tool takes. So on Windows the lock
/// covers **one byte at offset 2^63 - 1**, far past any byte the file holds,
/// which stay readable and copyable. Measured on Windows 11 on 2026-12-04: a
/// second handle in the same process is refused, another process's lock is
/// seen, and the lock is free the moment its holder unlocks, drops the handle,
/// or is killed. A whole-file lock overlaps that byte, so `std`'s `try_lock` on
/// the same file still sees it held.
///
/// A held lock is [`TryLockError::WouldBlock`] on both, which is what a caller
/// reports as "already open".
pub fn try_lock_exclusive(file: &File) -> Result<(), TryLockError> {
    crate::sys::try_lock_exclusive(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn tmp(name: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "yesno-platform-lock-{}-{}",
            std::process::id(),
            name
        ));
        let _ = std::fs::remove_file(&p);
        p
    }

    fn open(path: &std::path::Path) -> File {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .unwrap()
    }

    /// A second open is refused while the first holds the lock, a whole-file
    /// probe sees it held, the file's bytes stay readable, and closing the
    /// holder frees it.
    #[test]
    fn the_lock_excludes_a_second_open_and_leaves_the_bytes_readable() {
        let path = tmp("excl");
        std::fs::write(&path, 7u64.to_le_bytes()).unwrap();
        let holder = open(&path);
        try_lock_exclusive(&holder).unwrap();

        let second = open(&path);
        assert!(matches!(
            try_lock_exclusive(&second),
            Err(TryLockError::WouldBlock)
        ));
        assert!(matches!(second.try_lock(), Err(TryLockError::WouldBlock)));

        // On Windows a whole-file lock would refuse this read; on Unix `flock`
        // is advisory and never did.
        let mut bytes = [0u8; 8];
        let mut reader = File::open(&path).unwrap();
        reader.read_exact(&mut bytes).unwrap();
        assert_eq!(u64::from_le_bytes(bytes), 7);

        drop(holder);
        try_lock_exclusive(&second).unwrap();
        drop(second);
        let _ = std::fs::remove_file(&path);
    }
}
