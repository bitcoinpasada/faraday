//! The shared owners: the session, the vaults and the settings, read through `View`'s traits and
//! changed only by a change sent to its owner (03 §7).

use faraday_bip::keys::Network;
use faraday_keys::Keys;
use faraday_keys::vault::{OpenVaults, VaultId};

use crate::cx::Edits;
use crate::feature::Feature;
use crate::handle::{KeyId, WalletId};
use crate::message::Public;

pub mod backups;
pub mod held;
pub mod session;
pub mod settings;
pub mod silent;
pub mod vaults;

pub use backups::Backups;
pub use held::HeldFiles;

/// Gives a change's own type its `From` into `AnyChange` (its owner's variant of the owner's
/// `Change`) and its `shared::Change`: `take` reads the owner's `Done` variant of the same name,
/// and `fault` is the answer a change gets when its owner could not answer (03 §7.3).
macro_rules! change {
    ($owner:ident, $change:ident => $done:ty, $fault:expr) => {
        impl From<$change> for $crate::shared::AnyChange {
            fn from(change: $change) -> $crate::shared::AnyChange {
                $crate::shared::AnyChange::$owner(self::Change::$change(change.into()))
            }
        }

        impl $crate::shared::Change for $change {
            type Done = $done;

            fn take(done: $crate::shared::Done) -> Result<Self::Done, $crate::shared::Done> {
                match done {
                    $crate::shared::Done::$owner(self::Done::$change(done)) => Ok(done),
                    other => Err(other),
                }
            }

            fn fault() -> Self::Done {
                $fault
            }
        }
    };
}
pub(crate) use change;

/// Every change's own type implements this; the mirror of `port::Request`.
pub trait Change: Into<AnyChange> {
    /// The answer to the change.
    type Done;
    /// Takes the answer to this change from a reply, or gives it back.
    #[expect(
        clippy::result_large_err,
        reason = "the kernel's enums carry the domain's real types, which differ in size; a value is moved once"
    )]
    fn take(done: Done) -> Result<Self::Done, Done>;
    /// The answer a wrong kind of reply stands for.
    fn fault() -> Self::Done;
}

/// A change to any shared owner.
#[expect(
    clippy::large_enum_variant,
    reason = "the kernel's enums carry the domain's real types, which differ in size; a value is moved once"
)]
pub enum AnyChange {
    /// A change to the session.
    Session(session::Change),
    /// A change to the vaults.
    Vaults(vaults::Change),
    /// A change to the settings.
    Settings(settings::Change),
}

/// An answer from any shared owner.
#[expect(
    clippy::large_enum_variant,
    reason = "the kernel's enums carry the domain's real types, which differ in size; a value is moved once"
)]
pub enum Done {
    /// An answer from the session.
    Session(session::Done),
    /// An answer from the vaults.
    Vaults(vaults::Done),
    /// An answer from the settings.
    Settings(settings::Done),
}

/// What a shared owner says came, went or changed; broadcast as `Notice::Shared`.
pub enum Changed {
    /// A change the session reports.
    Session(session::Changed),
    /// A change the vaults report.
    Vaults(vaults::Changed),
    /// A change the settings report.
    Settings(settings::Changed),
}

/// Minted by the runtime, as `AskId` is.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct ChangeId {
    /// The build of the lock scope the change was made in.
    pub generation: u32,
    /// The change's number in that build.
    pub n: u32,
}

/// A shared owner: its `Msg` can carry a change it is given.
pub trait Owner: Feature {
    /// Makes the message that carries a change given to the owner.
    fn given(id: ChangeId, change: AnyChange) -> Self::Msg;
}

pub use settings::Settings;

/// The empty readers (A19): what a part is lent where it has no session or vaults to read, and
/// what an owner is lent in its own slot (05 R13, R26). It holds nothing and changes never.
pub struct Empty {
    keys: Keys,
    open: OpenVaults,
}

impl Empty {
    /// Makes an empty set.
    pub fn new() -> Empty {
        Empty {
            // It is only ever read, never handed a key: told the self-test has not passed, it
            // admits none.
            keys: Keys::on(Network::Mainnet, false),
            open: OpenVaults::default(),
        }
    }
}

impl Default for Empty {
    fn default() -> Empty {
        Empty::new()
    }
}

impl session::Read for Empty {
    fn keys(&self) -> &Keys {
        &self.keys
    }

    fn key(&self, _id: KeyId) -> Option<session::KeyView<'_>> {
        None
    }

    fn wallets(&self) -> &[session::WalletView] {
        &[]
    }

    fn wallet(&self, _id: WalletId) -> Option<&session::WalletView> {
        None
    }

    fn waiting(&self) -> &[session::WaitingItem] {
        &[]
    }

    fn inbox(&self) -> &[session::FileView] {
        &[]
    }

    fn outbox(&self) -> &[session::FileView] {
        &[]
    }

    fn seeded(&self) -> bool {
        false
    }

    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

impl vaults::Read for Empty {
    fn open(&self) -> &OpenVaults {
        &self.open
    }

    fn current(&self) -> Option<VaultId> {
        None
    }

    fn edits(&self) -> Edits {
        Edits::NONE
    }
}
