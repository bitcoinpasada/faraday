//! The files composite of the device app: Files, the file menu, the boot import, sticks coming and going, delete and zeroing.
//! Section 09 §4.6: the composite's shape (03 §6, 06 §4.2).
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod for_key;
mod inbox_load;
mod model;
mod msg;
mod names;
mod offers;
mod page;
mod panel;
mod potential;
mod potential_sheet;
mod potential_words;
mod present;
mod rename;
mod sheets;
mod state;
#[cfg(test)]
mod tests;
mod together_load;
mod update;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

/// "Remove the stick to keep working", while a stick stands in the way of the session.
pub use faraday_stick_visit::in_the_way;
pub use model::{Body, Model, Over};
pub use msg::{FilesPress, KeyFor, Msg, Out, Press, ReadBy};
pub use offers::{FiledFor, Offer};
pub use potential::Kind;
pub use present::{anchor, body, over};

/// The one offer a held file has as its row button in the session pane, with its words, for a
/// kind with one obvious next step (`main`'s `Offer::button`); `None` for any other file.
#[must_use]
pub fn row_button(
    state: &State,
    view: &faraday_kernel::View<'_>,
    file: &faraday_kernel::session::FileView,
) -> Option<(Offer, faraday_text::Text)> {
    let offer = offers::button(view, file, state.menus.spend.as_ref())?;
    Some((offer, offers::label(offer, 1)))
}
/// The offers of a held file's menu in Files that are built, likeliest first, each with its
/// words (what a held file's details in the session pane offer).
#[must_use]
pub fn menu(
    state: &State,
    view: &faraday_kernel::View<'_>,
    file: &faraday_kernel::session::FileView,
) -> Vec<(Offer, faraday_text::Text)> {
    let all = offers::beside_spend(
        offers::inbox(view, file),
        state.menus.spend.as_ref(),
        file,
        view.session.found(),
    );
    let n = all.len();
    all.into_iter()
        .filter(|o| o.routed())
        .map(|o| (o, offers::label(o, n)))
        .collect()
}

/// What a file of this kind is called in Files.
#[must_use]
pub fn kind_words(kind: faraday_kernel::session::FileKind) -> &'static str {
    present::kind_name(kind)
}
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`.
pub struct Files;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The files page.
    Files,
}

/// The jobs the area starts: none.
pub const JOBS: &[JobKind] = &[];
/// What the area keeps across a lock: the boot import's and the stick visit's.
pub const CARRY: &[CarryName] = &[
    faraday_boot_import::LOOKED,
    faraday_stick_visit::WRITE_WAITING,
    faraday_stick_visit::LOOKED,
    faraday_stick_visit::RECEIPT,
    faraday_stick_visit::RENAMED,
];
/// The Files page, the sheet over it that holds a file's menu, its Rename popup or its Details,
/// the wallet confirmation sheet of a wallet the Inbox's loader held back and the account sheet
/// of a Coldcard export it holds (06 §4.2); the page's scroll is keyed beside the page.
pub const ANCHORS: &[Anchor] = &[
    Anchor {
        scope: "files.Files",
        n: 0,
    },
    Anchor {
        scope: "files.FileSheet",
        n: 1,
    },
    Anchor {
        scope: "files.WalletSheet",
        n: 0,
    },
    Anchor {
        scope: "files.AccountSheet",
        n: 0,
    },
    Anchor {
        scope: "files.PotentialSheet",
        n: 0,
    },
    TILE_SCROLL,
    OWN_SCROLL,
    SCROLL,
    sheets::HOLD,
    sheets::SCROLL,
];

/// Where the tile's scroll stands beside the session pane on the wide layout.
pub(crate) const TILE_SCROLL: Anchor = Anchor {
    scope: "files.Files",
    n: 3,
};

/// Where In Faraday's scroll stands within its card, beside the stick's, where its content is
/// taller than the page.
pub(crate) const OWN_SCROLL: Anchor = Anchor {
    scope: "files.Files",
    n: 4,
};

/// Where the Files page's scroll stands, keyed in the motion store beside the page's own anchor.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "files.Files",
    n: 2,
};
