//! The Starter on Windows (`docs/STARTER.md` §2, §4.3, §5.2, §7): disks and
//! volumes through their IOCTLs, the writer as the same file started
//! elevated, install per user, this computer's facts from the registry,
//! and the restarts.
//!
//! What Windows answers is read by modules with no Win32 call in them,
//! so they are tested on every system, against recorded answers
//! (`tests/windows/`):
//!
//! - [`disks`]: storage descriptors, geometry, partition layouts and
//!   volume extents, as the disks offered and refused.
//! - [`registry`]: this computer's facts (§7.1).
//! - [`elevated`]: the elevated writer's `--write` arguments.
//! - [`pipe`]: what the elevated writer reports over its pipe.
//! - [`boot_block`]: the boot file's bytes the window sends it over the
//!   same pipe.
//! - [`install`] and [`shortcut`]: install and uninstall as a plan of
//!   files and registry values.
//! - [`bitlocker`]: BitLocker's steps (§6, F49): the elevated copy's
//!   `--bitlocker` arguments, its verbs against WMI as recorded, and what
//!   it answers over its pipe.
//!
//! On Windows alone, `win` answers the asks, through the Win32 calls of `sys`.
#![cfg_attr(not(windows), allow(dead_code, reason = "there, the tests' alone"))]

pub(crate) mod bitlocker;
pub(crate) mod boot_block;
pub(crate) mod devices;
pub(crate) mod disks;
pub(crate) mod elevated;
pub(crate) mod install;
pub(crate) mod pipe;
pub(crate) mod registry;
pub(crate) mod shortcut;

#[cfg(windows)]
mod sys;
#[cfg(windows)]
mod win;

#[cfg(windows)]
pub(crate) use sys::{free_memory_mib, open_read_keeping_access_date};
#[cfg(windows)]
pub(crate) use win::*;
