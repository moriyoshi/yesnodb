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

**The byte-range shape was measured and works.** The construction: `LockFileEx(LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY)` on one byte at offset 2^63 - 1, through a hand-declared `extern "system"`. The results:

- A second handle in the same process is refused, so the lock is per handle, as `flock` is.
- It is free once the holder unlocks, drops the handle, or is killed. No delay was observable after a kill.
- While it is held, another process reads the 8-byte epoch and `std::fs::copy` copies the file.
- Under `std`'s whole-file lock the same read fails with `Err` 33.

**A refusal comes back as `Err` 33, not as `WouldBlock`.** `std` maps 33 to `WouldBlock` for its own `try_lock`. A hand-written lock must do the same, or `acquire_lock` reports a held database as `LockUnavailable` instead of `AlreadyOpen`.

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

So **the bound has about 5% headroom even on Linux**, and a checkpoint three to four times slower crosses it.

**Unmapped flushing is not the cause; mapped flushing is, as the next section shows.** The first version of this note guessed `FlushFileBuffers` from the 4–41 ms flushes in the zero-fill table. A second guess ruled flushing out from the measurement below, which used **unmapped** 64 MiB files, and that was wrong in the other direction. Each of `n` threads writes 4 KiB to its own unmapped 64 MiB file and calls `sync_data`, for 3 s:

| `n` | Windows p50 / p90 / p99 | Linux p50 / p90 / p99 |
|---|---|---|
| 1 | 0.84 / 1.37 / 2.24 ms | 3.50 / 4.06 / 4.31 ms |
| 4 | 3.22 / 3.61 / 8.08 ms | 5.72 / 6.11 / 7.01 ms |
| 16 | 4.13 / 4.38 / 9.16 ms | 5.89 / 6.35 / 7.29 ms |

**Defender is not the cause either.** With the user's agreement, `C:\yw` was excluded with `Add-MpPreference -ExclusionPath` for one set of runs, then removed again, and `Get-MpPreference` showed no exclusion afterwards. `TMP` and `TEMP` pointed at `C:\yw\tmp`, because the tests use `std::env::temp_dir()`. A baseline in the same place came first, so only Defender differed.

| Runs | `MsMpEng` CPU per run | `concurrency` checkpoints / peak | gap test, staggered against plain |
|---|---|---|---|
| baseline | 7–16 s | 20–23 / 270–276 KB | about 2.07 s against 2.29 s |
| `C:\yw` excluded | 0.2–1.8 s | 21–22 / 270–277 KB | about 2.0–2.3 s, still failing |

Two of the baseline runs reported two failures rather than one. Their names were not captured, and they did not recur in any later run.

## The cause: on Windows a flush walks the file's whole mapping

`FlushFileBuffers` on a file that has a live mapping costs in proportion to the **total mapped bytes of that file**. Concurrent flushes of mapped files serialize system-wide. Without a mapping, file length does not matter.

**Construction.** Each of `n` threads owns a non-sparse file and loops: a 4 KiB sequential write, then `sync_data`. The run lasts 3 s.

| File, mapping | `n` = 1 | `n` = 16 |
|---|---|---|
| 64 MiB, unmapped | 1 060/s, p50 0.81 ms | 4 014/s, p50 4.3 ms |
| 64 MiB, mapped | 847/s, p50 1.13 ms | 503/s, p50 31.7 ms |
| 256 MiB, mapped | 470/s, p50 2.06 ms | 129/s, p50 126 ms |
| 1 GiB, unmapped | 828/s, p50 1.0 ms | 3 848/s, p50 4.4 ms |
| 1 GiB, mapped | 299/s, p50 3.31 ms | 65/s, p50 248 ms |
| 4 GiB, unmapped | 1 136/s | 3 795/s |
| 4 GiB, mapped | 292/s, p50 3.34 ms | 65/s, p50 252 ms |

- On the aarch64 Linux host the 1 GiB mapped case runs at 3.6 / 5.9 ms p50, the same as unmapped. That host's fsync is simply slower than vienne's unmapped flush.
- **Linux on the same hardware rules the hardware out.** On WSL2 Ubuntu 24.04 on vienne (x86_64, ext4 on a VHDX on the same NVMe drive, Rust 1.100.1), mapping makes no difference:

  | WSL2 on vienne | `n` = 1 | `n` = 16 |
  |---|---|---|
  | 1 GiB, unmapped | 361/s, p50 2.60 ms | 2 800/s, p50 5.5 ms |
  | 1 GiB, mapped | 373/s, p50 2.59 ms | 2 790/s, p50 5.4 ms |
  | 4 GiB, mapped | 373/s | 2 763/s |

  The same run also repeated every coherence check, with 0 stale reads (175 M thread checks, 50 000 cross-process). So the mapped-flush cost belongs to Windows' cache and memory manager, not to the drive.
- The cost stopped growing between 1 GiB and 4 GiB. That was not investigated.
- The earlier sparse-versus-allocation matrix had suggested allocation. It was confounded: every arm there was a mapped 1 GiB file, so every arm collapsed to about 65/s at 16 threads, rewrites into allocated blocks of a non-sparse file included.

**This is what made checkpoints slow.** The page store maps 1 GiB segments, and `commit.run()` calls `sync_data` three times per shard checkpoint. With the scratch copy's `SEGMENT_SIZE` set to 64 MiB, the whole parallel lib run (**1 042 of 1 042**) and the `concurrency` binary (**15 of 15**) passed twice each on Windows. The concurrency test managed 85–88 checkpoints with a 244 KB peak, matching Linux's 96–107 and 244 KB.

**But smaller segments are not the fix.** One flushing thread, 1 GiB file:

| Durability step | `n` = 1 | `n` = 16 | Stale reads through the map |
|---|---|---|---|
| mapped, `sync_data` (today) | 293/s, p50 3.3 ms | 65/s, p50 252 ms | 0 |
| only a 64 MiB view mapped | 741–843/s, p50 1.2 ms | 503/s, p50 32 ms | 0 |
| **sixteen 64 MiB views** covering the file | 297/s, p50 3.3 ms | 64/s, p50 252 ms | 0 |
| writes and flush through a separately opened handle | 159/s, p50 6.2 ms | 34/s, p50 496 ms | 0 |
| `NtFlushBuffersFileEx( FLUSH_FLAGS_FILE_DATA_SYNC_ONLY )` | 301/s, p50 3.3 ms | 65/s, p50 249 ms | 0 |
| writes on a `FILE_FLAG_WRITE_THROUGH` handle, no flush | 17 223/s, p50 54 us | 68 482/s, p50 220 us | 0 |

- **The cost follows the file's total mapped bytes, not one view's**, so a production shard that has grown to 1 GiB pays the full cost whatever the segment size. The test suite's databases stay small, which is why 64 MiB segments made it pass.
- **Flushing through another handle is worse.** It seems to flush the same section and pay twice.
- **Data-sync-only flushing changes nothing.**
- **Write-through avoids the flush and stays coherent with the map**, but 54 us is quick for data to reach flash. Whether it is durable on this drive needs a power-loss test, not a timing.

So a Windows port's real design question is the durability path. Today it is three `FlushFileBuffers` per shard checkpoint on a mapped file. A port could make the page-store writes write-through, keeping a flush only where metadata changes (`set_len` growth), and verify that with a power-loss test. Or it could accept the cost and document that a Windows host checkpoints concurrently at roughly 65 flushes per second, machine-wide.

## Ways around the mapped flush

**Construction.** As above: a 1 GiB file, 4 KiB writes, and each step includes the write. The drive is a Kingston OM8TAP41024K1 NVMe. `Get-StorageAdvancedProperty` reports `IsDeviceCacheEnabled: True` and `IsPowerProtected: False`. `\PhysicalDisk(_Total)` write counters were sampled during each run, which shows whether a fast variant actually writes anything.

| Durability step | `n` = 1 | `n` = 16 | Device writes/s during the run |
|---|---|---|---|
| `sync_data` (today) | 299/s, p50 3.3 ms | 65/s, p50 252 ms | 602 |
| `NtFlushBuffersFileEx( FLUSH_FLAGS_FILE_DATA_ONLY )` | 387/s, p50 2.6 ms | 66/s | |
| `NtFlushBuffersFileEx( FLUSH_FLAGS_NO_SYNC )` | 383/s, p50 2.6 ms | 65/s | |
| `FlushViewOfFile` on the written 4 KiB of the read-only view | 37 547/s, p50 24 us | 328 880/s | 317 500, 4 KiB each |
| that, then `sync_data` on a small unmapped file on the same volume | 1 150/s, p50 0.79 ms | 7 207/s, p50 2.0 ms | 7 247 |
| the small file's `sync_data` alone, nothing written to it | 41 771/s, p50 22 us | 165 708/s | |
| writes on a `FILE_FLAG_WRITE_THROUGH` handle | 16 238/s, p50 55 us | 68 204/s, p50 220 us | 78 790 |
| the same, sparse, every write allocating a new cluster | 27 844/s, p50 28 us | 55 435/s | |

Every variant read back with 0 stale reads through the mapping.

What the table settles:

- **The cost is the data flush walking the mapped section, not the device cache flush.** The two `NtFlushBuffersFileEx` flags that leave out metadata or the device flush are just as slow at 16 threads.
- **`FlushViewOfFile` on a read-only view writes pages that `WriteFile` dirtied.** The counters show one 4 KiB device write per call. Range-limited, it never walks the rest of the mapping.
- **A drive cache flush through another, unmapped file is cheap.** The `FlushViewOfFile` route with it beats even an unmapped file's own flush (7 207/s against 3 848/s at 16).
- **An unproven point.** The 22 us for the small file's flush alone suggests NTFS may skip the device flush for a file with nothing dirty. A real implementation should dirty that file first (one byte), so the flush is certainly sent. A device flush covers every write that has completed, whatever file it went to, and `FlushViewOfFile` returns after its writes complete.

**Neither fast route makes NTFS metadata durable.** That means the valid data length and, on a sparse file, cluster allocation. If the valid data length never reached a write, a crash makes that write read back as zeroes. So a Windows design should keep metadata off the steady path: at growth, bring the valid data length to the new end (a one-time zero-fill; the cost per GiB is in the zero-fill table), then one `FlushFileBuffers`. After that every page-store write is a pure data overwrite. The cost is that the file is fully allocated: it has no holes, and `punch` returns no space on Windows.

On that basis the two candidates are:

1. **Write-through page-store writes, with no flush per checkpoint.** About 4 600 times the throughput of today's flushing at 16 threads. Windows sends these as FUA writes, and NVMe must honour FUA. Whether this drive's 55 us really reaches flash is not knowable from timings: it needs a power-loss test.
2. **Cached writes, then `FlushViewOfFile` over exactly the checkpoint's written ranges (the store knows them as `slab_writes` and the superblock), then one device flush through a dirtied small file.** About 110 times faster. It keeps cached writes, and its durability rests on documented flush primitives rather than on FUA.

## What a port would still have to do

- **In `yesno-core`.** Since 2026-12-03 these are real code: `try_lock`, the Windows `pid_is_live`, the positional writes, `sync_parent`, and the durability path. Still open:
  - ~~the `LOCK` lock shape~~: **DONE 2026-12-04**, the byte-range lock measured above. `acquire_lock` takes it on Windows only, and `yesno-core` passes 1 333 of 1 333 there;
  - whether `pid_is_live` on Windows keeps the pid half of the liveness disjunction at all. No old Windows build without lock files exists, so the lock alone could be authoritative there;
  - `punch` returns no space on Windows, by design: the durability path needs a file that is not sparse, and `FSCTL_SET_ZERO_DATA` deallocates only on a sparse one;
  - a power-loss test of the durability path, and a look at ReFS and Dev Drive;
  - **the durability path: DONE 2026-12-03** with the range flush. The module header of `store/segment.rs`, "Durability on Windows", was the design of record until 2026-12-04, when the code and the header moved to `yesno-platform/src/store_file/mod.rs`; see "Where the Windows code lives" below. With it, `yesno-core` passes 1 331 of 1 332 on Windows, and the one failure is `LOCK`. See the JOURNAL entry "The Windows page store flushes written ranges, not the file".
- **The server-side crates, checked on the host with MSVC.**
  - The C build scripts (`ring`, `aws-lc-sys`, `zstd-sys`) built with the VS 2022 Build Tools alone, no NASM or CMake.
  - `yesno-flight` and `yesno-datafusion` type-check clean on Windows, tests included.
  - `cargo test -p yesno-flight --all-features` passes **77 of 77** on Windows, on the scratch core above. That covers the in-process Flight server over TCP, write transactions, read-your-writes, ticket consistency and the reactor test.
  - `yesno-server`, `yesno-server-utils`, `yesno-operator` and `yesno-e2e` all stop in `yesno-channel`, which `yesno-server` reaches through its non-optional `yesno-plugin` dependency.
  - With both crates compiled empty on Windows (`#![cfg(unix)]` at the crate root, scratch only), `yesno-server` has **110 errors in 8 files**:

    | File | Errors | What it is |
    |---|---|---|
    | `local_transport.rs` | 52 | gRPC over a Unix socket with `SO_PEERCRED` (`ucred`, `uid_t`, `MSG_DONTWAIT`). A named pipe identifies its client differently (`GetNamedPipeClientProcessId`, impersonation) |
    | `plugin.rs`, plus 2 in `config.rs` and 1 in `lifecycle.rs` | 35 | the plugin channel; gate it off |
    | `control.rs` | 13 | the Unix control socket, plus `dev`/`ino` file identity (`GetFileInformationByHandle` on Windows) |
    | `sparse.rs` | 4 | `SEEK_HOLE`/`SEEK_DATA` hole-aware copying (`FSCTL_QUERY_ALLOCATED_RANGES` on Windows) |
    | `snapshot.rs` | 3 | `st_blocks` for allocated size (`GetCompressedFileSizeW`) |
    | `snapshot/ebs.rs` | 1 | `tokio::fs::symlink`; the provider is Linux by nature |

    Signal handling produced no error, so it is already gated. The binaries were not reached, because the library failed first.
- **Unix-only by design:**
  - `yesno-channel` and `yesno-plugin` (`SCM_RIGHTS` fd passing). The Windows analogue is sketched in `plugin-shape-performance.md`;
  - the server's Unix control socket (named pipe or loopback TCP on Windows);
  - `SIGHUP` certificate reload (no signal on Windows; a control RPC or a file watch instead);
  - the `0o600` checks on secret files (ACLs);
  - the LVM and EBS snapshot providers.
- **The library crates, measured together ( 2026-12-04 ).** Every workspace crate that does not reach `yesno-channel` builds and passes on Windows: `yesno-platform`, `yesno-core`, `yesno-arrow`, `yesno-wire`, `yesno-eval`, `yesno-opencl`, `yesno-flight`, `yesno-tantivy` and `yesno-datafusion`, **1 605 of 1 605** tests across 61 binaries on `vienne.local` at `62ec86d`, with Windows clippy clean under `--all-targets --all-features`. From a cold target directory on that 16-thread host, clippy took 89 s and the tests 343 s. CI's `windows` job runs these nine. From Linux, eight of them cross-check; `yesno-datafusion` does not, because `zstd-sys`'s build script compiles C for the target.
- **A Windows CI job** would have caught none of the above until now, as the 2026-09-18 macOS link failure shows. A type-check does not link, so the hand-declared `extern "C"` symbols resolve only when a test binary is built on the target.

## Where the Windows code lives ( 2026-12-04 )

Every Windows call, and every Unix call `std` does not offer, is in the `yesno-platform` crate, at the maintainer's request that the Windows compatibility part live in one crate and that `yesno-core` keep no `unsafe` it does not really need. The module paths above ( `db/readers.rs`, `store/segment.rs`, `wal/writer.rs`, `db/mod.rs` ) describe where each piece was written; today:

- `yesno_platform::StoreFile`: the page store's file, with the range flush ( `store_file/range_flush.rs` ), hole punching and growth. The store hands it its segments through the `unsafe trait MappedViews`.
- `yesno_platform::lock::try_lock_exclusive`: the one-byte `LockFileEx` lock on `LOCK`.
- `yesno_platform::process::is_live`: `OpenProcess` / `kill`.
- `yesno_platform::fs`: the positional write and the directory sync with `FILE_FLAG_BACKUP_SEMANTICS`.

The three Windows durability tests moved with the code and run over a whole-file mapping instead of segments. The crate has no dependencies; `scripts/check-lean-core.sh` exempts it from the core's budget only while that holds.


## Disk cost per shard: 8 MiB segments on Windows ( 2026-12-04 )

The durability path needs the shard file fully allocated, and the store grows it in whole `SEGMENT_SIZE` steps. At 1 GiB that made **every shard of every database cost 1 GiB of disk from creation**, which the module header's "fully allocated wherever it has grown" did not spell out. The first run of the `windows` CI job found it: three `db::tests` failed in `Db::open` with "shard file I/O error", because the runner's disk ran out.

**Measured on `vienne.local`**, by sampling C:'s free space every 50 ms during the run:

| Run, 4 test threads | Peak disk |
|---|---|
| `yesno-core --lib`, 1 GiB segments | 43.2 GB |
| `yesno-core` and `yesno-platform`, every binary, 8 MiB segments | 1.52 GB |

Sampling the largest temp files showed every shard file at exactly 1.00 GB, including those of tests that write a few kilobytes.

**The fix is `SEGMENT_SIZE` = 8 MiB on Windows**, still 1 GiB elsewhere. It is `yesno-platform`'s `VDL_STEP`, so growth and the padding write cross the same boundaries. I6 is unchanged: growth still pushes new segments and never remaps one. A writable open now rounds the file up to a whole segment first, because a shard written on Windows and copied to Linux would otherwise map its last 1 GiB segment short, forever.

**Checkpoint cost, measured rather than assumed.** Growth marks the metadata dirty and forces a full flush, so 8 MiB growth could add a full flush per 8 MiB on top of the valid-data-length crossings. One shard, 64 rounds of 1 000 keys with an 8 KiB bitmap each, then a checkpoint, alternating the builds (`.agents-workspace/tmp/growbench`):

| `SEGMENT_SIZE` | Wall time | Checkpoint total | p50 | File at the end |
|---|---|---|---|---|
| 8 MiB | 23.63 s, 23.85 s | 3 308 ms, 3 361 ms | 53.5, 54.0 ms | 512 MiB |
| 1 GiB | 23.79 s, 23.76 s | 3 410 ms, 3 427 ms | 55.1, 55.9 ms | 1 024 MiB |

No difference beyond noise at this size. Not measured: many shards checkpointing at once, where a full flush costs far more ( "The cause" above ), and shards past a few hundred MiB, where each full flush walks more mapped bytes.
