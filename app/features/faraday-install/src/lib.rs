//! A feature of the app: the Starter's install.
//! Section 09 §4.4 and §4.6, §4.7: the feature's shape.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod model;
mod msg;
mod page;
mod present;
pub mod state;
mod update;

use faraday_kernel::{Carried, CarryName, CarryValue, JobKind, Public};
use faraday_port::bytes::Bytes;
use faraday_port::values::Anchor;

pub use model::Model;
pub use msg::{Msg, Out, Press};
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`, `Present` and `faraday_present::Page`.
pub struct Install;

/// Its screens (06 §4.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The Install page.
    Install,
}

/// The feature runs no job.
pub const JOBS: &[JobKind] = &[];
/// The feature carries nothing across a lock.
pub const CARRY: &[CarryName] = &[ASKED];

/// "install.asked": the Windows uninstall entry's command (`--uninstall`, `docs/STARTER.md`
/// §5.2) opens the window on Installed with Uninstall asked once. The product's root puts it in
/// the first build's carry; Install takes it at its start.
pub const ASKED: CarryName = CarryName::new("install.asked", true, false);

/// What the entry holds: nothing but that it is there.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Asked;

impl CarryValue for Asked {
    fn encode(&self) -> Bytes {
        Bytes::new(vec![1])
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        (bytes == [1]).then_some(Asked)
    }
}

/// `--uninstall`: the first build opens on Installed with Uninstall asked once.
pub fn ask_uninstall(carried: &mut Carried) {
    carried.put(ASKED, &Asked);
}
/// Where the page's scroll stands.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "install.Install",
    n: 0,
};
/// Each page and sheet (06 §4.2).
pub const ANCHORS: &[Anchor] = &[SCROLL];
