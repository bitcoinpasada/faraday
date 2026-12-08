//! An open vault's keys under a slot (WALLETS §14, "An open vault's keys on the Keys card"): each
//! key record of an open vault that the session does not hold, under the vault's name. A press
//! loads that key with the passphrase its record stores and fills the slot; the vault stays open
//! and nothing in it changes. The flow holds no words: a row is the record's place, its
//! fingerprint and the vault's name.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{LoadVaultKey, VaultKeyRefusal};
use faraday_kernel::{FlowFx, FlowMsg, View};
use faraday_keys::vault::VaultId;
use faraday_text::Text;
use faraday_vault::records::field;

use crate::draft::Source;
use crate::msg::Own;
use crate::refusal::Refusal;
use crate::state::MakeWallet;

/// One key record of an open vault whose key the session does not hold. Nothing here is a secret.
pub(crate) struct VaultRow {
    pub(crate) vault: VaultId,
    pub(crate) record: usize,
    pub(crate) fingerprint: Fingerprint,
    /// The record's label, as the vault's own list names it; empty where it has none.
    pub(crate) label: Text,
    /// The name the vault shows: its label, else the file it was opened from.
    pub(crate) vault_name: Text,
}

/// The key records of the open vaults that the session does not hold, in the vaults' order, as
/// the vault owner read them (`vaults::Read::vault_keys`). Each fingerprint is listed once, under
/// the first vault that keeps it; a vault read at another version than the open one is left out
/// until the vault owner reads it again.
pub(crate) fn rows(view: &View<'_>) -> Vec<VaultRow> {
    let open = view.vaults.open();
    let mut out: Vec<VaultRow> = Vec::new();
    for read in view.vaults.vault_keys() {
        if !open.ids().any(|v| v == read.vault) || open.version(read.vault) != read.version {
            continue;
        }
        for key in &read.keys {
            let fingerprint = key.fingerprint;
            if view.session.keys().position(fingerprint).is_some()
                || out.iter().any(|o| o.fingerprint == fingerprint)
            {
                continue;
            }
            let label = open
                .records(read.vault)
                .get(key.record)
                .and_then(|r| r.public_text(field::KEY_LABEL))
                .unwrap_or("")
                .trim();
            out.push(VaultRow {
                vault: read.vault,
                record: key.record,
                fingerprint,
                label: Text::of(label),
                vault_name: read.name.clone(),
            });
        }
    }
    out
}

impl MakeWallet {
    /// Why the vault key `fp` is not offered for slot `slot`: no open vault keeps it unloaded, or
    /// a load is already on its way.
    pub(crate) fn vault_key_refusal(
        &self,
        slot: u8,
        fp: Fingerprint,
        view: &View<'_>,
    ) -> Option<Refusal> {
        if !self.slot_in(slot) || self.flight.loading {
            return Some(Refusal::NotOffered);
        }
        (!rows(view).iter().any(|r| r.fingerprint == fp)).then_some(Refusal::NotHeld)
    }

    /// A vault key pressed for slot `slot`: the session loads it from its record.
    pub(crate) fn load_vault_key(
        &mut self,
        slot: u8,
        fp: Fingerprint,
        view: &View<'_>,
    ) -> FlowFx<MakeWallet> {
        let Some(row) = rows(view).into_iter().find(|r| r.fingerprint == fp) else {
            return FlowFx::<MakeWallet>::none();
        };
        self.flight.loading = true;
        self.failed = None;
        let change = LoadVaultKey {
            vault: row.vault,
            record: row.record,
            fingerprint: row.fingerprint,
        };
        FlowFx::<MakeWallet>::none().change(change, slot, |slot, done| {
            FlowMsg::Own(Own::VaultLoaded(slot, done))
        })
    }

    /// The session's answer to a vault key loaded for slot `slot`: the key fills the slot, or the
    /// card says why it was not loaded.
    pub(crate) fn vault_key_loaded(
        &mut self,
        slot: u8,
        done: Result<Fingerprint, VaultKeyRefusal>,
    ) -> FlowFx<MakeWallet> {
        self.flight.loading = false;
        match done {
            Ok(fp) if !self.draft.built() && self.slot_in(slot) => {
                self.draft.set_slot(slot, Source::Here(fp));
                self.close_card_of(slot);
            }
            Ok(_) | Err(VaultKeyRefusal::Moving | VaultKeyRefusal::Stopped) => {}
            Err(VaultKeyRefusal::Gone) => self.failed = Some(Refusal::KeyGone(slot)),
            Err(VaultKeyRefusal::SelfTest) => self.failed = Some(Refusal::NotOffered),
            Err(VaultKeyRefusal::Keys(why)) => self.failed = Some(Refusal::Keys(why)),
        }
        FlowFx::<MakeWallet>::none()
    }
}
