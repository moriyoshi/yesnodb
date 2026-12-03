//! Positional writes and durable directory entries.

use std::fs::File;
use std::path::Path;

/// Write all of `data` at `offset`, without using or relying on a file
/// position.
///
/// On Unix this is `pwrite`. On Windows it is `WriteFile` with an offset,
/// which also moves the handle's file pointer; nothing that calls this reads
/// that pointer, because every access to these files is positional.
pub fn write_all_at(file: &File, data: &[u8], offset: u64) -> std::io::Result<()> {
    crate::sys::write_all_at(file, data, offset)
}

/// Make the directory entry for `path` durable: flush the directory that
/// contains it.
///
/// A file created or renamed into place is not durable until its directory is,
/// so a caller that renames and then relies on the new name syncs here. A
/// bare file name means the current directory.
///
/// On Windows a directory cannot be opened with `File::open`, and a directory
/// handle opened for reading only refuses `FlushFileBuffers`; both answer
/// access denied. Opened with `FILE_FLAG_BACKUP_SEMANTICS` **and** write
/// access, the flush succeeds. Measured on Windows 11 NTFS on 2026-12-03.
pub fn sync_parent_dir(path: &Path) -> std::io::Result<()> {
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    crate::sys::sync_dir(parent)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("yesno-platform-fs-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_file(&p);
        p
    }

    /// Writes land where asked, past the end and over earlier bytes alike, and
    /// do not depend on the file position a previous write left behind.
    #[test]
    fn write_all_at_is_positional() {
        let path = tmp("positional");
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .unwrap();
        write_all_at(&file, b"world", 6).unwrap();
        write_all_at(&file, b"hello ", 0).unwrap();
        write_all_at(&file, b"W", 6).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"hello World");
        drop(file);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn sync_parent_dir_accepts_a_nested_path_and_a_bare_name() {
        let path = tmp("parent");
        sync_parent_dir(&path).unwrap();
        // A bare name has an empty parent, which means the current directory.
        sync_parent_dir(Path::new("no-such-file-needed")).unwrap();
    }
}
