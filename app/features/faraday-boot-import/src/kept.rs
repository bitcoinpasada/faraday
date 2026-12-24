//! What the boot import carries across a lock: that the boot stick was looked at (F328 point 6, "A
//! lock": the first look is not repeated), so the stick still in after one lists nothing and the
//! process after it holds nothing (`main`'s kept `stick-settings`, whose absence is its first
//! look).

use faraday_kernel::{CarryName, CarryValue, Public};

/// "boot_import.looked": that the boot stick was looked at.
pub const LOOKED: CarryName = CarryName::new("boot_import.looked", false);

/// The boot stick was looked at. Written only where it was.
#[derive(Public, CarryValue, Copy, PartialEq, Eq)]
pub struct Looked;
