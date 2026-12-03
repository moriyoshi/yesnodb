//! The operating-system calls `yesno-core` needs and `std` does not offer,
//! behind a safe interface.
//!
//! # Why this is a crate
//!
//! The Windows port of 2026-12-03 and 2026-12-04 put hand-declared `kernel32`
//! calls into three `yesno-core` modules, next to the `kill` and `fallocate`
//! calls the Unix side already declared there. Each was a small `unsafe` block
//! guarded by `cfg`, and together they scattered platform code through modules
//! whose subject is storage. On 2026-12-04 the maintainer asked for the Windows
//! compatibility part to live in one crate and for `yesno-core` to keep no
//! `unsafe` it does not really need. This crate is that move.
//!
//! What `yesno-core` keeps is `unsafe` that is the design rather than a
//! platform shim: the file mappings its zero-copy reads and its shared reader
//! table are built on, the SIMD intrinsics of its kernels, and calls into code
//! its JIT generated.
//!
//! # The interface
//!
//! - [`StoreFile`]: a page store's file. Positional writes, growth, hole
//!   punching and durability. On Windows the durability is the range flush that
//!   [`StoreFile`]'s own documentation explains; elsewhere it is `fdatasync`.
//! - [`fs`]: positional writes and the durable directory entry, for files that
//!   are not a page store.
//! - [`lock`]: the database's exclusive lock.
//! - [`process`]: whether a process id still names a running process.
//!
//! Every function here is safe. The one `unsafe` item in the interface is
//! the [`MappedViews`] trait, whose implementer vouches that the views it
//! hands [`StoreFile::sync`] are this file's own live mappings. Every `unsafe`
//! block is in the private per-OS modules, at the foreign call it exists for,
//! with its `SAFETY` comment, except the one in the Windows range flush that
//! relies on that trait's contract.
//!
//! # No dependencies
//!
//! `libc` and `windows-sys` would each have been the ordinary choice. They are
//! not taken because `yesno-core` holds its dependency count to a budget, which
//! `scripts/check-lean-core.sh` enforces, and that script exempts this crate
//! only because it adds nothing below itself. The cost is that each foreign
//! signature here is ours to get right: see `sys::unix`'s 64-bit `off_t`
//! assertion for the case that cost is real.
#![deny(unsafe_op_in_unsafe_fn)]

pub mod fs;
pub mod lock;
pub mod process;
mod store_file;
mod sys;

pub use store_file::{MappedViews, StoreFile, View};
