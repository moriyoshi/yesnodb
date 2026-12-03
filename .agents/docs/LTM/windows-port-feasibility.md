# Windows Port Feasibility

Measured 2026-12-03 on `vienne.local`: Windows 11 build 26200, AMD Ryzen 7 8745HS (16 logical CPUs), 25.8 GB RAM, NTFS on C:, Defender real-time protection on, Rust 1.100.1 with the MSVC Build Tools 2022. The control was the aarch64 Linux development host. This note records why the README's "not supported on Windows" was believed, what was measured instead, and what a port would still have to settle. No production code changed. The survey that preceded it is the JOURNAL entry "What stands between yesnodb and Windows: a survey" of the same day.

## The premise the README rests on holds on local NTFS

`store/segment.rs` reads through a read-only shared mapping and writes with a positional write on a `File`. Its I2 comment says this "relies on `pwrite` and `MAP_SHARED` being coherent through a unified page cache -- true on Linux and macOS, not portable to Windows." Microsoft documents mapped views as not guaranteed coherent with `ReadFile`/`WriteFile`. For cached I/O on a local volume, the cache manager backs both with the same section, and the measurement agrees.

**Construction.** A standalone crate using only `std` and `memmap2` 0.9.11 (the version in `Cargo.lock`) reproduces the store's shape: `set_len`, a read-only `MmapOptions::offset().len().map()` per 64 MiB segment (Windows map offsets must be multiples of the 64 KiB allocation granularity), and 4 KiB positional writes (`seek_write` in a loop on Windows, `write_all_at` on Unix) whose every 8-byte word carries `(block << 32) | generation`.

| Check | Windows | Linux control |
|---|---|---|
| Write, then read the block through the map at once, same thread, random rewrites, the mapped handle | 0 stale of 2 000 000 | 0 of 2 000 000 |
| The same through a separately opened handle | 0 of 2 000 000 | 0 of 2 000 000 |
| `set_len` growth under a live map, then a new map of the tail, writes into both segments | 0 of 2 048 | 0 of 2 048 |
| 4 reader threads: no word older than the generation the writer published (Release/Acquire) after its write returned, 3 s | 0 of 52.5 M checks | 0 of 27.7 M |
| The same with 12 readers | 0 of 116.8 M checks | 0 of 51.4 M |
| Another process's map, ping-pong after each write | 0 of 50 000 | 0 of 50 000 |
| Another process maps the grown tail after `set_len` | 0 of 1 000 | 0 of 1 000 |

What this does not cover: remote files, which Microsoft excludes explicitly and the README already forbids; `FILE_FLAG_NO_BUFFERING`, which the store does not use; ReFS and Dev Drive, which were not tested.

## File semantics a port leans on

| Operation | Windows result |
|---|---|
| Rename a file while it is open, then `create_new` at the old path (the WAL seal) | works, and the renamed handle still writes |
| `set_len` shrinking an open, unmapped file (the seal trims preallocation) | works |
| `set_len` shrinking under a live mapping | `Err` 1224, `ERROR_USER_MAPPED_FILE`. An error, not the `SIGBUS` Unix gives, and I6 forbids it anyway |
| Remove a file another handle has open, or that is mapped; `create_new` at that path afterwards | works (std uses POSIX delete semantics) |
| `File::open(dir)` then `sync_all`, which is `wal::writer::sync_parent` today | `Err` 5, access denied, so **every WAL rollover would fail** |
| The directory opened with `FILE_FLAG_BACKUP_SEMANTICS`, read only, then `sync_all` | `Err` 5 |
| The same, read and write | works |
| `File::try_lock` from a second handle in the same process | refused (`WouldBlock`), as `flock` is |
| `try_lock` against a lock another process holds; that holder killed | refused; then free at once |

**Windows locks are mandatory, and `std`'s `try_lock` locks the whole file.** So while a database is open, any other process reading `LOCK` gets `Err` 33, `ERROR_LOCK_VIOLATION`. `LOCK` holds the 8-byte open epoch. Server snapshots already exclude `LOCK` as process-local, but a plain copy of the data directory does not. That is exactly what `crash_acknowledged.rs`'s `crash_image` does, and it is the one test that fails for this reason. The choice is open: lock a byte range past the end of the file with `LockFileEx` directly, keep the epoch in a file of its own, or have copies skip `LOCK`.

## NTFS zero-fills up to a far write unless the file is sparse

`set_len` on NTFS moves the end of file but not the valid data length. A write past the valid data length zero-fills the gap **synchronously**. The store grows shard files to whole 1 GiB segments, so this sits directly on the checkpoint path.

| Write into a 1 GiB `set_len` file | Windows, not sparse | Windows, `FSCTL_SET_SPARSE` | Linux |
|---|---|---|---|
| at 256 MiB: write / `sync_data` | 86.8 ms / 22.8 ms | 46 us / 4.2 ms | 43 us / 3.5 ms |
| at 512 MiB | 86.1 ms / 19.2 ms | 92 us / 8.6 ms | 41 us / 3.0 ms |
| at 1000 MiB | 177.9 ms / 41.3 ms | 38 us / 6.4 ms | 21 us / 3.2 ms |

Marking the shard file sparse when it is opened writable fixes this. Sparse files are also what a Windows `punch` needs: `FSCTL_SET_ZERO_DATA` deallocates only on a sparse file. Today `punch` is a no-op off Linux.

## yesno-core's own suite on Windows

**The scratch patch**, applied to a copy of the tree and nowhere else:

- `db/readers.rs`:
  - `File::try_lock` and `File::unlock` in place of the hand-declared `flock`;
  - `kill` and `errno` gated to Unix;
  - a Windows `pid_is_live`: `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)`, where `ERROR_INVALID_PARAMETER` means gone and any other failure means live, then `GetExitCodeProcess == STILL_ACTIVE`.
- `store/segment.rs` and `wal/writer.rs`: a `seek_write` loop for the positional write. Both currently return `Unsupported` off Unix.
- `sync_parent`: the backup-semantics, read-and-write open.
- Shard files opened writable are marked sparse.
- In the tests: the `st_blocks` test is gated to Unix, and the two corruption tests in `durability.rs` use seek plus write instead of `FileExt::write_at`.

**Result:**

- `cargo test -p yesno-core --all-features` gives **1 326 passed, 3 failed**, across 24 test binaries. That includes the proptest oracle, the roaring differential (byte identity), expression equivalence, allocation budgets, durability (62), crash matrix and manifest crash.
- The `LOCK` failure is the one described above.
- The other two are timing bounds. Both pass when run alone once shards are sparse, and both fail inside the full parallel run:
  - `a_gap_is_taken_between_shards_and_not_by_the_default_path` checkpoints four shards in about 2.3–2.6 s there, against 0.35 s for the whole test on Linux. Run alone on Windows the whole test takes 0.43 s.
  - `concurrent_commit_cost_is_measured_not_assumed` asserts the log peaks under 256 KiB.

| `concurrent_commit_cost` log peak | checkpoints in the window | peak |
|---|---|---|
| Windows, alone | 37 | 246 624 B |
| Windows, whole binary in parallel | 24–27 | 262 464 to 279 744 B |
| Linux, alone or in parallel | 96–107 | 243 864 to 245 304 B |

So **the bound has about 5% headroom even on Linux**, and a checkpoint three to four times slower crosses it. The likely contributors are `FlushFileBuffers`, measured at 4–41 ms against about 3 ms on Linux above, and Defender scanning the scratch directory. Neither was separated from the other: a Defender exclusion for the build directory was not added, because it changes the host's security settings.

## What a port would still have to do

- **In `yesno-core`, the changes above as real code.** Each needs a decision rather than just the scratch version:
  - the `LOCK` lock shape;
  - whether `pid_is_live` on Windows keeps the pid half of the liveness disjunction at all. No old Windows build without lock files exists, so the lock alone could be authoritative there;
  - a Windows `punch` via `FSCTL_SET_ZERO_DATA`.
- **Not tried yet:** the server crates on Windows (`yesno-server`, `yesno-server-utils`, `yesno-operator`, `yesno-datafusion`, `yesno-e2e`). With MSVC now installed their C build scripts (`ring`, `aws-lc-sys`, `zstd-sys`) can run there. `aws-lc-sys` may also want NASM or CMake.
- **Unix-only by design:**
  - `yesno-channel` and `yesno-plugin` (`SCM_RIGHTS` fd passing). The Windows analogue is sketched in `plugin-shape-performance.md`;
  - the server's Unix control socket (named pipe or loopback TCP on Windows);
  - `SIGHUP` certificate reload (no signal on Windows; a control RPC or a file watch instead);
  - the `0o600` checks on secret files (ACLs);
  - the LVM and EBS snapshot providers.
- **A Windows CI job** would have caught none of the above until now, as the 2026-09-18 macOS link failure shows. A type-check does not link, so the hand-declared `extern "C"` symbols resolve only when a test binary is built on the target.
