//! A step-flow feature of the app: Spend and its review.
//! Section 09 §4.4: the `StepFlow` type in place of the unit struct, and its `Step`.
//!
//! This part holds the spend's model and rules: opening a PSBT, Review and its stops, signing
//! through the session's `Sign`, collecting other devices' signatures and finishing.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod collect;
mod fresh;
mod held;
mod kept;
mod kind;
mod model;
mod msg;
mod nonces;
mod open;
mod others;
mod outbox;
mod paths;
mod present;
mod problem;
mod read;
mod register;
mod review;
mod round;
mod spend;
mod state;
mod table;
mod txid;
mod update;
mod vault_keys;
mod warnings;
mod words;
mod work;

#[cfg(test)]
mod collect_tests;
#[cfg(test)]
mod finish_tests;
#[cfg(test)]
mod nonce_tests;
#[cfg(test)]
mod others_tests;
#[cfg(test)]
mod outbox_tests;
#[cfg(test)]
mod path_tests;
#[cfg(test)]
mod previous_tests;
#[cfg(test)]
mod register_tests;
#[cfg(test)]
mod review_tests;
#[cfg(test)]
mod round_tests;
#[cfg(test)]
mod rule_tests;
#[cfg(test)]
mod sign_tests;
#[cfg(test)]
mod source_tests;
#[cfg(test)]
mod tests;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use held::spends_from;
pub use kind::{Kind, Step, needed, opens_round};
pub use model::Model;
pub use msg::{Msg, Out, Own, Press};
pub use open::Open;
pub use paths::{NotAged, PathKey, PathView};
pub use problem::{Cause, NotOpened, Problem};
pub use read::{is_silent_payment_psbt, read_psbt, read_psbt_kept};
pub use register::{RegisterAsk, RegisterWhy, Said};
pub use review::{Stop, review_stop, sign_is_stopped};
pub use round::{NonceIs, NonceRow};
pub use spend::{Finished, Signing, Spending, Written};
pub use state::{Spend, State};
pub use table::{InRow, OutRow, Table, Whose};
pub use txid::TxidSays;
pub use update::{Answer, Refusal};
pub use vault_keys::NoVaultKey;
pub use warnings::warning_words;
pub use words::{scanned_name, shape_line};
pub use work::Work;

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock: the PSBT offered, across a move only.
pub const CARRY: &[CarryName] = &[kept::PSBT];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "spend.Spend",
        n: 0,
    },
    present::HOLD,
];
