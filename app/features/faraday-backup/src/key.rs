//! **Back up this key**, from a key's details (`docs/WALLETS.md` §13): the backup of the wallet
//! picked for the key, as it stands where one is under way, open on the seed's first item not done
//! and nothing ticked. Beside it, what Back up says of the backup under way to the screens that
//! cannot read it (`Facts::backups`): the seeds whose copy is checked, and the wallet left part
//! way.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::shared::Backups;
use faraday_kernel::{Ctx, FlowFx, View, WalletId};
use faraday_plan::Item;

use crate::state::Stage;
use crate::{BackUp, From, Out, Page};

/// Whether `wallet` has one key and its seed alone gives the wallet back: the one Back up this key
/// picks before a wallet of several keys.
#[must_use]
pub fn seed_gives_wallet(view: &View<'_>, wallet: WalletId) -> bool {
    view.session.wallet(wallet).is_some_and(|w| {
        let shape = crate::shape::shape_of(view, w);
        shape.keys == 1 && shape.words_alone()
    })
}

impl BackUp {
    /// Begin on `wallet` for the key `fp`: a backup of it under way is opened as it stands, any
    /// other begins anew; then the seed's first item not done, where it may open.
    pub(crate) fn begin_key(
        &mut self,
        wallet: WalletId,
        fp: Fingerprint,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackUp> {
        let fx = self.reopen_or_begin(wallet, From::Key(fp), cx);
        self.open_seed(fp);
        fx
    }

    /// The backup under way on `wallet`, its plan or its checklist, opens as it stands; with none
    /// one begins, from `from` (`main`'s `backup_first`).
    pub(crate) fn reopen_or_begin(
        &mut self,
        wallet: WalletId,
        from: From,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackUp> {
        let under_way = self.wallet() == Some(wallet)
            && !self.all_done()
            && self.quick().is_none()
            && cx.view.session.wallet(wallet).is_some();
        if under_way {
            // The wallet or a file may have been renamed since.
            self.files_reread(cx);
            FlowFx::<BackUp>::none().out(Out::Open(Page::Backup))
        } else {
            self.begin_told(wallet, from, cx)
        }
    }

    /// Opens the first item of key `fp`'s seed that is not done, where every item before it is.
    /// The plan and the quick paper backup keep their own screen.
    pub(crate) fn open_seed(&mut self, fp: Fingerprint) {
        if self.stage() != Stage::Checklist || self.quick().is_some() {
            return;
        }
        let seeds = 0..self.shape().seeds.len();
        let Some(seed) = seeds
            .into_iter()
            .find(|&i| self.fingerprint_of(i) == Some(fp))
        else {
            return;
        };
        let of_seed = |item: Item| match item {
            Item::Copy(i)
            | Item::Passphrase(i)
            | Item::Codex32(i)
            | Item::Parts(i)
            | Item::KefCode(i) => i == seed,
            Item::Vault(v) => {
                let part = faraday_kernel::vaults::Part::Seed(seed);
                self.want(v).iter().any(|n| n.part == part)
            }
            _ => false,
        };
        let first = self.rows().iter().position(|r| of_seed(r.item) && !r.done);
        if let Some(n) = first.filter(|&n| self.reachable(n)) {
            self.set_open(Some(n));
        }
    }

    /// The seeds whose copy by hand is made and checked ([`BackUp::copy_checked`]), and the
    /// wallet, while its checklist is not done.
    pub(crate) fn say_backups(&self, into: &mut Backups) {
        let Some(wallet) = self.wallet() else {
            return;
        };
        for i in 0..self.shape().seeds.len() {
            if self.copy_checked(i)
                && let Some(fp) = self.fingerprint_of(i)
            {
                into.add_copied(fp);
            }
        }
        if self.stage() == Stage::Checklist && !self.all_done() {
            into.add_part_way(wallet);
        }
    }

    /// Whether seed `i`'s copy by hand gives its key back as checked: its words in every form the
    /// plan copies them in and, for a key with a passphrase or an Electrum extension, that
    /// passphrase too. The words alone open another, empty wallet, so a passphrase the plan has no
    /// line to check on leaves the key not checked. (`main`'s `seed_copy_checked` went by the
    /// words alone.)
    pub(crate) fn copy_checked(&self, i: usize) -> bool {
        let done = |item: Item| self.rows().iter().any(|r| r.item == item && r.done);
        let passphrase = self.shape().seeds.get(i).is_some_and(|s| s.passphrase);
        done(Item::Copy(i)) && (!passphrase || done(Item::Passphrase(i)))
    }
}
