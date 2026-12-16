//! The Starter's operating-system adapter: its answers, the facts it tells, and what it reads.

mod asks;
#[cfg(unix)]
mod boot;
#[cfg(unix)]
mod computer;
#[cfg(unix)]
mod devices;
#[cfg(unix)]
mod disks;
#[cfg(unix)]
mod finder;
#[cfg(unix)]
mod ids;
#[cfg(unix)]
mod image_finish;
#[cfg(unix)]
mod install;
#[cfg(unix)]
mod outside;
mod readings;
mod scratch;
#[cfg(unix)]
mod signed_boot;
#[cfg(unix)]
mod stick_layout;
#[cfg(unix)]
mod sticks;
#[cfg(unix)]
mod system;
mod windows;
#[cfg(unix)]
mod writer;
