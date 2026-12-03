# yesno-platform

`yesno-platform` holds the operating-system calls that
[`yesno-core`](../yesno-core/README.md) needs and the Rust standard library does
not offer, behind a safe interface:

- `StoreFile`, the page store's file: positional writes, growth that never
  shrinks the file, hole punching, and durability. On Windows, durability
  flushes only the ranges written since the last sync, because flushing a
  whole mapped file there costs in proportion to its mapped size.
- `lock::try_lock_exclusive`, the database lock. On Windows it locks one byte
  far past the end of the file, so the file's contents stay readable.
- `process::is_live`, whether a process id still names a running process.
- `fs::write_all_at` and `fs::sync_parent_dir`.

All Windows-specific code in the workspace's storage engine lives here. Every
`unsafe` block sits in the per-platform modules, at the foreign call it exists
for. Mapping a `StoreFile` stays the caller's responsibility: the
`StoreFile` documentation states what that caller owes.

The crate has no dependencies, and must keep none: `yesno-core` holds itself to
a dependency budget that counts everything this crate would pull in.

From the repository root:

```console
cargo test -p yesno-platform
cargo doc -p yesno-platform --no-deps
```
