//! A feature of the app: the seed checks.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod account;
mod compare;
mod flow;
mod made;
mod model;
mod msg;
mod multisig_check;
mod path;
mod present;
mod setup_pick;
mod update;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use account::{ACCOUNTS, Account, coin};
pub use flow::{Answer, Flow, Step};
pub use made::Made;
pub use model::Model;
pub use msg::{Field, Msg, Out, Own, Press};
pub use present::Said;
pub use update::{Refusal, waits_for_the_stick};

/// The feature: one step flow (03 §9), so `Feature`, `Present` and `faraday_present::Page` come
/// from the runner and `ShowFlow`.
pub type SeedChecks = Flow;

/// The feature's state: the runner's, holding the flow.
pub type State = faraday_kernel::Flow<SeedChecks>;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The seed check page.
    SeedCheck,
    /// The multisig setup check page.
    MultisigCheck,
}

/// The view of the worksheet of a codex32 string checked, which keeps where it was panned to.
pub(crate) const CHECKED: Anchor = Anchor {
    scope: "seed_checks.SeedCheck",
    n: 2,
};

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "seed_checks.SeedCheck",
        n: 0,
    },
    Anchor {
        scope: "seed_checks.MultisigCheck",
        n: 1,
    },
    CHECKED,
];

#[cfg(test)]
mod parts_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod compare_tests;

#[cfg(test)]
mod multisig_tests;

#[cfg(test)]
mod screen_tests;

#[cfg(test)]
mod check_result_tests;
