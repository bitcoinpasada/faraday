//! The device composite: every feature of the device app that is not a shared owner.
//! Section 09 §4.6: the composite's shape (03 §6, 06 §3.1, §4.2).
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod after_pull;
mod asked;
mod badges;
mod camera;
mod find;
pub mod frame;
mod model;
mod msg;
mod page;
mod present;
mod published;
mod recording;
mod sheet;
mod state;
#[cfg(test)]
mod tests;
mod update;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use asked::{Area, Ask};
pub use badges::{NavBadges, Tab};
pub use camera::CameraChild;
pub use faraday_guide_sheet::GuideSheet;
pub use find::find_model;
pub use frame::FailedModel;
pub use model::{Body, Over};
pub use msg::{Msg, Out, Press};
pub use present::{Stays, anchor, body, notices, over};
pub use published::PublishedPress;
pub use state::State;
pub use update::Refusal;

/// The feature: `Feature`.
pub struct Device;

/// Its screens (06 §4.2): each a child's own page type.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page {
    /// The Home page.
    Home,
    /// A page of the keys area.
    Keys(faraday_keys_area::Page),
    /// A page of the wallets area.
    Wallets(faraday_wallets_area::Page),
    /// A page of the signing area.
    Signing(faraday_signing_area::Page),
    /// A page of the checks area.
    Checks(faraday_checks_area::Page),
    /// A page of the tools area.
    Tools(faraday_tools_area::Page),
    /// A page of the files area.
    Files(faraday_files_area::Page),
}

impl Page {
    /// New key's page, whose worksheet goes with it when it is left.
    #[must_use]
    pub fn is_new_key(&self) -> bool {
        matches!(self, Page::Keys(faraday_keys_area::Page::KeyGen))
    }

    /// Whether a stick arriving while the page is shown is taken by it, never by the stick visit:
    /// the backup flow, at any step (`main`'s `flow_stick_arrived`). The wallets area's page tells.
    #[must_use]
    pub fn takes_stick(&self) -> bool {
        matches!(self, Page::Wallets(w) if w.takes_stick())
    }

    /// Whether the page is a menu page, which has the one search: Home, Tools, Check, Wallets
    /// start and the wallets page beside it.
    #[must_use]
    pub fn has_search(&self) -> bool {
        matches!(
            self,
            Page::Home
                | Page::Checks(faraday_checks_area::Page::Check)
                | Page::Wallets(
                    faraday_wallets_area::Page::WalletsStart | faraday_wallets_area::Page::Wallets
                )
                | Page::Tools(faraday_tools_area::Page::Catalog)
        )
    }

    /// Whether a stick's visit begun on this page goes back to it once the stick is pulled: a
    /// flow a stick may be brought into midway (Create, Restore, Spend from a backup and Add a
    /// key, as `main` kept them; FLOWS, "Pulling the stick"). From any other page the person
    /// stays on Files.
    #[must_use]
    pub fn returns_after_visit(&self) -> bool {
        matches!(
            self,
            Page::Wallets(
                faraday_wallets_area::Page::Create
                    | faraday_wallets_area::Page::Restore
                    | faraday_wallets_area::Page::SpendBackup
            ) | Page::Keys(faraday_keys_area::Page::Entry)
        )
    }

    /// The page the Check destination opens.
    pub const CHECK: Page = Page::Checks(faraday_checks_area::Page::Check);
    /// The page the Wallets destination opens.
    pub const WALLETS: Page = Page::Wallets(faraday_wallets_area::Page::WalletsStart);
    /// The page the Files destination opens.
    pub const FILES: Page = Page::Files(faraday_files_area::Page::Files);
    /// The page the Tools destination opens.
    pub const TOOLS: Page = Page::Tools(faraday_tools_area::Page::Catalog);
}

/// The jobs the composite starts: none.
pub const JOBS: &[JobKind] = &[];
/// The values the composite carries over a lock: none.
pub const CARRY: &[CarryName] = &[];
/// The anchors the composite declares: none.
pub const ANCHORS: &[Anchor] = &[];
