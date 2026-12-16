//! A feature of the app: the Starter's guide.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod page;
mod present;
mod state;
mod update;

use faraday_kernel::{CarryName, JobKind};
use faraday_port::values::Anchor;

pub use model::{Model, SheetModel};
pub use msg::{Msg, Out, Press};
pub use present::sheet;
pub use state::State;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct StarterGuide;

/// The kernel jobs this feature starts.
pub const JOBS: &[JobKind] = &[];
/// The entries this feature carries over a lock.
pub const CARRY: &[CarryName] = &[];
/// Where the page's scroll stands.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "starter_guide.Guide",
    n: 0,
};
/// Where the reading sheet's text scrolls.
pub(crate) const READING: Anchor = Anchor {
    scope: "starter_guide.Reading",
    n: 0,
};
/// Where the How blocks' kept heights are keyed.
pub(crate) const HOW: Anchor = Anchor {
    scope: "starter_guide.How",
    n: 0,
};
/// The section the reading sheet is to scroll to, registered at its place while drawing.
pub(crate) const TARGET: Anchor = Anchor {
    scope: "starter_guide.Target",
    n: 0,
};
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[SCROLL, READING, HOW, TARGET];

/// The id of the Cryptography sheet, which the Guide destination's first row opens: the blocks of
/// the computing actions the Starter performs (`docs/CRYPTO-LEARN.md` §8.4).
pub const HOW_ID: &str = "how";

/// The Starter's computing actions the Cryptography sheet shows, by their blocks' ids
/// (`docs/crypto/actions.toml`): the write of an image and the check of a boot file, which Make's
/// steps perform. A block is listed once its action is built here; the BitLocker recovery key's
/// is listed with the screen that reads it.
const HOW_IDS: [&str; 2] = ["starter-write", "starter-signed"];

/// The blocks of every computing action the Starter performs, each once. A lookup.
pub(crate) fn how_blocks() -> Vec<&'static faraday_guide::Block> {
    HOW_IDS
        .iter()
        .filter_map(|id| faraday_guide::how::block(id))
        .collect()
}

/// The Starter's guide pages, in the guide's order (`docs/guide/starter-*.md`).
pub const PLACES: &[&str] = &[
    "starter-home",
    "starter-make",
    "starter-stick",
    "starter-start",
    "starter-tools",
    "starter-templates",
    "starter-install",
    "starter-appearance",
];

/// What the reading sheet shows: a start guide, or a page of the Starter's own guide.
pub(crate) enum Reading {
    /// The Cryptography sheet: the How blocks of the Starter's computing actions.
    How,
    /// A start guide (`docs/guide/start/`), read by its id.
    Start(&'static faraday_guide::Page),
    /// A page of the Starter's own guide (`docs/guide/starter-*.md`), read by its place.
    Place(&'static faraday_guide::GuidePage),
}

/// The guide an id names: a start guide, else a page of the Starter's own guide; none for an id
/// that is neither.
pub(crate) fn reading(id: &str) -> Option<Reading> {
    if id == HOW_ID {
        return Some(Reading::How);
    }
    faraday_guide::start::page(id)
        .map(Reading::Start)
        .or_else(|| {
            let place = id.split('.').next().unwrap_or(id);
            faraday_guide::guide_page(place).map(Reading::Place)
        })
}
