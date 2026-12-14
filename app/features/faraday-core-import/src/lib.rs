//! A step-flow feature of the app: reading a Bitcoin Core wallet file from Files
//! (`main`'s `core_wallet/`). The file is untrusted input from the online side.
//! Section 09 §4.4: the `StepFlow` type in place of the unit struct, and its `Step`.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod pairs;
mod present;
mod result;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Msg, Out, Own, Press};
pub use result::Faulted;
pub use state::{CoreImport, Done, Sheet, State};
pub use update::{Answer, Refusal, Step, Toast, Verdict, WhyNotWhole};

/// The jobs the feature runs: the read of a chosen file.
pub const JOBS: &[JobKind] = &[update::READ];
/// The feature carries nothing across a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "core_import.CoreWallet",
        n: 0,
    },
    present::CONFIRM_HOLD,
];
