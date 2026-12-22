//! An open vault's keys under a slot (WALLETS §14, "An open vault's keys on the Keys card"): each
//! key record of an open vault that the session does not hold, drawn by the shared part
//! (`faraday_present::vault_keys`). A press loads that key with the passphrase its record stores
//! and fills the slot; the vault stays open and nothing in it changes. The flow holds no words.
//! A vault key pressed puts away the making on its slot.
//!
//! A load is a heavy job, so its answer can come late: it fills the slot only while that same load
//! is still out (`VaultLoad`, matched by its ticket). Any other fill or clear of that slot, a card
//! or the typed-xpub field opened on it, Make the wallet, Cancel and a lock void it, and the answer
//! is dropped: it fills nothing and closes nothing.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{LoadVaultKey, VaultKeyRefusal};
use faraday_kernel::{FileId, FlowFx, FlowMsg, Public, Ticket, View};
use faraday_present::vault_keys::row_of;

use crate::draft::Source;
use crate::msg::Own;
use crate::refusal::Refusal;
use crate::state::MakeWallet;

/// The locked vault of `file`, where Files holds one no open vault came from.
pub(crate) fn locked_vault<'v>(
    view: &View<'v>,
    file: FileId,
) -> Option<&'v faraday_kernel::vaults::FileKept> {
    view.vaults.files_kept().iter().find(|v| v.file == file)
}

/// A vault key's load, as it was asked: what its answer is matched against.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct VaultLoad {
    pub(crate) ticket: Ticket,
    pub(crate) slot: u8,
    pub(crate) fp: Fingerprint,
    /// What the slot held when the load was asked.
    pub(crate) before: Source,
}

/// What the answer to a vault key's load carries back: which load it answers.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct VaultAsk {
    pub(crate) ticket: Ticket,
    pub(crate) slot: u8,
    pub(crate) fp: Fingerprint,
}

impl MakeWallet {
    /// Why the vault key `fp` is not offered for slot `slot`: the wallet is made, no open vault
    /// keeps it unloaded, or a load is already on its way.
    pub(crate) fn vault_key_refusal(
        &self,
        slot: u8,
        fp: Fingerprint,
        view: &View<'_>,
    ) -> Option<Refusal> {
        if self.draft.built() {
            return Some(Refusal::Made);
        }
        if !self.slot_in(slot) || self.flight.load.is_some() {
            return Some(Refusal::NotOffered);
        }
        row_of(view, fp).is_none().then_some(Refusal::NotHeld)
    }

    /// A vault key pressed for slot `slot`: the session loads it from its record.
    pub(crate) fn load_vault_key(
        &mut self,
        slot: u8,
        fp: Fingerprint,
        view: &View<'_>,
    ) -> FlowFx<MakeWallet> {
        let Some(row) = row_of(view, fp) else {
            return FlowFx::<MakeWallet>::none();
        };
        let Some(before) = self.draft.slots.get(usize::from(slot)).cloned() else {
            return FlowFx::<MakeWallet>::none();
        };
        // The vault key is the person's choice for the slot over a cosigner's xpub being typed.
        if self.draft.xpub_slot == Some(slot) {
            self.close_xpub();
        }
        // And over the making on the slot, as a held key pressed puts it away.
        self.close_card_of(slot);
        let ticket = self.flight.loads.begin();
        self.flight.load = Some(VaultLoad {
            ticket,
            slot,
            fp,
            before,
        });
        self.failed = None;
        let change = LoadVaultKey {
            vault: row.vault,
            record: row.record,
            fingerprint: row.fingerprint,
            // Any key may be a new wallet's.
            wallet: None,
        };
        let ask = VaultAsk { ticket, slot, fp };
        FlowFx::<MakeWallet>::none().change(change, ask, |ask, done| {
            FlowMsg::Own(Own::VaultLoaded(ask, done))
        })
    }

    /// New wallet from this one: each of its keys that an open vault keeps and the session does
    /// not hold loads into its slot, one load after another (`main` 2eeaa102a).
    pub(crate) fn load_wanted(&mut self, view: &View<'_>) -> FlowFx<MakeWallet> {
        while self.flight.load.is_none() && !self.draft.built() && !self.flight.wanted.is_empty() {
            let (slot, fp) = self.flight.wanted.remove(0);
            let open = matches!(
                self.draft.slots.get(usize::from(slot)),
                Some(Source::Empty | Source::Later)
            );
            if !open || row_of(view, fp).is_none() {
                continue;
            }
            // Why a key before this one was left out is still said.
            let why = self.failed.take();
            let fx = self.load_vault_key(slot, fp, view);
            self.failed = why;
            return fx;
        }
        FlowFx::<MakeWallet>::none()
    }

    /// The load still out is void once the person chose another way for its slot: the slot holds
    /// anything other than what it held when the load was asked, or a card or the typed-xpub
    /// field is open on it. Its answer then fills nothing and closes nothing. Run after every
    /// message and notice.
    pub(crate) fn void_stale_load(&mut self) {
        let chosen = self.flight.load.as_ref().is_some_and(|l| {
            self.draft.slots.get(usize::from(l.slot)) != Some(&l.before)
                || self.card.as_ref().is_some_and(|c| c.slot == l.slot)
                || self.draft.xpub_slot == Some(l.slot)
        });
        if chosen {
            self.void_load();
        }
    }

    /// The load still out fills nothing: another way was chosen for its slot.
    pub(crate) fn void_load(&mut self) {
        self.flight.load = None;
        self.flight.loads.forget();
    }

    /// The session's answer to a vault key's load: the key fills the slot, or the card says why
    /// it was not loaded. An answer to a load no longer out (voided by `void_stale_load`,
    /// Cancel or a lock, or asked again since) is dropped.
    pub(crate) fn vault_key_loaded(
        &mut self,
        ask: VaultAsk,
        done: Result<Fingerprint, VaultKeyRefusal>,
    ) {
        // Matched before the ticket is taken, so a stale answer never uses up the live load's.
        let live = self
            .flight
            .load
            .as_ref()
            .is_some_and(|l| l.ticket == ask.ticket && l.slot == ask.slot && l.fp == ask.fp);
        if !live || !self.flight.loads.take(ask.ticket) {
            return;
        }
        self.flight.load = None;
        let slot = ask.slot;
        match done {
            Ok(fp) if fp == ask.fp && !self.draft.built() && self.slot_in(slot) => {
                let asked = self.pick_slot();
                self.draft.set_slot(slot, Source::Here(fp));
                // The key came by itself: a reason given for another slot still asked stands.
                if self.pick_slot() == asked
                    && let Some(reason) = self.failed.as_mut()
                {
                    reason.stands_on();
                }
            }
            Ok(_) | Err(VaultKeyRefusal::Moving | VaultKeyRefusal::Stopped) => {}
            Err(VaultKeyRefusal::Gone) => self.refuse(Refusal::KeyGone(slot)),
            Err(VaultKeyRefusal::SelfTest) => self.refuse(Refusal::NotOffered),
            Err(VaultKeyRefusal::Keys(why)) => self.refuse(Refusal::Keys(why)),
        }
    }
}
