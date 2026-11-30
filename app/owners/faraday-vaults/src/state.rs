use faraday_kernel::vaults;
use faraday_kernel::{AtLock, Carried, Ctx, Edits, Feature, Holds};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_text::Text;

use crate::summaries::Summaries;

/// A vault open now: its handle in the store, what names it and the file it came from.
#[derive(Clone, Debug)]
pub struct OpenVault {
    pub id: VaultId,
    /// The vault's identifier: the root group's UUID in hex.
    pub vault_id: [u8; 32],
    /// The file it was opened from.
    pub file: Text,
    /// The file's handle: View contents on that file shows this vault.
    pub source: faraday_kernel::FileId,
}

/// The open vaults, the store and the list of what is open. An open vault holds its records and
/// its key file's key: a lock closes every one and wipes them.
#[derive(Default)]
pub struct Open {
    pub(crate) store: OpenVaults,
    pub(crate) each: Vec<OpenVault>,
}

impl Open {
    /// The vaults open, in the order they opened.
    pub fn each(&self) -> &[OpenVault] {
        &self.each
    }

    /// Whether a vault is open.
    pub fn is_open(&self) -> bool {
        !self.each.is_empty()
    }
}

impl AtLock for Open {
    fn holds(&self) -> Holds {
        Holds {
            kept: !self.each.is_empty(),
            typed: false,
            session: false,
            asks_first: None,
        }
    }

    fn hide(&mut self) {}

    /// The open vaults are closed and wiped, and so is a made vault's key held in the store.
    fn at_lock(&mut self) {
        self.store.clear();
        self.each.clear();
    }
}

/// What the vault composite holds: each child's state and the open vaults.
#[derive(AtLock)]
pub struct State {
    #[lock(kept)]
    pub(crate) list: faraday_vault_list::State,
    #[lock(kept)]
    pub(crate) unlock: faraday_vault_unlock::State,
    #[lock(kept)]
    pub(crate) contents: faraday_vault_contents::State,
    #[lock(kept)]
    seal: faraday_vault_seal::State,
    #[lock(kept)]
    totp: faraday_totp::State,
    #[lock(kept)]
    gpg: faraday_gpg::State,
    /// The vaults open now, wiped at a lock.
    #[lock(kept)]
    pub(crate) open: Open,
    /// What is remembered of the vaults seen: public facts.
    #[lock(public)]
    pub(crate) summaries: Summaries,
}

impl State {
    pub(crate) fn start(carried: &mut Carried, cx: &Ctx<'_>) -> State {
        State {
            list: <faraday_vault_list::VaultList as Feature>::start(carried, cx).0,
            unlock: <faraday_vault_unlock::VaultUnlock as Feature>::start(carried, cx).0,
            contents: <faraday_vault_contents::VaultContents as Feature>::start(carried, cx).0,
            seal: <faraday_vault_seal::VaultSeal as Feature>::start(carried, cx).0,
            totp: <faraday_totp::Totp as Feature>::start(carried, cx).0,
            gpg: <faraday_gpg::Gpg as Feature>::start(carried, cx).0,
            open: Open::default(),
            summaries: Summaries::default(),
        }
    }
}

impl vaults::Read for State {
    fn open(&self) -> &OpenVaults {
        &self.open.store
    }

    fn current(&self) -> Option<VaultId> {
        self.contents.current()
    }

    fn edits(&self) -> Edits {
        Edits::NONE
    }
}
