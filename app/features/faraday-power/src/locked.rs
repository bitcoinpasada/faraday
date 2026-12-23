//! What the lock feature carries across a lock (05 §7.4, "what was locked"): whether the lock was
//! the idle timer's, and how long the device had been idle, so the Locked sheet and the idle
//! power-off count on from there (`main`'s `idle` entry, `memory/mod.rs:394`).

use faraday_kernel::{CarryName, CarryValue, Public};

/// "power.locked": not `any_mode`, so a lock that changes the mode starts the next build with
/// the plain asked lock (no idle time counted on).
pub const LOCKED: CarryName = CarryName::new("power.locked", false, false);

/// What was locked. A lock the person asked for writes no entry.
#[derive(Public, CarryValue, Copy, PartialEq, Eq)]
pub enum Locked {
    /// The idle timer, after this many milliseconds without input.
    Idle(u64),
}
