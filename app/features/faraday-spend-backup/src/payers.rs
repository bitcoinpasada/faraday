//! What the PSBTs waiting in Files spend from (`main`'s `lead_psbt`, `Session::spends_from` and
//! `spend_backup_psbt_kinds`): the wallet to choose where the session holds several, and the kind
//! one seed alone opens as. The session holds the files, so each PSBT is read as a change it
//! answers, and only what its first input states is kept.

use faraday_bip::bitcoin::ScriptBuf;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{FileKind, ReadFile, WalletSource, WalletView};
use faraday_kernel::{Ctx, FileId, FlowFx, FlowMsg, Ticket, WalletId, plain_at_lock};
use faraday_port::bytes::Bytes;

use crate::around::Around;
use crate::guess::{GuessWay, SINGLE};
use crate::opens::single;
use crate::tab::{Came, Question};
use crate::{Own, SpendBackup};

type Fx = FlowFx<SpendBackup>;

/// What one PSBT's first input states: public values.
struct Payer {
    /// The signatures the PSBT carries.
    signed: usize,
    /// The script the input spends.
    script: ScriptBuf,
    /// The places its key origins state: change or not, and the index.
    places: Vec<(bool, u32)>,
}

impl Payer {
    /// Costs a parse of a PSBT.
    fn read(bytes: &Bytes, cx: &Ctx<'_>) -> Option<Payer> {
        let psbt = faraday_psbt::Psbt::read(cx.compute, bytes.expose())?;
        let (script, places) = faraday_psbt::verify::input_place(psbt.inner(), 0)?;
        Some(Payer {
            signed: faraday_psbt::verify::count_signatures(&psbt),
            script,
            places,
        })
    }

    /// Costs a script derivation for each place stated. Whether the input spends from `policy`.
    fn spends(&self, policy: &WalletPolicy, cx: &Ctx<'_>) -> bool {
        self.places.iter().any(|(change, index)| {
            policy
                .script_at(cx.compute, *change, *index)
                .is_ok_and(|script| script == self.script)
        })
    }
}

/// The PSBTs of Files read so far; one that did not read states nothing.
#[derive(Default)]
pub struct Payers {
    read: Vec<(FileId, Option<Payer>)>,
    /// A wallet was to be chosen while a PSBT was still to be read.
    choosing: bool,
}

plain_at_lock!(Payers);

impl Payers {
    /// The PSBT to take first: the one with the fewest signatures, the first that came of those.
    fn lead(&self) -> Option<&Payer> {
        self.read
            .iter()
            .filter_map(|(_, p)| p.as_ref())
            .min_by_key(|p| p.signed)
    }
}

impl SpendBackup {
    /// The next PSBT of Files not read yet is asked for, one at a time, while no wallet is open.
    pub(crate) fn payers_follow(&mut self, cx: &Ctx<'_>) -> Fx {
        let inbox = cx.view.session.inbox();
        self.payers
            .read
            .retain(|(id, _)| inbox.iter().any(|f| f.id == *id));
        if self.payer_asked.live() || Around::of(self, &cx.view).ready {
            return Fx::none();
        }
        let Some(file) = self.payer_unread(cx) else {
            return Fx::none();
        };
        let ticket = self.payer_asked.begin();
        Fx::none().change(ReadFile(file), (ticket, file), |(ticket, file), done| {
            FlowMsg::Own(Own::PayerRead {
                ticket,
                file,
                got: done.ok(),
            })
        })
    }

    fn payer_unread(&self, cx: &Ctx<'_>) -> Option<FileId> {
        cx.view
            .session
            .inbox()
            .iter()
            .filter(|f| f.kind == FileKind::Psbt)
            .map(|f| f.id)
            .find(|id| !self.payers.read.iter().any(|(read, _)| read == id))
    }

    /// Costs a parse of a PSBT, and what its answer asks: the choice of a wallet that waited for
    /// it, or the kinds one seed alone may be.
    pub(crate) fn payer_read(
        &mut self,
        ticket: Ticket,
        file: FileId,
        got: Option<Bytes>,
        cx: &Ctx<'_>,
    ) -> Fx {
        if !self.payer_asked.take(ticket) {
            return Fx::none();
        }
        let payer = got.and_then(|bytes| Payer::read(&bytes, cx));
        self.payers.read.push((file, payer));
        if self.payers.choosing && self.payer_unread(cx).is_none() {
            self.choose_only(&[], cx);
            self.onto_the_money(cx);
        }
        if self.came().contains(&Came::File(file)) {
            return self.by_transaction(file, cx);
        }
        Fx::none()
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
        self.payers.choosing = wallets.len() > 1 && self.payer_unread(cx).is_some();
        let pays = |w: &&&WalletView| self.payers.lead().is_some_and(|p| p.spends(&w.policy, cx));
        let by_psbt = (wallets.len() > 1)
            .then(|| wallets.iter().find(pays))
            .flatten()
            .map(|w| w.id);
        let ids: Vec<WalletId> = wallets.iter().map(|w| w.id).collect();
        if let Some(id) = self.only(&ids, by_psbt) {
            self.choose(id);
        }
    }

    /// Costs an account key and a script derivation for each single-key kind. A transaction that
    /// came in with one seed and nothing else: the single-key wallet of the kind it spends from
    /// opens, its kind shown by the transaction, not guessed. It does not start the spend; Bring
    /// the transaction here finds it in Files.
    fn by_transaction(&mut self, file: FileId, cx: &Ctx<'_>) -> Fx {
        let a = Around::of(self, &cx.view);
        if a.ready || self.question(a.asked()) != Question::Anything {
            return Fx::none();
        }
        let Some(seed) = self.seed_held(&cx.view) else {
            return Fx::none();
        };
        let payer = self.payers.read.iter().find(|(id, _)| *id == file);
        let Some((_, Some(payer))) = payer else {
            return Fx::none();
        };
        let kind = SINGLE.into_iter().find(|kind| {
            single(*kind, seed, cx).is_some_and(|text| {
                faraday_intake::wallet::read_wallet(cx.compute, &text)
                    .is_ok_and(|policy| payer.spends(&policy, cx))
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
