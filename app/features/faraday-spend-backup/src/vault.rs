//! The vault way in: a locked vault of Files unlocked from the tab, what an open vault holds
//! loaded over it, and what the tab does once the load is done (`main`'s `spend_backup_unlocked`,
//! `spend_backup_vault_loaded`). The vault owner unlocks and loads; the tab asks and follows.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::feature::VaultAsk;
use faraday_kernel::{Ctx, FileId, FlowFx, Public};
use faraday_present::vault_keys::{locked, only_seeds, to_load};

use crate::tab::{Came, Page, Route};
use crate::{Out, SpendBackup};

type Fx = FlowFx<SpendBackup>;

/// What the tab waits for of the vault owner. No secret.
#[derive(Public, Default)]
pub(crate) struct FromVault {
    /// The vault file whose Unlock was asked for here, until the tab is shown again.
    asked: Option<FileId>,
    /// A vault's load is done, and what it brought waits for the description on its way.
    came: bool,
    /// The wallet chosen left the session: its description opens again as the tab is shown.
    pub(crate) wallet_went: bool,
}

impl SpendBackup {
    /// Unlock: the vault of this file, while it is held and locked; the tab is shown again once it
    /// is open, or on Back.
    pub(crate) fn unlock(&mut self, file: FileId, cx: &Ctx<'_>) -> Fx {
        match locked(&cx.view).1.into_iter().find(|v| v.file == file) {
            Some(v) => {
                self.vault.asked = Some(file);
                Fx::none().out(Out::Vault(v.file, v.name, VaultAsk::UnlockAndBack))
            }
            None => Fx::none(),
        }
    }

    /// Load from an open vault: its Load sheet over the tab.
    pub(crate) fn load_from(&self, file: FileId, cx: &Ctx<'_>) -> Fx {
        match to_load(&cx.view).into_iter().find(|v| v.file == file) {
            Some(v) => Fx::none().out(Out::Vault(v.file, v.name, VaultAsk::LoadHere)),
            None => Fx::none(),
        }
    }

    /// The tab is shown. Back from the Unlock it asked for, with the vault open, the wallet comes
    /// from the vault from now on, and the vault's Load sheet offers what it holds. A wallet that
    /// left the session meanwhile opens again from its description.
    pub(crate) fn shown(&mut self, cx: &Ctx<'_>) -> Fx {
        let fx = if core::mem::take(&mut self.vault.wallet_went) {
            self.opens_itself(cx)
        } else {
            Fx::none()
        };
        let asked = self.vault.asked.take();
        let Some(file) = asked.filter(|f| cx.view.vaults.opened_from(*f).is_some()) else {
            return fx;
        };
        self.vault_unlocked();
        if self.open_page() == Page::Map {
            self.taken_from_files();
        }
        let files = cx.view.session.outbox().iter();
        let name = files
            .chain(cx.view.session.inbox())
            .find(|f| f.id == file)
            .map(|f| f.name.clone())
            .unwrap_or_default();
        fx.out(Out::Vault(file, name, VaultAsk::LoadHere))
    }

    /// Whether the files of Files open the wallet without having come in here: the wallet comes
    /// from a vault, and the open vaults hold seeds alone.
    pub(crate) fn vault_lacks_wallet(&self, cx: &Ctx<'_>) -> bool {
        self.route() == Some(Route::Vault)
            && cx.view.session.wallets().is_empty()
            && only_seeds(&cx.view)
    }

    /// The vault owner read what the open vaults keep: with nothing left to load and no wallet,
    /// the one description in Files opens by itself.
    pub(crate) fn vault_read(&mut self, cx: &Ctx<'_>) -> Fx {
        if self.vault_lacks_wallet(cx) && to_load(&cx.view).is_empty() {
            self.opens_itself(cx)
        } else {
            Fx::none()
        }
    }

    /// A load from a vault is done, with the tab on screen.
    pub(crate) fn vault_loaded(&mut self, cx: &Ctx<'_>) -> Fx {
        self.settle(cx);
        let fx = self.opens_itself(cx);
        self.vault.came = true;
        self.load_follows(cx);
        fx
    }

    /// Costs what `choose_only` costs. What a vault's load brought, once no description is on its
    /// way: with no wallet the seeds came in as seeds, and the next question asks for the rest;
    /// with one, the tab goes on to the money.
    pub(crate) fn load_follows(&mut self, cx: &Ctx<'_>) {
        if !self.vault.came || self.on_its_way() {
            return;
        }
        self.vault.came = false;
        if cx.view.session.wallets().is_empty() {
            let keys = cx.view.session.keys().all();
            let seeds: Vec<Fingerprint> = keys.map(|k| k.fingerprint).collect();
            for seed in seeds {
                self.came_in(Came::Seed(seed));
            }
        }
        // No wallet of typed words is held where the seeds came in, so none leaves.
        let leaving = self.several_seeds(cx);
        self.choose_only(&leaving, cx);
        self.onto_the_money(cx);
        self.settle(cx);
    }
}
