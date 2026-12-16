//! A step-flow feature of the app: Make a new wallet.
//! Section 09 §4.4: the `StepFlow` type in place of the unit struct, and its `Step`.
//!
//! The wallet's kind, its quorum and a key for every slot, then the wallet the keys make. A key
//! is one the session holds, one made here on the Keys card (the making is the part
//! `faraday-key-making`) or a cosigner's account key whose origin is given; a bare xpub is
//! refused. The model, the rules and the refusals are here; the screens are `present`'s.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod arrive;
mod cards;
mod draft;
mod from;
mod kept;
mod keyfile;
mod keyout;
mod kind;
mod make;
mod model;
mod msg;
mod names;
mod present;
mod refusal;
mod slot_pass;
mod state;
mod steps;
#[cfg(test)]
mod tests;
mod update;
mod vault_keys;
mod ways;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use draft::{Made, Paths, SharesMade, SharesSet, Source};
pub use faraday_secrets::{read_key, read_keys};
pub use keyfile::{CosignerRefusal, XPUB_MOST, at_kind, key_for_slot, key_of_wallet, typed_key};
pub use kind::{
    LEAST_KEYS, MOST_ACCOUNT, MOST_KEYS, NewKind, OLD_SHARES_CODE, account_of, backup_form,
    backup_forms, bip87_of, from_kept_code, quorum_of,
};
pub use model::Model;
pub use msg::{KeyOut, Msg, Out, Own, Press, begins_a_making};
pub use refusal::{Refusal, Told};
pub use state::{MakeWallet, State};
pub use steps::{Answer, Step};
pub use ways::{Offer, SlotWay};

/// The feature runs no job.
pub const JOBS: &[JobKind] = &[];
/// What the feature carries across a lock: the cosigner offered, across a move only.
pub const CARRY: &[CarryName] = &[kept::COSIGNER];
/// Each page (06 §4.2).
pub const ANCHORS: &[Anchor] = &[Anchor {
    scope: "create.Create",
    n: 0,
}];
