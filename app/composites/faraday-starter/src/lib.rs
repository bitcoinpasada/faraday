//! The Starter's composite: home, install, appearance, templates, its guide, make-stick and start.
//! Section 09 §4.7: the composite's shape (06 §3.2, §4.2, §5.3).
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod frame;
mod model;
mod msg;
mod page;
mod present;
mod state;
mod update;

use faraday_kernel::{Carried, CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use frame::{Fill, close_offered, frame, name};
pub use model::{Body, Model, Over};
pub use msg::{Msg, Out, Press, Tool};
pub use present::{anchor, body, guide_key, over};
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`.
pub struct Starter;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The home page.
    Home,
    /// The make-stick flow: a task page, begun from Make's cards or Home.
    Make(faraday_make_stick::Page),
    /// The Make destination: a card for the Faraday stick and one for the Pi card.
    MakeCards,
    /// The start page.
    Start,
    /// The tools page.
    Tools,
    /// The print templates page.
    Templates(faraday_print_templates::Page),
    /// The guide page.
    Guide,
    /// The install page.
    Install(faraday_install::Page),
    /// The appearance page.
    Appearance,
    /// The about page.
    About,
    /// The transfer page.
    Transfer,
    /// The lock scope's own page, shown by its own `Nav`.
    Demo,
}

/// The jobs the area starts: none.
pub const JOBS: &[JobKind] = &[];
/// What the area keeps across a lock: nothing.
pub const CARRY: &[CarryName] = &[];
/// Where the Tools destination's scroll stands.
pub(crate) const TOOLS: Anchor = Anchor {
    scope: "starter.Tools",
    n: 0,
};
/// The sheet that asks for the hold before a received secret is saved.
pub(crate) const PLAIN: Anchor = Anchor {
    scope: "starter.Plain",
    n: 0,
};
/// Where that sheet's scroll stands.
pub(crate) const PLAIN_SCROLL: Anchor = Anchor {
    scope: "starter.Plain.Scroll",
    n: 0,
};
/// That sheet's hold.
pub(crate) const PLAIN_HOLD: Anchor = Anchor {
    scope: "starter.Plain.Hold",
    n: 0,
};
/// The anchors the area declares: the Tools and Make destinations' and the plain-save sheet's.
pub const ANCHORS: &[Anchor] = &[TOOLS, MAKE, PLAIN, PLAIN_SCROLL, PLAIN_HOLD];
/// Where the Make destination's scroll stands.
pub(crate) const MAKE: Anchor = Anchor {
    scope: "starter.Make",
    n: 0,
};

/// `--uninstall` (`docs/STARTER.md` §5.2): the first build opens on Installed with Uninstall
/// asked once.
pub fn ask_uninstall(carried: &mut Carried) {
    faraday_install::ask_uninstall(carried);
}
