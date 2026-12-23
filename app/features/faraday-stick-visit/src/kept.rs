//! What the visit carries across a lock besides a waiting write: the last write's receipt, the
//! names the person gave, and that a clean process looked at the boot stick, so one still in after the lock opens Files on it, its first look not repeated
//! (`main`'s kept `stick-settings`, whose absence is its first look).

use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_text::Text;

/// "stick_visit.looked": not `any_mode`, as `main` kept nothing at a lock that changes the mode.
pub const LOOKED: CarryName = CarryName::new("stick_visit.looked", false, false);

/// The boot stick was looked at. Written only where it was.
#[derive(Public, CarryValue, Copy, PartialEq, Eq)]
pub struct Looked;

/// "stick_visit.receipt": what the last write wrote (`main`'s kept `receipt`), over the idle lock
/// too. Not `any_mode`, as [`LOOKED`].
pub const RECEIPT: CarryName = CarryName::new("stick_visit.receipt", false, false);

/// "stick_visit.renamed": the files For the stick the person renamed and no write has put on a
/// stick yet (`main`'s kept `renamed`). Not `any_mode`, as [`LOOKED`].
pub const RENAMED: CarryName = CarryName::new("stick_visit.renamed", false, false);

/// The new names.
#[derive(Public, CarryValue, PartialEq, Eq)]
pub struct Renamed(pub Vec<Text>);
