//! The device composite: every feature of the device app that is not a shared owner.
//! Section 09 §4.6: the composite's shape (03 §6, 06 §3.1, §4.2).
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod after_pull;
mod after_visit;
mod asked;
mod badges;
mod camera;
mod find;
pub mod frame;
mod gpg_ask;
mod home_scan;
mod jobs;
mod key_copy;
mod krux_contents;
mod landed;
mod model;
mod msg;
pub mod nav;
mod osk;
mod page;
mod present;
mod published;
mod recording;
mod seen;
mod sheet;
mod state;
mod step;
#[cfg(test)]
mod tests;
mod update;
mod wallet_key;
mod ways;

use faraday_kernel::{CarryName, JobKind, Public};
use faraday_port::values::Anchor;

pub use after_visit::AfterVisit;
pub use asked::{Area, Ask};
pub use badges::{NavBadges, Tab};
pub use camera::CameraChild;
pub use faraday_guide_sheet::GuideSheet;
pub use find::find_model;
pub use frame::FailedModel;
pub use gpg_ask::GpgAskPress;
pub use key_copy::Told;
pub use model::{Body, Over};
pub use msg::{Msg, Out, Press};
pub use osk::{Osk, OskAct};
pub use present::{Stays, anchor, body, notices, over};
pub use published::PublishedPress;
pub use sheet::Saved;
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
    /// Whether a key the root sends to the page (`Msg::Key`, a key with no field of its own
    /// route) may be secret: declared for every page with no default, so a new page is matched
    /// here before it builds. A page that holds any secret field says so; with a stick in, the
    /// device composite sends such a page no key (SECURITY-MODEL, "A stick plugged in while a
    /// vault is open"). A field with a route of its own declares itself (`KeyFn`).
    #[must_use]
    pub fn typing(&self) -> faraday_organisms::Typing {
        use faraday_keys_area::Page as K;
        use faraday_organisms::{PublicField as F, Typing as T};
        use faraday_signing_area::Page as S;
        use faraday_tools_area::Page as Tl;
        use faraday_wallets_area::Page as W;
        match self {
            Page::Home
            | Page::Checks(
                faraday_checks_area::Page::Check
                | faraday_checks_area::Page::SeedCheck
                | faraday_checks_area::Page::MultisigCheck,
            ) => T::Public(F::Search),
            Page::Keys(K::KeyGen | K::Randomness | K::Entry | K::KefTool | K::Convert) => {
                T::Private
            }
            Page::Keys(K::Vanity) => T::Public(F::Address),
            Page::Keys(K::Bip85) => T::Public(F::Number),
            Page::Wallets(W::Create | W::CoreWallet | W::Backup | W::SpendBackup) => T::Private,
            // The backup flow's sticks come in on its page, so it does not ask them out: its
            // passphrase and paperkey lines take their keys by routes of their own, declared secret.
            Page::Wallets(W::WalletsStart | W::Wallets | W::BackupFlow | W::Backups) => {
                T::Public(F::Name)
            }
            Page::Wallets(W::Restore | W::Explore | W::CheckAddress | W::Silent) => {
                T::Public(F::Address)
            }
            // The calculators: what they hash or count may be a seed or a passphrase.
            Page::Tools(Tl::Lightning | Tl::Tools) => T::Private,
            Page::Tools(Tl::Catalog) => T::Public(F::Search),
            Page::Tools(Tl::Invoice | Tl::OtsCheck) => T::Public(F::Message),
            Page::Signing(S::Decode | S::SignerCheck) => T::Private,
            Page::Signing(S::Spend | S::NonceCheck | S::Message | S::CheckMessage) => {
                T::Public(F::Message)
            }
            Page::Files(faraday_files_area::Page::Files) => T::Public(F::Name),
        }
    }

    /// New key's page, whose worksheet goes with it when it is left.
    #[must_use]
    pub fn is_new_key(&self) -> bool {
        matches!(self, Page::Keys(faraday_keys_area::Page::KeyGen))
    }

    /// Add a key's page, whose codex32 form's correction Back closes first.
    #[must_use]
    pub fn is_add_key(&self) -> bool {
        matches!(self, Page::Keys(faraday_keys_area::Page::Entry))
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
/// The values the composite carries over a lock: the sticks visited.
pub const CARRY: &[CarryName] = &[seen::SEEN];
/// The anchors the composite draws: its sheets over the areas' pages, and the page anchors of the
/// areas that name none of their own.
pub const ANCHORS: &[Anchor] = &[
    published::SCROLL,
    gpg_ask::SCROLL,
    published::HOLD,
    sheet::SCROLL,
    sheet::HOLD,
    present::SECRETS,
    present::FILES,
    present::TOOLS_CATALOG,
    present::TOOLS_TOOLS,
    present::TOOLS_LIGHTNING,
    present::TOOLS_INVOICE,
    present::TOOLS_OTS_CHECK,
    present::CHECKS_CHECK,
    present::CHECKS_SEED_CHECK,
    present::CHECKS_MULTISIG_CHECK,
    present::SIGNING_SPEND,
    present::SIGNING_DECODE,
    present::SIGNING_NONCE_CHECK,
    present::SIGNING_SIGNER_CHECK,
    present::SIGNING_MESSAGE,
    present::SIGNING_CHECK_MESSAGE,
];
