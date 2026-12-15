//! A vault item's **Save into {vault}** (`docs/BACKUP-FLOW.md` §10.2): what the plan puts in one of
//! its vaults (each seed, its passphrase where the plan keeps it there, the wallet's description
//! and a copy of the plan) written by the vault owner into the current open vault in one press.
//! The item is done once the vault took what the plan now puts in it; a refusal names the vault.

use faraday_kernel::vaults::{BackupRefused, BackupSave};
use faraday_kernel::{Ctx, FlowFx, View};
use faraday_text::Text;

use crate::{BackUp, Own, Refusal};

impl BackUp {
    /// The open vault a vault item saves into: the current one. This backup is begun outside a
    /// wallet's flow, which has no vault set up for a plan vault of its own.
    pub(crate) fn vault_target(view: &View<'_>) -> Option<faraday_keys::vault::VaultId> {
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

    /// Save into for plan vault `v`: the vault owner writes into the current vault each seed the
    /// plan puts there that the vault does not hold, the wallet where the plan puts it there, and
    /// the plan where the vault keeps a copy of it.
    pub(crate) fn vault_save(&mut self, v: usize, cx: &Ctx<'_>) -> Result<FlowFx<BackUp>, Refusal> {
        if self.vault_saving() {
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
        let keys = want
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
        let save = BackupSave {
            vault,
            keys,
            wallet: want.wallet.then_some(wallet.id),
            plan: want.plan.then(|| self.plan_save(wallet, cx)),
        };
        self.set_saving_vault(Some((v, want)));
        Ok(FlowFx::<BackUp>::none().change(save, false, |_, done| {
            faraday_kernel::FlowMsg::Own(Own::VaultSaved(done))
        }))
    }

    /// The vault owner's answer: the item is done with what was saved; a refusal is said, naming
    /// the vault, and the item stays to do.
    pub(crate) fn vault_saved(&mut self, done: Result<(), BackupRefused>) -> FlowFx<BackUp> {
        let Some((v, want)) = self.saving_vault().cloned() else {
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
                self.remark();
                FlowFx::<BackUp>::none()
            }
            Err(why) => FlowFx::<BackUp>::none().note(Refusal::VaultNotSaved(why)),
        }
    }
}
