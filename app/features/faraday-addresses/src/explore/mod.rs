//! Explore: a loaded key at any path (`main`'s `explore/`). The path is read by the derivation-path
//! parser and its purpose names the script; the extended public key, the public key and the
//! address at the path are worked out on the message that changes what they come from. The key's
//! secret, its extended private keys and an address's private key are each behind an eye, hidden
//! until it is pressed ([`shown`]). The path's account's addresses are listed and searched for one
//! typed ([`find`]).

pub(crate) mod find;
pub(crate) mod make;
pub(crate) mod page;
pub(crate) mod present;
pub(crate) mod shown;
pub(crate) mod state;
pub(crate) mod update;

use faraday_kernel::Public;
use faraday_port::values::Anchor;

pub use find::{Match, Step};
pub use present::ExploreModel;
pub use shown::Eye;
pub use state::Explore;

/// Where Explore's page scroll stands.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "addresses.ExploreScroll",
    n: 0,
};

/// Where the card beside the keys scrolls where it is taller than the pair.
pub(crate) const TILE_SCROLL: Anchor = Anchor {
    scope: "addresses.ExploreScroll",
    n: 1,
};

/// The presets, by purpose: BIP-84, 86, 49 and 44 receive address 0, and BIP-48's multisig account.
pub const PRESETS: [(&str, &str); 5] = [
    ("BIP-84", "84h/{c}h/0h/0/0"),
    ("BIP-86", "86h/{c}h/0h/0/0"),
    ("BIP-49", "49h/{c}h/0h/0/0"),
    ("BIP-44", "44h/{c}h/0h/0/0"),
    ("BIP-48", "48h/{c}h/0h/2h"),
];

/// Explore's three pages.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Tab {
    /// The derivation path page.
    Path,
    /// The address list page.
    Addresses,
    /// The search page.
    Find,
}

/// What a press on Explore's pages sends.
#[derive(Clone, PartialEq, faraday_present::Pressed)]
pub enum ExplorePress {
    /// The loaded key at this place.
    Key(u8),
    /// A row of the session pane at the left, which lists the keys Explore acts on: the key it
    /// names is the one Explore works on.
    Row(faraday_present::SessionPress),
    /// The preset at this place of `PRESETS`.
    Preset(u8),
    /// The script at this place of the four, for a path whose purpose names none.
    Script(u8),
    /// The path's last level up or down.
    Index(i8),
    /// Show this page.
    Page(Tab),
    /// The address list's chain: `false` receive, `true` change.
    Chain(bool),
    /// The address list's first index, a page of ten up or down.
    Step(i8),
    /// The search's depth at this place of `DEPTHS`.
    Depth(u8),
    /// Search, or stop the search under way.
    Search,
    /// Paste into the focused field.
    Paste,
    /// Show or hide the field this eye belongs to.
    Eye(Eye),
    /// Make a wallet at the explored account.
    Make,
    /// Open the wallet already made at the explored account.
    OpenWallet,
    /// Open the wallet this page made, the one its note names.
    OpenMade,
    /// The made wallet's note is done.
    MadeDone,
    /// The path's box: typing goes to it.
    PathBox(faraday_text_field::Press),
    /// The search's box: typing goes to it.
    QueryBox(faraday_text_field::Press),
    /// A key typed in the path's box, from the route the runtime sends keys through (04
    /// §12.6.7).
    PathKey(faraday_port::event::Typed),
    /// A key typed in the search's box, the same way.
    QueryKey(faraday_port::event::Typed),
    /// The value at the path, shown as a code on the QR sheet.
    Code(faraday_kernel::CodeOf),
}

#[cfg(test)]
mod tests;
