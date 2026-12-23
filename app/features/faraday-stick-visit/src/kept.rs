//! What the visit carries across a lock besides a waiting write: that a clean process looked at the
//! boot stick, so one still in after the lock opens Files on it, its first look not repeated
//! (`main`'s kept `stick-settings`, whose absence is its first look).

use faraday_kernel::{CarryName, CarryValue, Public};

/// "stick_visit.looked": not `any_mode`, as `main` kept nothing at a lock that changes the mode.
pub const LOOKED: CarryName = CarryName::new("stick_visit.looked", false, false);

/// The boot stick was looked at. Written only where it was.
#[derive(Public, CarryValue, Copy, PartialEq, Eq)]
pub struct Looked;
