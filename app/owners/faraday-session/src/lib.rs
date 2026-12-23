//! A shared owner (feature): the key store, wallets, what waits, Inbox and Outbox, the session's
//! randomness, keys held for backup (03 §7.1); impl session::Read.
//! Section 09 §4.4 and §4.5: the feature's shape, `impl shared::Owner` where it is a top state,
//! its `Press`; the vaults and the settings re-export the kernel's `Page`.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod aezeed;
mod compare;
mod files;
mod found;
mod held;
mod holds;
mod kef;
mod model;
mod msg;
mod node;
mod online;
mod page;
mod passphrase;
mod present;
mod random;
mod records;
mod search;
mod shares;
mod signing;
mod slip39_set;
mod state;
mod store;
mod timestamp;
mod together;
mod update;
mod vault_key;
mod wallets;
mod xprv_words;

#[cfg(test)]
mod tests;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Msg, Out, Press};
pub use present::{details, present_with};
pub use state::State;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Session;

/// The kinds of jobs the feature runs.
pub const JOBS: &[JobKind] = &[
    signing::SIGN,
    signing::SIGN_MESSAGE,
    update::PASS_CHECK,
    compare::COMPARE,
    passphrase::WITH_PASSPHRASE,
    kef::KEF_OPEN,
    kef::KEF_SEAL,
    kef::KEF_TIME,
    search::SEARCH,
    aezeed::AEZEED,
    node::NODE,
    held::HELD_HASH,
    vault_key::VAULT_KEY,
    online::MADE_ONLINE,
];
/// What the feature carries through a lock.
pub const CARRY: &[CarryName] = &[
    files::SECRET_OUT,
    files::PUBLIC_PICTURES,
    wallets::CHECKED,
    holds::COPIED,
];
/// Where each page and sheet remembers its scroll.
pub const ANCHORS: &[Anchor] = &[];
