//! What the PSBTs waiting in Files spend from (`main`'s `lead_psbt`, `Session::spends_from` and
//! `spend_backup_psbt_kinds`): the wallet to choose where the session holds several, and the kind
//! one seed alone opens as. The session read each PSBT when it came into Files (`PsbtSeen`).

use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{FileKind, WalletSource, WalletView};
use faraday_kernel::{Ctx, FileId, FlowFx, View, WalletId};
use faraday_psbt::verify::PsbtSeen;

use crate::SpendBackup;
use crate::around::Around;
use crate::guess::{GuessWay, SINGLE};
use crate::opens::single;
use crate::tab::Question;

type Fx = FlowFx<SpendBackup>;

/// Costs a script derivation for each place stated. Whether the PSBT's first input spends from
/// `policy`.
fn spends(seen: &PsbtSeen, policy: &WalletPolicy, cx: &Ctx<'_>) -> bool {
    seen.first.as_ref().is_some_and(|(script, places)| {
        places.iter().any(|(change, index)| {
            policy
                .script_at(cx.compute, *change, *index)
                .is_ok_and(|made| made == *script)
        })
    })
}

/// The PSBT of Files to take first: the one with the fewest signatures, the first that came of
/// those (`main`'s `lead_psbt`).
fn lead<'v>(view: &View<'v>) -> Option<&'v PsbtSeen> {
    let session = view.session;
    session
        .inbox()
        .iter()
        .filter(|f| f.kind == FileKind::Psbt)
        .filter_map(|f| session.psbt_seen(f.id))
        .min_by_key(|seen| seen.sigs)
}

/// The PSBTs of Files that spend from the wallet of the card the tab was begun from, kept while
/// that wallet and those files stand.
pub(crate) struct CardPsbts {
    wallet: WalletId,
    /// Every PSBT of Files when it was worked out.
    of: Vec<FileId>,
    /// Those of them that spend from the wallet.
    pays: Vec<FileId>,
}

faraday_kernel::plain_at_lock!(CardPsbts);

impl SpendBackup {
    /// Costs a script derivation for each PSBT in Files and place stated, where the wallet or the
    /// files changed since. From a wallet's card, the PSBTs that spend from it are worked out for
    /// Bring to list (`main`'s `spends_from` in `bring`); on the walk-through none are.
    pub(crate) fn card_psbts_follow(&mut self, cx: &Ctx<'_>) {
        let wallet = self.wallet().filter(|_| self.from_card());
        let Some(w) = wallet.and_then(|id| cx.view.session.wallet(id)) else {
            self.card_psbts = None;
            return;
        };
        let session = cx.view.session;
        let psbts = session.inbox().iter().filter(|f| f.kind == FileKind::Psbt);
        let of: Vec<FileId> = psbts.map(|f| f.id).collect();
        if matches!(&self.card_psbts, Some(kept) if kept.wallet == w.id && kept.of == of) {
            return;
        }
        let pays = |id: &FileId| {
            session
                .psbt_seen(*id)
                .is_some_and(|seen| spends(seen, &w.policy, cx))
        };
        self.card_psbts = Some(CardPsbts {
            wallet: w.id,
            pays: of.iter().copied().filter(pays).collect(),
            of,
        });
    }

    /// Whether Bring lists this PSBT: every one on the walk-through, from a wallet's card the
    /// wallet's own.
    pub(crate) fn lists_psbt(&self, id: FileId) -> bool {
        true || !self.from_card()
            || self
                .card_psbts
                .as_ref()
                .is_some_and(|kept| kept.pays.contains(&id))
    }

    /// Costs a script derivation for each wallet held and place stated. The wallet to spend from is
    /// chosen when the session says which: the only one, or the one the PSBT waiting in Files
    /// spends from (`main`'s `spend_backup_choose_only`). Those `leaving` the session are none.
    pub(crate) fn choose_only(&mut self, leaving: &[WalletId], cx: &Ctx<'_>) {
        let wallets: Vec<&WalletView> = cx
            .view
            .session
            .wallets()
            .iter()
            .filter(|w| !leaving.contains(&w.id))
            .collect();
        self.wallet_comes_back(cx);
        let lead = lead(&cx.view);
        let pays = |w: &&&WalletView| lead.is_some_and(|seen| spends(seen, &w.policy, cx));
        let by_psbt = (wallets.len() > 1)
            .then(|| wallets.iter().find(pays))
            .flatten()
            .map(|w| w.id);
        let ids: Vec<WalletId> = wallets.iter().map(|w| w.id).collect();
        if let Some(id) = self.only(&ids, by_psbt) {
            self.choose(id);
        }
    }

    /// Costs a script derivation for each PSBT in Files and place stated. The transaction in Files
    /// that spends from the wallet: of several, the one with the fewest signatures, so a
    /// cosigner's signed copy never stands in for it (`main`'s `psbt_for`).
    pub(crate) fn psbt_for(&self, w: &WalletView, cx: &Ctx<'_>) -> Option<FileId> {
        let session = cx.view.session;
        session
            .inbox()
            .iter()
            .filter(|f| f.kind == FileKind::Psbt)
            .filter_map(|f| session.psbt_seen(f.id).map(|seen| (f.id, seen)))
            .filter(|(_, seen)| spends(seen, &w.policy, cx))
            .min_by_key(|(_, seen)| seen.sigs)
            .map(|(id, _)| id)
    }

    /// Costs an account key and a script derivation for each single-key kind. A transaction that
    /// came in with one seed and nothing else: the single-key wallet of the kind it spends from
    /// opens, its kind shown by the transaction, not guessed. It does not start the spend; Bring
    /// the transaction here finds it in Files.
    pub(crate) fn by_transaction(&mut self, file: FileId, cx: &Ctx<'_>) -> Fx {
        let a = Around::of(self, &cx.view);
        if a.ready || self.question(a.asked()) != Question::Anything {
            return Fx::none();
        }
        let Some(seed) = self.seed_held(&cx.view) else {
            return Fx::none();
        };
        let Some(seen) = cx.view.session.psbt_seen(file) else {
            return Fx::none();
        };
        let kind = SINGLE.into_iter().find(|kind| {
            single(*kind, seed, cx).is_some_and(|text| {
                faraday_intake::wallet::read_wallet(cx.compute, &text)
                    .is_ok_and(|policy| spends(seen, &policy, cx))
            })
        });
        let Some(kind) = kind else {
            return Fx::none();
        };
        self.shown_by_transaction();
        let way = GuessWay {
            kind,
            passphrase: false,
        };
        self.remake(way, Some(seed), cx)
    }

    /// Two seeds or more came in and no description did: the single-key wallet the first opened
    /// goes, and the wallet is asked for again. A wallet a file named stays (`main`'s
    /// `spend_backup_several_seeds`). Says the wallets that leave the session.
    pub(crate) fn several_seeds(&mut self, cx: &Ctx<'_>) -> Vec<WalletId> {
        let a = Around::of(self, &cx.view);
        if a.described || a.seeds_here < 2 {
            return Vec::new();
        }
        let worded = |w: &&WalletView| matches!(w.source, WalletSource::TypedWords);
        let gone: Vec<WalletId> = cx
            .view
            .session
            .wallets()
            .iter()
            .filter(worded)
            .map(|w| w.id)
            .collect();
        if self.wallet().is_some_and(|id| gone.contains(&id)) {
            self.drop_wallet();
        }
        self.not_everything();
        gone
    }
}
