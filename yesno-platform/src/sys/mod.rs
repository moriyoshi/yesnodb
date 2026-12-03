//! The per-OS implementations. Every `unsafe` block in the crate is in here.
//!
//! Each module exports the same set of functions; the public modules call them
//! without any `cfg` of their own.

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub(crate) use unix::*;

#[cfg(windows)]
pub(crate) mod windows;
#[cfg(windows)]
pub(crate) use windows::*;

#[cfg(not(any(unix, windows)))]
mod other;
#[cfg(not(any(unix, windows)))]
pub(crate) use other::*;
