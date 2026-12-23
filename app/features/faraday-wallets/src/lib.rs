//! A feature of the app: the Wallets tab and cards.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod backup_row;
mod card;
mod chart;
mod electrum;
mod keycheck;
mod loose;
mod model;
mod msg;
mod node_sheet;
mod page;
mod present;
mod sheet;
mod state;
#[cfg(test)]
mod tests;
mod update;
mod vault_keys;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use chart::{Field, NoteChange, Say};
pub use model::Model;
pub use msg::{Act, Msg, Out, Press};
pub use present::page;
pub use sheet::{Sheet, chart_sheet};
pub use state::State;
pub use update::Refusal;

/// Which of the ways in this feature opens have their child built: a way in whose child is not
/// built is not drawn.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Ways {
    /// Whether Create a wallet is built.
    pub create: bool,
    /// Whether Restore a wallet is built.
    pub restore: bool,
    /// Whether Spend from a backup is built.
    pub spend_backup: bool,
    /// Whether Add a key is built.
    pub add_key: bool,
    /// Whether Make a new key is built.
    pub new_key: bool,
    /// Whether Back up is built: the card's Back up.
    pub backup: bool,
    /// Whether Check an address is built: the card's Check an address.
    pub check_address: bool,
    /// Whether Sign a message is built: the card's Sign a message.
    pub sign_message: bool,
    /// Whether Explore is built: the card's Explore its keys.
    pub explore: bool,
    /// Whether Spend is built: the card's Spend from this wallet.
    pub spend: bool,
}

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Wallets;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The Wallets start page, listing the ways in.
    WalletsStart,
    /// The list of the wallets held.
    Wallets,
}

/// Where the page's scroll stands, keyed in the motion store beside the page's own anchor.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "wallets.WalletsStart",
    n: 2,
};

/// Where the tile's scroll stands beside the session pane on the wide layout.
pub(crate) const TILE_SCROLL: Anchor = Anchor {
    scope: "wallets.WalletsStart",
    n: 3,
};

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "wallets.WalletsStart",
        n: 0,
    },
    Anchor {
        scope: "wallets.Wallets",
        n: 1,
    },
    Anchor {
        scope: "wallets.Chart",
        n: 4,
    },
    SCROLL,
    TILE_SCROLL,
    sheet::SHEET_SCROLL,
];
