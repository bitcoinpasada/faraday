//! A vault item's **Save into {vault}** (`docs/BACKUP-FLOW.md` §10.2): what the plan puts in one of
//! its vaults (each seed, its passphrase where the plan keeps it there, the wallet's description
//! and a copy of the plan) written by the vault owner into the current open vault in one press.
//! The item is done once the vault took what the plan now puts in it; a refusal names the vault.

use faraday_kernel::vaults::{BackupRefused, BackupSave, read_vault, vault_tokens};
use faraday_kernel::{Ctx, FlowFx, Public, View};
use faraday_keys::vault::VaultId;
use faraday_present::keep::KeepAsk;
use faraday_text::Text;
use faraday_vault::records::kind;

use crate::msg::KeepPress;
use crate::{BackUp, Own, Refusal};

/// The sheet while it is up: the vault item whose Save into waits, and the seeds it asks about.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Keeping {
    /// The plan's vault.
    pub(crate) vault: usize,
    /// The name of the open vault saved into, as the sheet opened.
    pub(crate) into: Text,
    /// The seeds, each with what its record keeps.
    pub(crate) asks: Vec<KeepAsk>,
}

/// A Save into that waits for its answer: the plan's vault, what was sent and the identifier of the
/// open vault it was sent to.
pub(crate) type Saving = (usize, crate::checklist::Want, Option<[u8; 32]>);

/// An open vault Save into was pressed for in this backup, by its identifier.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct SavedInto {
    /// The vault's identifier.
    pub(crate) id: [u8; 32],
    /// The plan's vault it is, once the vault owner took the save.
    pub(crate) number: Option<usize>,
    /// What it held before this backup first sent a save to it (`faraday_kernel::vaults::vault_tokens`),
    /// so that a change of the plan after the lock never takes it out
    /// (`docs/BACKUP-FLOW.md` §15.8).
    pub(crate) before: Vec<Text>,
}

impl BackUp {
    /// Costs a PBKDF2 per key record of the vault, the first time in a backup. What open vault
    /// `vault` holds is kept as it is before the first save sent to it, whether or not that save
    /// is taken whole.
    fn note_before(&mut self, vault: VaultId, cx: &Ctx<'_>) -> Option<[u8; 32]> {
        let store = cx.view.vaults.open();
        let id = store.vault_id(vault)?;
        if self.saved_into().iter().any(|s| s.id == id) {
            return Some(id);
        }
        let network = cx.view.session.keys().network();
        let read = read_vault(store, cx.compute, network, vault, &|t| {
            faraday_intake::wallet::described(cx.compute, t)
        });
        let before = vault_tokens(store, vault, &read);
        self.saved_into_mut().push(SavedInto {
            id,
            number: None,
            before,
        });
        Some(id)
    }

    /// The open vault with identifier `id` took what the plan puts in its vault `v`: it is that
    /// vault, and no other of the plan's.
    fn is_vault(&mut self, v: usize, id: [u8; 32]) {
        for s in self.saved_into_mut().iter_mut() {
            if s.id == id {
                s.number = Some(v);
            } else if s.number == Some(v) {
                s.number = None;
            }
        }
    }

    /// The open vault a vault item saves into: the current one. This backup is begun outside a
    /// wallet's flow, which has no vault set up for a plan vault of its own.
    pub(crate) fn vault_target(view: &View<'_>) -> Option<VaultId> {
        view.vaults.current()
    }

    /// The name the vault Save into writes shows, while one is open.
    pub(crate) fn vault_target_name(view: &View<'_>) -> Option<Text> {
        let v = Self::vault_target(view)?;
        Some(view.vaults.name_of(v).cloned().unwrap_or_default())
    }

    /// Why Save into is not offered: no vault is open.
    pub(crate) fn vault_refusal(&self, view: &View<'_>) -> Option<Refusal> {
        // A vault open keeps the wallet's plan for the other key order: nothing is written into
        // any vault, whether or not it keeps the plan (`main` 4911dc5c9).
        if self.other_order() {
            return Some(Refusal::OtherKeyOrder);
        }
        Self::vault_target(view)
            .is_none()
            .then_some(Refusal::NoVaultOpen)
    }

    /// A Save into waits for its answer.
    pub(crate) fn vault_saving(&self) -> bool {
        self.saving_vault().is_some()
    }

    /// Costs a parse of the words of the vault's key records, per seed the plan puts there. Save
    /// into for plan vault `v`: a seed about to be saved with a codex32 set or a BIP-85 origin
    /// asks first, once in this backup, and the sheet's Save comes back here. Then the vault owner writes into the current vault each seed the
    /// plan puts there that the vault does not hold, the wallet where the plan puts it there, and
    /// the plan where the vault keeps a copy of it.
    pub(crate) fn vault_save(&mut self, v: usize, cx: &Ctx<'_>) -> Result<FlowFx<BackUp>, Refusal> {
        // Enter under the sheet answers nothing on it.
        if self.vault_saving() || self.keeping().is_some() {
            return Ok(FlowFx::<BackUp>::none());
        }
        if let Some(why) = self.vault_refusal(&cx.view) {
            return Err(why);
        }
        let vault = Self::vault_target(&cx.view).ok_or(Refusal::NoVaultOpen)?;
        let want = self.want(v).cloned().unwrap_or_default();
        let Some(wallet) = self.wallet().and_then(|id| cx.view.session.wallet(id)) else {
            return Err(Refusal::NoWallet);
        };
        let session = cx.view.session;
        let keys: Vec<_> = want
            .seeds
            .iter()
            .filter_map(|&(i, with)| {
                let fp = self.fingerprint_of(i)?;
                let id = session
                    .key_ids()
                    .into_iter()
                    .find(|&k| session.key(k).is_some_and(|k| k.fingerprint == fp))?;
                Some((id, fp, with))
            })
            .collect();
        let (store, held) = (cx.view.vaults.open(), session.keys());
        let unsaved: Vec<_> = keys
            .iter()
            .filter(|&&(_, fp, with)| {
                held.position(fp).is_some_and(|k| {
                    !store.records(vault).of(kind::KEY).any(|(i, r)| {
                        store.key_record_holds(cx.compute, held, vault, (i, r), k, with)
                    })
                })
            })
            .map(|k| k.1)
            .collect();
        let asks = self.keeps().asks(&cx.view, &unsaved);
        if !asks.is_empty() {
            let into = Self::vault_target_name(&cx.view).unwrap_or_default();
            self.keeping_mut().set(Some(Keeping {
                vault: v,
                into,
                asks,
            }));
            return Ok(FlowFx::<BackUp>::none());
        }
        let without = keys
            .iter()
            .flat_map(|k| self.keeps().left_out(k.1).into_iter().map(|n| (k.1, n)))
            .collect();
        let save = BackupSave {
            vault,
            keys,
            without,
            wallet: want.wallet.then_some(wallet.id),
            plan: want.plan.then(|| self.plan_save(wallet, cx)),
        };
        let id = self.note_before(vault, cx);
        self.set_saving_vault(Some((v, want, id)));
        Ok(FlowFx::<BackUp>::none().change(save, false, |_, done| {
            faraday_kernel::FlowMsg::Own(Own::VaultSaved(done))
        }))
    }

    /// A press on the sheet that asks what the seeds' records keep. Save goes on with the save that
    /// waited; Cancel saves nothing and the item stays to do.
    pub(crate) fn keep_press(&mut self, p: KeepPress, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        if self.keeping().is_none() {
            return none;
        }
        match p {
            KeepPress::Tick(i, n) => {
                if let Some(f) = self
                    .keeping_mut()
                    .as_mut()
                    .and_then(|k| k.asks.get_mut(i))
                    .and_then(|a| a.keeps.get_mut(n))
                {
                    f.1 = !f.1;
                }
                none
            }
            KeepPress::Cancel => {
                self.keeping_mut().put(None);
                none
            }
            KeepPress::Save => {
                let Some(k) = self.keeping_mut().take() else {
                    return none;
                };
                self.keeps_mut().answered(&k.asks);
                match self.vault_save(k.vault, cx) {
                    Ok(fx) => fx,
                    Err(why) => none.note(why),
                }
            }
        }
    }

    /// The vault owner's answer: the item is done with what was saved; a refusal is said, naming
    /// the vault, and the item stays to do.
    pub(crate) fn vault_saved(&mut self, done: Result<(), BackupRefused>) -> FlowFx<BackUp> {
        let Some((v, want, id)) = self.saving_vault().cloned() else {
            return FlowFx::<BackUp>::none();
        };
        self.set_saving_vault(None);
        match done {
            Ok(()) => {
                if want.plan {
                    self.edits_saved();
                    self.set_saved(true);
                }
                let marks = self.marks_mut();
                marks.vaults.retain(|(u, _)| *u != v);
                marks.vaults.push((v, want));
                if let Some(id) = id {
                    self.is_vault(v, id);
                }
                self.remark();
                FlowFx::<BackUp>::none()
            }
            Err(why) => FlowFx::<BackUp>::none().note(Refusal::VaultNotSaved(why)),
        }
    }
}
