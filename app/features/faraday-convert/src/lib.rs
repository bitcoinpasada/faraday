//! A step-flow feature of the app: Convert a seed.
//! Section 09 §4.4: the `StepFlow` type in place of the unit struct, and its `Step`.
//!
//! A loaded key written in another standard, the same wallet: every conversion is
//! `faraday-keys`' and reads its result back first (a SeedQR once more through the scanner's
//! decoder); this flow holds the result until it is left or the session locks.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod entry;
mod make;
mod model;
mod msg;
mod present;
mod save;
mod set;
mod state;
mod taken;
mod target;
#[cfg(test)]
mod tests;
mod update;
mod value;
mod vault_key;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use faraday_bip::keys::Fingerprint;
pub use model::Model;
pub use msg::{Msg, Out, Own, Press};
pub use set::{SetAct, SetState, facts_of};
pub use state::{Convert, Entry, Failed, State};
pub use target::{NotOffered, Slip, Target, What, makes, offered, rows};
pub use update::{Answer, NoAezeed, Refusal, Said, Step};
pub use vault_key::{NoVaultKey, VaultKeyRow};

/// The background jobs this feature runs: none.
pub const JOBS: &[JobKind] = &[];
/// The names this feature carries across a lock: none.
pub const CARRY: &[CarryName] = &[];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "convert.Convert",
    n: 0,
}];
