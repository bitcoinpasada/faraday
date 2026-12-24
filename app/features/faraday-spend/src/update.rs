use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{
    Follow, Followed, MarkChecked, NotSigned, Sign, SignRefusal, TakeFile, WaitingItem,
};
use faraday_kernel::vaults::{NoteAmounts, SignedAmounts};
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FileId, FlowFx, FlowMsg, Loss, Losses, Notice, Onward,
    Public, StepFlow, Steps, Ticket, View,
};
use faraday_port::Text;
use faraday_port::bytes::Bytes;

use crate::fresh::worked_out;
use crate::held::Held;
use crate::kept::{Offered, PSBT};
use crate::kind::{Kind, opens_round};
use crate::open::Open;
use crate::problem::{Cause, NotOpened, Problem};
use crate::register::Said;
use crate::review::review_stop;
use crate::state::Pending;
use crate::work::Work;
use crate::{Out, Own, Press, Spend};

/// What Cancel in Spend loses.
const SPEND: Loss = Loss::new("spend.spend", |s| s.flow_loss_spend);

pub use crate::kind::Step;

/// Why a step or a message is refused.
#[derive(Public)]
pub enum Refusal {
    /// No spend is open.
    NoSpend,
    /// Review's Continue stops: the reason Review gives.
    Stopped(crate::review::Stop),
    /// The nonce check holds the spend: nothing is finished, put out or shown as a code (F227);
    /// why, as the check says it.
    NonceHeld(faraday_present::nonce_card::NotFinished),
    /// Review (or Check) is owed for the PSBT as it stands: no result of it leaves, as a file or
    /// a stick's write, before it is gone through; the place of the step owed.
    ReviewFirst(usize),
    /// The way pressed on Path is one the transaction has not aged enough for: why.
    NotAged(crate::paths::NotAged),
    /// Path's Continue with no way chosen.
    NoWay,
    /// Sign with no key of the way chosen on Path held here: its number, from 1.
    NoKeyOfWay(usize),
    /// No key loads before the self-test has passed.
    SelfTest,
    /// No key loads while a stick is in (this medium): the ways to bring one wait, on Signers or on
    /// a single key's Sign (`sign`).
    StickIn {
        /// What is in.
        medium: faraday_port::values::Medium,
        /// Asked on the Sign card.
        sign: bool,
    },
}

/// The value an answered step shows in Your choices.
#[derive(Public)]
pub struct Answer(pub Step);

/// The take-away's Write: what keeps the results from the stick by it keeps them from it by Lock
/// and write too.
const WRITE: Own = Own::Press(Press::Write);

impl StepFlow for Spend {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    const JOBS: &'static [faraday_kernel::JobKind] = &[faraday_kernel::JobKind("session.sign")];

    fn steps(&self) -> Steps<Step> {
        match &self.open {
            Some(o) => Steps {
                list: o.work.steps.clone(),
                known: true,
            },
            None => Steps {
                list: vec![Step::Wallet],
                known: false,
            },
        }
    }

    fn at(&self) -> Step {
        self.open
            .as_ref()
            .and_then(|o| {
                let w = &o.work;
                w.open
                    .or_else(|| w.steps.iter().copied().find(|s| !w.done[s.index()]))
                    .or_else(|| w.steps.last().copied())
            })
            .unwrap_or(Step::Wallet)
    }

    /// Each step's section of the Guide. Txid is read in the Transaction section, which holds the
    /// id's text.
    fn guide_part(&self, s: Step) -> Option<&'static str> {
        Some(match s {
            Step::Wallet => "spend.wallet",
            Step::Path => "spend.path",
            Step::Check => "spend.check",
            Step::Transaction | Step::Txid => "spend.transaction",
            Step::Signers => "spend.signers",
            Step::Nonces => "spend.nonces",
            Step::Sign => "spend.sign",
            Step::Collect => "spend.collect",
            Step::Finish => "spend.finish",
        })
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        self.open
            .as_ref()
            .filter(|o| o.work.done[s.index()])
            .map(|_| Answer(s))
    }

    /// Back may not reach the steps before Sign once a key here has signed, nor before Nonces once
    /// a round is open here (its nonces are never made again).
    fn back_stop(&self) -> Option<Step> {
        let o = self.open.as_ref()?;
        let made = if !o.work.spend.signed_here.is_empty() {
            Step::Sign
        } else if o.round_held() {
            Step::Nonces
        } else {
            return None;
        };
        let at = o.work.steps.iter().position(|&k| k == made)?;
        o.work.steps.get(at + 1).copied()
    }

    fn running(&self) -> bool {
        self.signing.live()
    }

    fn begun(&self) -> bool {
        self.open.is_some()
    }

    fn cancel(&self) -> CancelOffer {
        if self.open.is_some() {
            CancelOffer::Ask(SPEND)
        } else {
            CancelOffer::Now
        }
    }

    /// After a move, the PSBT it carried: Spend's page shown and the PSBT taken in again as if
    /// just offered (03 §7.4, A36). Else nothing open; an entry whose PSBT does not read opens
    /// nothing and shows nothing.
    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (Spend, FlowFx<Spend>) {
        let mut spend = Spend::new();
        let Some(offered) = carried.take::<Offered>(PSBT) else {
            return (spend, FlowFx::<Spend>::none());
        };
        let Offered { name, stick, bytes } = offered;
        let fx = match spend.offer(&name, &Bytes::new(bytes), stick, cx) {
            Some(again) => FlowFx::<Spend>::none().out(Out::Open).and(again),
            None => FlowFx::<Spend>::none(),
        };
        let fx = fx.and(spend.others_sync(cx));
        (spend, fx)
    }

    /// Only after `Moves`: the PSBT offered, for the build in the mode moved to.
    fn carry(&mut self, into: &mut Carried) {
        if let Some(offered) = self.moved.take() {
            into.put(PSBT, &offered);
        }
    }

    fn onward(&self, view: &View<'_>) -> Onward<Refusal> {
        let Some(o) = self.open.as_ref() else {
            return Onward::Hidden;
        };
        // The register sheet's own press goes on; no Continue stands under it.
        if o.work.register.is_some() {
            return Onward::Hidden;
        }
        match self.at() {
            // What `forward` would refuse with: Review's stop.
            Step::Transaction => Onward::of(
                crate::review::review_stop(&o.work.inspection, &o.work.held).map(Refusal::Stopped),
            ),
            // Signing presses its own act (Sign here).
            Step::Sign => Onward::Hidden,
            // A way is chosen before the spend goes on.
            Step::Path => Onward::of(o.work.way.is_none().then_some(Refusal::NoWay)),
            Step::Wallet
            | Step::Check
            | Step::Txid
            | Step::Signers
            | Step::Collect
            | Step::Nonces => Onward::Ready,
            // Lock and write, or Sign another, while the results may leave; Done where the
            // transaction is not finished.
            Step::Finish if self.finished() => Onward::of(self.refuses(&WRITE, view)),
            Step::Finish => Onward::Ready,
        }
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<Spend>, Refusal> {
        let at = self.at();
        if at == Step::Finish && self.finished() {
            return match self.refuses(&WRITE, &cx.view) {
                Some(why) => Err(why),
                None => Ok(self.finish_on(cx)),
            };
        }
        let o = self.open.as_mut().ok_or(Refusal::NoSpend)?;
        if o.work.register.is_some() {
            return Ok(FlowFx::<Spend>::none());
        }
        let stop = (at == Step::Transaction)
            .then(|| crate::review::review_stop(&o.work.inspection, &o.work.held))
            .flatten();
        if let Some(stop) = stop {
            return Err(Refusal::Stopped(stop));
        }
        if at == Step::Path && o.work.way.is_none() {
            return Err(Refusal::NoWay);
        }
        // Done leaves the page and keeps the spend, as Back from its first step does.
        if at == Step::Finish {
            return Ok(FlowFx::<Spend>::none().out(Out::Leave(Ending::Finished)));
        }
        if !o.work.continue_step(at) {
            return Ok(FlowFx::<Spend>::none());
        }
        // Check's own Continue: the wallet is checked this power-on (WALLETS §4).
        let checked = o.work.spend.wallet_id.filter(|_| at == Step::Check);
        // A complete PSBT waits for this: its files go out once Review (and Check) is gone through.
        // The nonce check is kept in step first, as after a message: a spend it holds puts none out.
        let fx = self.nonce_sync(cx).and(self.files_out(cx));
        Ok(match checked {
            Some(id) => fx.change(MarkChecked(id), (), |(), _| FlowMsg::Own(Own::Marked)),
            None => fx,
        })
    }

    /// Back over the register sheet closes the sheet and keeps Spend, as `main`'s Back closed a
    /// sheet; otherwise Back leaves Spend.
    fn back(&mut self) -> Back {
        if self
            .open
            .as_ref()
            .is_some_and(|o| o.work.register.is_some())
        {
            self.register_cancel();
            return Back::Stepped;
        }
        Back::Leave
    }

    fn open(&mut self, s: Step) -> bool {
        match self.open.as_mut() {
            Some(o) if o.work.steps.contains(&s) => {
                o.work.open = Some(s);
                o.work.error = None;
                true
            }
            _ => false,
        }
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<Spend> {
        let fx = self.own_message(m, cx);
        // The nonce check is kept in step first: a spend it holds puts no file out.
        let fx = fx.and(self.nonce_sync(cx));
        // A spend finished and reviewed puts its files in the Outbox at once.
        let fx = fx.and(self.files_out(cx));
        // The review's fee bump follows the spend and Files (`docs/COMPARE.md` §4.3).
        fx.and(self.others_sync(cx))
    }

    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<Spend> {
        match n {
            // A stick pulled while Write wrote: what still waits was not written, and Write is
            // offered again once a stick is in.
            Notice::Facts(_) => {
                if cx.view.facts.sticks.listed.is_empty()
                    && let Some(o) = self.open.as_mut()
                {
                    o.work.writes_stopped(cx.view.session.outbox());
                }
            }
            // The last key went (Remove every key): the spend ends with its round, as a lock
            // ends it, so nothing of a key the person removed is left (`main`'s `clear_spend`).
            Notice::Shared(faraday_kernel::shared::Changed::Session(
                faraday_kernel::session::Changed::KeyGone(_),
            )) if cx.view.session.keys().is_empty() => {
                self.give_up();
            }
            // A wallet or key came or went: the spend is read again against the session.
            // So did the nonce history: the check is compared again.
            // So did Files: the review's fee bump follows (`docs/COMPARE.md` §4.3).
            Notice::Shared(_) => {
                self.refresh(cx);
                return self
                    .nonce_sync(cx)
                    .and(self.files_out(cx))
                    .and(self.others_sync(cx));
            }
            // The move's lock stopped: the session stays on its network, and a plain lock later
            // carries no PSBT across.
            Notice::LockStopped => self.moved = None,
            // Nothing else: leaving the page keeps the spend, a flow in progress, with its round
            // (A13), as the default `notice` does.
            _ => {}
        }
        FlowFx::<Spend>::none()
    }

    /// The person ended the flow: the flow holds no typed field (the spend itself is the
    /// session's, with its MuSig2 round, whose nonces are never made again).
    fn discard(&mut self) {}

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        match m {
            // The ways to a file stand where no transaction is open, and only there.
            Own::Press(Press::Files | Press::Stick) => None,
            Own::Press(_) | Own::Collect { .. } | Own::Previous { .. } if self.open.is_none() => {
                Some(Refusal::NoSpend)
            }
            // A spend the nonce check holds offers none of its files (F227), to the Outbox, to
            // a stick, to Decode or as a code.
            Own::Press(
                Press::TxToOutbox
                | Press::SignedToOutbox
                | Press::Write
                | Press::DecodeFinished
                | Press::ToggleHex
                | Press::QrPart
                | Press::QrSigned
                | Press::QrTx,
            ) if self.open.as_ref().is_some_and(|o| o.work.spend.nonce_hold) => {
                use faraday_present::nonce_card::{NotFinished, why_not_finished};
                // A lookup per row of the kept check: the hold's reason, as the check says it.
                let why = self
                    .open
                    .as_ref()
                    .and_then(|o| o.work.nonce.as_ref())
                    .and_then(|k| why_not_finished(&k.check, false))
                    .filter(|why| *why != NotFinished::MoreWanted)
                    .unwrap_or(NotFinished::Wrong);
                Some(Refusal::NonceHeld(why))
            }
            Own::Press(
                Press::Ways(_)
                | Press::LoadFromVault(_)
                | Press::LoadWithPassphrase
                | Press::Unlock(_)
                | Press::OpenVaults,
            ) => self.keys_wait(view),
            // A way the transaction has not aged enough for is shown and refused, never taken
            // (WALLETS §4).
            Own::Press(Press::Way(k)) => self
                .open
                .as_ref()
                .and_then(|o| o.work.ways.get(usize::from(*k)))
                .and_then(|w| w.not_aged)
                .map(Refusal::NotAged),
            // The way chosen on Path is signed for by its own keys: with none of them here, Sign
            // is drawn refused and nothing signs. While a check on Transaction stops signing (a
            // warning with no way past, a danger not held), Sign is drawn refused with its reason
            // (F136).
            Own::Press(Press::SignHere) => self.open.as_ref().and_then(|o| {
                let no_key = o.work.way.and_then(|k| {
                    o.work
                        .ways
                        .get(k)
                        .is_some_and(|w| !w.keys.iter().any(|key| key.here))
                        .then_some(Refusal::NoKeyOfWay(k + 1))
                });
                no_key
                    .or_else(|| review_stop(&o.work.inspection, &o.work.held).map(Refusal::Stopped))
            }),
            // Nothing of a spend leaves before Review for that exact PSBT (WALLETS §4).
            Own::Press(
                Press::TxToOutbox
                | Press::SignedToOutbox
                | Press::Write
                | Press::DecodeFinished
                | Press::ToggleHex
                | Press::QrSigned
                | Press::QrTx,
            ) => self
                .open
                .as_ref()
                .and_then(|o| o.work.review_owed())
                .map(|(_, place)| Refusal::ReviewFirst(place)),
            _ => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        self.give_up();
        Ending::Cancelled
    }
}

impl Spend {
    /// The open spend goes, with everything asked for it.
    fn give_up(&mut self) {
        self.open = None;
        self.opening.forget();
        self.from_stick = None;
        self.others = crate::others::Others::default();
        self.drop_signing();
        self.outs.clear();
        self.waits.forget_all();
    }

    /// The held file's bytes asked: the flow opens on them. `stick` is the one Import and sign
    /// brought the file from, the spend's own only once the file opens as one.
    /// Asks for the bytes of a held file to open as a spend; `brought` is [`Own::Brought`].
    fn open_file(&mut self, id: FileId, stick: Option<Text>, brought: bool) -> FlowFx<Spend> {
        let ticket = self.opening.begin();
        FlowFx::<Spend>::none().change(
            TakeFile(id),
            (ticket, id, stick, brought),
            |(ticket, file, stick, brought), done| {
                FlowMsg::Own(Own::Taken {
                    ticket,
                    file,
                    stick,
                    brought,
                    done,
                })
            },
        )
    }

    /// Costs a PSBT read and a txid, and what `collect` costs. A PSBT brought while a spend is
    /// open (`main`'s `spend_backup_psbt_for_open_spend`): a copy of the spend's own transaction
    /// is collected into it, and another transaction is refused by name while the spend is not
    /// finished. None where a new spend may start, or for a file that is no PSBT.
    fn joined(&mut self, name: &Text, bytes: &Bytes, cx: &Ctx<'_>) -> Option<FlowFx<Spend>> {
        let open = self.open.as_ref()?.work.spend.txid;
        let (other, _) = crate::read::read_psbt_kept(cx, bytes.expose())?;
        if other.unsigned_tx().compute_txid() == open {
            return Some(if self.collect(name, bytes, cx) {
                self.part_out(cx)
            } else {
                FlowFx::<Spend>::none()
            });
        }
        (!self.finished())
            .then(|| FlowFx::<Spend>::none().note(Said::AnotherUnderWay(name.clone())))
    }

    /// Whether the spend open is finished: its last step's button then locks and writes, or goes
    /// to the next transaction.
    pub(crate) fn finished(&self) -> bool {
        self.open
            .as_ref()
            .is_some_and(|o| o.work.spend.finished.is_some())
    }

    /// Finish's filled button (`main`'s `primary`): while a result waits for the stick, the lock
    /// that writes it there; with none, Files, where the next transaction is.
    fn finish_on(&self, cx: &Ctx<'_>) -> FlowFx<Spend> {
        let names: Vec<Text> = self
            .waiting_results(&cx.view)
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        FlowFx::<Spend>::none().out(if names.is_empty() {
            Out::Files
        } else {
            Out::LockWrite(names, self.from_stick.clone())
        })
    }

    fn held_kind(h: &Held<'_>, w: &Work) -> Option<(Kind, usize)> {
        let policy = h.policy(w.wallet?)?;
        Some((Kind::of(policy), crate::kind::needed(policy)))
    }

    /// Why no way to bring a key is open now: what Add a key itself waits for.
    pub(crate) fn keys_wait(&self, view: &View<'_>) -> Option<Refusal> {
        use faraday_present::SessionRefusal;
        Some(match faraday_present::keys_wait(view)? {
            SessionRefusal::Stick(medium) => Refusal::StickIn {
                medium,
                sign: self.at() == Step::Sign,
            },
            SessionRefusal::SelfTest => Refusal::SelfTest,
        })
    }

    /// A way to bring a key the spend is short of: the key is asked for, and the spend stands as
    /// it is until it comes or the person goes Back.
    fn way(&mut self, p: faraday_ways_in::Press) -> FlowFx<Spend> {
        use faraday_ways_in::Press as W;
        let Some(o) = self.open.as_mut() else {
            return FlowFx::<Spend>::none();
        };
        let form = match p {
            W::Form(code) => Some(code),
            W::Scan => None,
            W::OtherForms => {
                o.work.forms_open = !o.work.forms_open;
                return FlowFx::<Spend>::none();
            }
            // Ways the cards do not draw.
            W::SeedQr | W::AddAKey | W::Aezeed | W::Grid(_) | W::Field(_) => {
                return FlowFx::<Spend>::none();
            }
        };
        match o.work.spend.wallet_id {
            Some(wallet) => FlowFx::<Spend>::none().out(Out::Key { wallet, form }),
            None => FlowFx::<Spend>::none(),
        }
    }

    fn own_message(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<Spend> {
        match m {
            Own::Press(Press::Way(k)) => {
                if let Some(o) = self.open.as_mut()
                    && o.work.choose_way(usize::from(k))
                {
                    self.refresh(cx);
                }
                FlowFx::<Spend>::none()
            }
            Own::Press(Press::Hold { shown }) => {
                if let Some(o) = self.open.as_mut() {
                    o.work.hold(shown, cx.view.session.edits());
                }
                FlowFx::<Spend>::none()
            }
            Own::Press(Press::SignHere) => self.sign_here(cx),
            Own::Press(Press::Ways(p)) => self.way(p),
            Own::Press(Press::LoadFromVault(fp)) => self.load_from_vault(fp, cx),
            Own::Press(Press::LoadWithPassphrase) => self.vault_seeds(),
            Own::Press(Press::FinishBackup) => {
                let wallet = self.open.as_ref().and_then(|o| o.work.spend.wallet_id);
                wallet.map_or_else(FlowFx::<Spend>::none, |wallet| {
                    FlowFx::<Spend>::none().out(Out::BackUp(wallet))
                })
            }
            Own::Press(Press::Unlock(file)) => Self::unlock(file, cx),
            Own::Press(Press::OpenVaults) => FlowFx::<Spend>::none().out(Out::Vaults),
            Own::VaultKey { vault, done } => Self::loaded_from_vault(vault, done),
            Own::Press(Press::SignedToOutbox) => self.again(cx, crate::outbox::Piece::Signed),
            Own::Press(Press::CollectFile(id)) => {
                if let Some(o) = self.open.as_mut() {
                    o.work.taking.push(id);
                }
                FlowFx::<Spend>::none().change(TakeFile(id), id, |id, done| {
                    FlowMsg::Own(Own::CollectTaken(id, done))
                })
            }
            // An answer for a file this spend did not ask for (one asked before a lock or a
            // Cancel, by a spend since closed) is dropped.
            Own::CollectTaken(id, _) if !self.asked_for(id) => FlowFx::<Spend>::none(),
            Own::CollectTaken(id, Ok(bytes)) => match file_name(cx, id) {
                Some(name) => self.own_message(Own::Collect { name, bytes }, cx),
                None => FlowFx::<Spend>::none().note(Said::NoSuchFile),
            },
            Own::CollectTaken(_, Err(_)) => FlowFx::<Spend>::none().note(Said::NoSuchFile),
            Own::Press(Press::Stick) => FlowFx::<Spend>::none().out(Out::Stick),
            Own::Press(Press::ScanCopy) => {
                if let Some(o) = self.open.as_mut() {
                    o.work.scanning = true;
                }
                FlowFx::<Spend>::none().out(Out::Scan(faraday_kernel::ScanFor::Psbt))
            }
            // The camera's copy, while this spend awaits it; once, and never another spend's.
            Own::Scanned(bytes) => match self.open.as_mut() {
                Some(o) if o.work.scanning => {
                    o.work.scanning = false;
                    self.own_message(
                        Own::Collect {
                            name: crate::scanned_name(),
                            bytes,
                        },
                        cx,
                    )
                }
                _ => FlowFx::<Spend>::none(),
            },
            Own::Press(Press::RemoveSigned) => self.remove(cx, crate::outbox::Piece::Signed),
            Own::Press(Press::RemoveTx) => self.remove(cx, crate::outbox::Piece::Tx),
            Own::Press(Press::Write) => self.write(cx),
            Own::Press(Press::QrPart) => self.psbt_code(faraday_kernel::CodeOf::NextPsbt),
            Own::Press(Press::QrSigned) => self.psbt_code(faraday_kernel::CodeOf::SignedPsbt),
            Own::Press(Press::QrTx) => {
                let hex = self.open.as_ref().and_then(|o| o.work.spend.finished_hex());
                match hex {
                    Some(hex) => FlowFx::<Spend>::none()
                        .out(Out::Code(faraday_kernel::CodeOf::FinishedTransaction, hex)),
                    None => FlowFx::<Spend>::none(),
                }
            }
            Own::Press(Press::DecodeFinished) => {
                match self
                    .waiting_results(&cx.view)
                    .into_iter()
                    .find(|(p, _)| *p == crate::outbox::Piece::Tx)
                {
                    Some((_, name)) => match cx
                        .view
                        .session
                        .outbox()
                        .iter()
                        .find(|f| faraday_fat::same_name(f.name.as_str(), name.as_str()))
                    {
                        Some(f) => FlowFx::<Spend>::none().out(Out::Decode(f.id)),
                        None => FlowFx::<Spend>::none(),
                    },
                    None => FlowFx::<Spend>::none(),
                }
            }
            Own::Press(Press::TxToOutbox) => self.again(cx, crate::outbox::Piece::Tx),
            Own::Press(Press::Compare(id)) => self.compare(id),
            Own::OtherRead(id, done) => {
                self.other_read(cx, id, done.as_ref().ok());
                FlowFx::<Spend>::none()
            }
            Own::Press(Press::ToggleTable) => {
                if let Some(o) = self.open.as_mut() {
                    o.work.table_shown = !o.work.table_shown;
                }
                FlowFx::<Spend>::none()
            }
            Own::Press(Press::ToggleHex) => {
                if let Some(o) = self.open.as_mut() {
                    o.work.hex = match o.work.hex.take() {
                        Some(_) => None,
                        None => o.work.spend.finished_hex().map(|hex| spaced(hex.as_str())),
                    };
                }
                FlowFx::<Spend>::none()
            }
            Own::Press(Press::SignAnother | Press::Files) => {
                FlowFx::<Spend>::none().out(Out::Files)
            }
            Own::Press(Press::Lock) => FlowFx::<Spend>::none().out(Out::LockAsk),
            Own::Press(Press::PowerOff) => FlowFx::<Spend>::none().out(Out::PowerOff),
            Own::Press(Press::RegisterOpen) => {
                self.register_open(cx);
                FlowFx::<Spend>::none()
            }
            Own::Press(Press::RegisterField) => {
                self.register_field();
                FlowFx::<Spend>::none()
            }
            Own::Press(Press::RegisterReading(k)) => {
                self.register_reading(k, cx);
                FlowFx::<Spend>::none()
            }
            Own::Press(Press::RegisterTick(i)) => {
                self.register_tick(usize::from(i));
                FlowFx::<Spend>::none()
            }
            Own::Press(Press::RegisterHold) => self.register_hold(cx),
            // The tick is the wallet's: the wallets' key checks toggle it, and Review reads it
            // back from the wallet.
            Own::Press(Press::ReviewTick(key)) => {
                match self.open.as_ref().and_then(|o| o.work.spend.wallet_id) {
                    Some(wallet) => FlowFx::<Spend>::none().out(Out::TickKey { wallet, key }),
                    None => FlowFx::<Spend>::none(),
                }
            }
            // Only a transaction that proves an input's output is kept; nothing of a part file.
            Own::Previous { name, bytes } => {
                self.merge(&name, &bytes, cx, true);
                FlowFx::<Spend>::none()
            }
            Own::Press(Press::RegisterCancel) => {
                self.register_cancel();
                FlowFx::<Spend>::none()
            }
            Own::Key(key) => {
                let _ = self.register_key(key, cx);
                FlowFx::<Spend>::none()
            }
            Own::Press(Press::RegisterName(p)) => {
                self.register_placed(p, cx);
                FlowFx::<Spend>::none()
            }
            Own::Press(Press::RegisterKey(t)) => {
                let _ = self.register_key(t.key, cx);
                FlowFx::<Spend>::none()
            }
            Own::Registered(done) => self.registered(done, cx),
            Own::Confirmed(done) => self.confirmed(done, cx),
            Own::File(id) => self.open_file(id, None, false),
            Own::FileFrom(id, stick) => self.open_file(id, Some(stick), false),
            Own::Brought(id) => self.open_file(id, None, true),
            // The answer of the file asked for last, and of no spend given up since.
            Own::Taken {
                ticket,
                file,
                stick,
                brought,
                done,
            } => {
                if !self.opening.take(ticket) {
                    return FlowFx::<Spend>::none();
                }
                let (Ok(bytes), Some(name)) = (done, file_name(cx, file)) else {
                    return FlowFx::<Spend>::none().note(Said::NoSuchFile);
                };
                if brought && let Some(fx) = self.joined(&name, &bytes, cx) {
                    return fx;
                }
                let Some(fx) = self.offer(&name, &bytes, stick, cx) else {
                    return FlowFx::<Spend>::none()
                        .note(Said::NotOpened(Self::why_not(cx, bytes.expose())));
                };
                if let Some(o) = self.open.as_mut() {
                    o.work.file = Some(file);
                }
                fx
            }
            Own::Offer { name, bytes } => self
                .offer(&name, &bytes, None, cx)
                .unwrap_or_else(FlowFx::<Spend>::none),
            // On `Moves` the PSBT is kept for the carry in this update (A36); otherwise the spend
            // stays open as offered.
            Own::Followed {
                name,
                stick,
                bytes,
                done,
            } => {
                if let Ok(Followed::Moves(_)) = done {
                    self.moved = Some(Offered { name, stick, bytes });
                }
                FlowFx::<Spend>::none()
            }
            // A part file is planned only where the PSBT changed (`main`: `spend.psbt != input`).
            Own::Collect { name, bytes } => {
                if self.collect(&name, &bytes, cx) {
                    self.part_out(cx)
                } else {
                    FlowFx::<Spend>::none()
                }
            }
            // And for a signing only where it wrote something or opened a round.
            Own::Signed { ticket, done } => {
                let (applied, note) = self.signed(ticket, done, cx);
                let fx = if applied {
                    self.part_out(cx)
                } else {
                    FlowFx::<Spend>::none()
                };
                // What the signing stated is noted once, after the answer (03 §7.7).
                match note {
                    Some(note) => fx.change(note, (), |(), _| FlowMsg::Own(Own::AmountsNoted)),
                    None => fx,
                }
            }
            Own::GivenUp => {
                self.give_up();
                FlowFx::<Spend>::none()
            }
            Own::Put { ticket, ok } => self.put_answered(ticket, ok, cx),
            Own::Waiting { ticket, got } => self.waiting_answered(ticket, got, cx),
            Own::TakenBack | Own::AmountsNoted | Own::NoncesNoted | Own::Marked => {
                FlowFx::<Spend>::none()
            }
        }
    }

    /// Whether the open spend asked for held file `id` on Collect's pick and awaits it; the
    /// answer is taken once.
    fn asked_for(&mut self, id: FileId) -> bool {
        let Some(o) = self.open.as_mut() else {
            return false;
        };
        let before = o.work.taking.len();
        o.work.taking.retain(|t| *t != id);
        o.work.taking.len() < before
    }

    /// Costs an inspection when the PSBT or the session changed, and three address derivations
    /// when the spend's wallet changed: keeps the open spend in step.
    pub(crate) fn refresh(&mut self, cx: &Ctx<'_>) {
        let Some(o) = self.open.as_mut() else {
            return;
        };
        let held = Held::of(cx);
        let edits = cx.view.session.edits();
        if !o.work.inspected_for(edits) {
            let view = o.view();
            let fresh = worked_out(cx, &held, &mut o.work.spend, view.as_ref());
            o.work.take(fresh);
            o.work.review_lapse_inspection();
        }
        // The wallet's ways, read against the transaction, only when the session's keys or
        // wallets changed (the transaction itself never does within a spend).
        if o.work.ways_for != Some(edits) {
            o.work.ways_for = Some(edits);
            o.work.ways = o
                .work
                .wallet
                .and_then(|w| held.policy(w))
                .map(|policy| crate::paths::paths(&held, policy, &o.work.spend.psbt))
                .unwrap_or_default();
            if o.work.way.is_some_and(|k| k >= o.work.ways.len()) {
                o.work.way = None;
                o.work.done[crate::Step::Path.index()] = false;
            }
        }
        let kind = Self::held_kind(&held, &o.work);
        let checked = o
            .work
            .wallet
            .and_then(|w| held.id(w))
            .and_then(|id| cx.view.session.wallet(id))
            .is_some_and(|w| w.checked);
        o.work.settle(kind, checked);
        o.work.wallet_name = o
            .work
            .wallet
            .and_then(|w| held.wallets().get(w))
            .map(|w| w.name.clone());
        // Check's first addresses, worked out again only when the spend's wallet changes.
        if o.work.addresses_of != o.work.spend.wallet_id {
            o.work.addresses_of = o.work.spend.wallet_id;
            o.work.addresses = o
                .work
                .wallet
                .and_then(|w| held.policy(w))
                .map(|policy| first_addresses(cx, policy))
                .unwrap_or_default();
        }
        o.work.held_keys = o
            .work
            .inspection
            .participating_keys
            .iter()
            .copied()
            .filter(|fp| held.holds(*fp))
            .collect();
        o.work.held_here = o.work.held_keys.len();
        // A held participant of a MuSig2 wallet whose partial signature is only the file's word
        // (this device's own from a session since locked) is still this session's key: Sign
        // reads it in the file, unconfirmed, never as no key of this session (SPEND-FROM-BACKUP
        // §8, F220). The count of keys here is the inspection's, as before.
        for fp in &o.work.in_file {
            if held.holds(*fp) && !o.work.held_keys.contains(fp) {
                o.work.held_keys.push(*fp);
            }
        }
        let mut listed: Vec<Fingerprint> = Vec::new();
        let policy_keys = o.work.wallet.and_then(|w| held.policy(w)).map(|p| {
            p.keys()
                .iter()
                .filter_map(faraday_bip::policy::PolicyKey::fingerprint)
                .collect::<Vec<_>>()
        });
        for fp in policy_keys
            .unwrap_or_default()
            .into_iter()
            .chain(o.work.inspection.participating_keys.iter().copied())
        {
            if !listed.contains(&fp) {
                listed.push(fp);
            }
        }
        o.work.listed_keys = listed;
        // MuSig2's first round, read against the round this device holds.
        let view = o.view();
        o.work.nonce_rows = match o.work.wallet.and_then(|w| held.policy(w)) {
            Some(policy) if Kind::of(policy) == Kind::MuSig => crate::round::nonce_rows(
                policy,
                &o.work.inspection,
                &o.work.spend.psbt,
                view.as_ref(),
                &o.work.to_sign,
            ),
            _ => Vec::new(),
        };
        let session = cx.view.session;
        o.work.key_names = session
            .key_ids()
            .into_iter()
            .filter_map(|id| session.key(id))
            .filter(|k| o.work.held_keys.contains(&k.fingerprint))
            .map(|k| (k.fingerprint, k.name.clone()))
            .collect();
        // The keys held for their backup, which Your choices' marks read: a key made here signs
        // nothing until its backup is done.
        o.work.backup_owed = session
            .waiting()
            .iter()
            .filter_map(|w| match w {
                WaitingItem::Held(id) => session.key(*id).map(|k| k.fingerprint),
                WaitingItem::Psbt(_) => None,
            })
            .collect();
    }

    /// Opens `bytes` as a spend: none for a file that is no PSBT, or a silent payment's (the
    /// caller says why) and no spend opens. A PSBT on a network of another kind than the mode's
    /// also asks the session to follow it (03 §7.4): an empty session moves, and the PSBT is
    /// carried to the next build; any other session keeps the spend open, and signing refuses it
    /// naming both networks (`main`'s `follow_psbt` at the read). `stick` is the one Import and
    /// sign brought it in from: the spend's once it opens, and carried with the PSBT.
    fn offer(
        &mut self,
        name: &Text,
        bytes: &Bytes,
        stick: Option<Text>,
        cx: &Ctx<'_>,
    ) -> Option<FlowFx<Spend>> {
        let (psbt, v2) = crate::read::read_psbt_kept(cx, bytes.expose())?;
        let other = psbt
            .network_kind()
            .filter(|kind| *kind != cx.view.mode.network.kind());
        self.open_read(name, psbt, v2, stick.clone(), cx);
        let Some(kind) = other else {
            return Some(FlowFx::<Spend>::none());
        };
        let network = faraday_intake::wallet::network_of_kind(kind, cx.view.mode.network);
        let context = (name.clone(), stick, bytes.expose().to_vec());
        Some(FlowFx::<Spend>::none().change(
            Follow(network, Losses::NONE),
            context,
            |(name, stick, bytes), done| {
                FlowMsg::Own(Own::Followed {
                    name,
                    stick,
                    bytes,
                    done,
                })
            },
        ))
    }

    /// Opens a PSBT read as a spend, replacing any open, with the stick it came from.
    fn open_read(
        &mut self,
        name: &Text,
        psbt: faraday_psbt::Psbt,
        v2: Option<faraday_psbt::v2::PsbtV2>,
        stick: Option<Text>,
        cx: &Ctx<'_>,
    ) {
        let held = Held::of(cx);
        let mut spend = crate::spend::Spending::new_kept(psbt, v2, name.as_str());
        let fresh = worked_out(cx, &held, &mut spend, None);
        self.open = Some(Open::new(Work::opened_with(spend, fresh)));
        self.from_stick = stick;
        self.drop_signing();
        // What waited for the replaced spend is no file of this one.
        self.outs.clear();
        self.waits.forget_all();
        self.refresh(cx);
    }

    /// Why an offered file does not open: not a PSBT, or a silent payment's.
    #[must_use]
    pub fn why_not(cx: &Ctx<'_>, bytes: &[u8]) -> NotOpened {
        if crate::read::is_silent_payment_psbt(cx, bytes) {
            NotOpened::SilentPayments
        } else {
            NotOpened::NotAPsbt
        }
    }

    /// Whether the PSBT changed.
    fn collect(&mut self, name: &Text, bytes: &Bytes, cx: &Ctx<'_>) -> bool {
        self.merge(name, bytes, cx, false)
    }

    /// A file merged into the spend: another device's PSBT, or (`previous`) a finished
    /// transaction taken as the previous transaction of the inputs that spend it.
    fn merge(&mut self, name: &Text, bytes: &Bytes, cx: &Ctx<'_>, previous: bool) -> bool {
        let Some(o) = self.open.as_mut() else {
            return false;
        };
        let held = Held::of(cx);
        let before = o.work.spend.clone();
        let mut changed = false;
        let merged = if previous {
            o.work
                .spend
                .previous(cx, &held, bytes.expose(), name.as_str())
        } else {
            o.work
                .spend
                .collect(cx, &held, bytes.expose(), name.as_str())
        };
        match merged {
            Err(why) => {
                o.work.spend = before;
                o.work.error = Some(Problem::Refused(why));
            }
            Ok(added) => {
                changed = o.work.spend.psbt != before.psbt;
                // As `main`: nothing is said to be missing from a file that merged something.
                o.work.error = (added.is_empty() && !changed)
                    .then(|| Problem::NothingFrom(Text::of(name.as_str())));
                o.work.inspected = None;
            }
        }
        self.refresh(cx);
        if let Some(o) = self.open.as_mut()
            && o.work.complete
        {
            o.work.open_finish();
        }
        changed
    }

    /// Signs with the keys held here: the refusals first, then the session is asked.
    fn sign_here(&mut self, cx: &Ctx<'_>) -> FlowFx<Spend> {
        self.refresh(cx);
        let none = FlowFx::<Spend>::none();
        let Some(o) = self.open.as_mut() else {
            return none;
        };
        if o.work.stop_at_undone_step(o.round_held()) {
            return none;
        }
        // Never past a warning that stops nor a danger not held. A Review owed again after a
        // Collect holds nothing here, as in `main`: Transaction stays done unless a warning or a
        // key changed, and `stop_at_undone_step` holds that.
        if let Some(stop) = review_stop(&o.work.inspection, &o.work.held) {
            o.work.open = Some(Step::Transaction);
            o.work.error = Some(Problem::Stopped(stop));
            return none;
        }
        // A key made here signs nothing until its backup is done.
        let session = cx.view.session;
        let waiting: Vec<Fingerprint> = session
            .waiting()
            .iter()
            .filter_map(|w| match w {
                WaitingItem::Held(id) => session.key(*id).map(|k| k.fingerprint),
                WaitingItem::Psbt(_) => None,
            })
            .collect();
        let backup: Vec<String> = o
            .work
            .inspection
            .participating_keys
            .iter()
            .filter(|fp| waiting.contains(fp))
            .map(|fp| fp.to_string())
            .collect();
        if !backup.is_empty() {
            o.work.error = Some(Problem::BackupFirst(backup));
            o.work.open = Some(Step::Signers);
            return none;
        }
        // A MuSig2 round opened here draws secret nonces from a seed of the session's: nothing
        // is drawn without one.
        if opens_round(&o.work.inspection) && !session.seeded() {
            o.work.error = Some(Problem::NoRandomness);
            return none;
        }
        let held = Held::of(cx);
        if !o
            .work
            .inspection
            .participating_keys
            .iter()
            .any(|fp| held.holds(*fp))
        {
            o.work.error = Some(Problem::NoSigningKey);
            return none;
        }
        let from = o.work.spend.psbt.clone();
        let psbt = Bytes::new(from.to_bytes());
        let round = o.take_round();
        let accepted = o.work.held.clone();
        let ticket = self.signing.begin();
        self.pending = Some(Pending { ticket, from });
        FlowFx::<Spend>::none().change(
            Sign {
                psbt,
                round,
                accepted,
            },
            ticket,
            |ticket, done| FlowMsg::Own(Own::Signed { ticket, done }),
        )
    }

    /// A signing's answer: applied only to the spend that still holds the PSBT it was asked for.
    /// A refusal is said in its words, with the round moved back whole; a signing marks the keys
    /// that wrote a signature as signed here. The second value is the note of what the signing
    /// stated, for an answer that is not a pass of nonces alone.
    fn signed(
        &mut self,
        ticket: Ticket,
        done: Result<faraday_kernel::session::Signed, NotSigned>,
        cx: &Ctx<'_>,
    ) -> (bool, Option<NoteAmounts>) {
        if !self.signing.take(ticket) {
            return (false, None);
        }
        let Some(p) = self.pending.take() else {
            return (false, None);
        };
        let Some(o) = self.open.as_mut() else {
            return (false, None);
        };
        let mut applied = false;
        let mut note = None;
        match done {
            Err(not) => {
                if !o.keep_round(&p.from, not.round) {
                    return (false, None);
                }
                o.end_spent_round();
                let (problem, step) = refusal_problem(not.why);
                if let Some(step) = step {
                    o.work.open = Some(step);
                }
                o.work.error = Some(problem);
            }
            Ok(signed) => {
                // A round in the answer is what makes a pass without a signature a pass of nonces
                // (`main`'s `SignWork::run`).
                let carries_round = signed.round.is_some();
                if !o.keep_round(&p.from, signed.round) {
                    return (false, None);
                }
                o.end_spent_round();
                let Some((psbt, _)) = crate::read::read_psbt_kept(cx, signed.psbt.expose()) else {
                    return (false, None);
                };
                let held = Held::of(cx);
                let prior = o.work.spend.psbt.clone();
                let mut fps: Vec<Fingerprint> = Vec::new();
                for s in &signed.signing.signed_inputs {
                    if !fps.contains(&s.fingerprint) {
                        fps.push(s.fingerprint);
                    }
                }
                // A pass that drew nonces and wrote no signature opens a round and nothing else.
                let nonce_only = fps.is_empty() && carries_round;
                o.work
                    .spend
                    .take_signed(psbt, fps, signed.signing.nonces_written, nonce_only);
                let mut spend = o.work.spend.clone();
                let view = o.view();
                let fresh = worked_out(cx, &held, &mut spend, view.as_ref());
                o.work.spend = spend;
                o.work.carry_review(&prior);
                o.work.take(fresh);
                o.work.error = None;
                if !nonce_only {
                    o.work.done[Step::Sign.index()] = true;
                    o.work.open_after_sign();
                } else {
                    o.work.open = Some(Step::Nonces);
                }
                applied = nonce_only || o.work.spend.psbt != prior;
                // The amounts of the PSBT that was sent, by the rule `Sign` refuses by: none
                // when an input states none.
                if !nonce_only {
                    note = SignedAmounts::stated(&p.from)
                        .map(|SignedAmounts { tx, amounts }| NoteAmounts { tx, amounts });
                }
            }
        }
        self.refresh(cx);
        (applied, note)
    }
}

/// What a refused signing says, and the step it opens where it has one.
fn refusal_problem(why: SignRefusal) -> (Problem, Option<Step>) {
    match why {
        SignRefusal::BackupFirst(fps) => (
            Problem::BackupFirst(fps.iter().map(ToString::to_string).collect()),
            Some(Step::Signers),
        ),
        SignRefusal::NoSigningKey => (Problem::NoSigningKey, None),
        SignRefusal::NoRandomness => (Problem::NoRandomness, None),
        SignRefusal::Keys(e) => (
            e.file_text()
                .map_or(Problem::NoSigningKey, Problem::Signing),
            None,
        ),
        SignRefusal::Psbt(e) => (Problem::Refused(Cause::Sign(e)), None),
        // The session's refusal, with no step to open (03 §7.7): `main`'s words.
        SignRefusal::OtherAmounts => (Problem::OtherAmounts, None),
        SignRefusal::Stopped => (Problem::LockStopped, None),
    }
}

/// The name of a held file (Inbox or Outbox), or `None` once it is gone.
fn file_name(cx: &Ctx<'_>, id: faraday_kernel::FileId) -> Option<Text> {
    let s = cx.view.session;
    s.inbox()
        .iter()
        .chain(s.outbox())
        .find(|f| f.id == id)
        .map(|f| f.name.clone())
}

/// Costs three address derivations. A wallet's first addresses as Check lists them: receive 0/0
/// and 0/1, then change 1/0 (`main`'s `step_addresses`). One that cannot be worked out ends the
/// list.
fn first_addresses(cx: &Ctx<'_>, policy: &faraday_bip::policy::WalletPolicy) -> Vec<Text> {
    [(false, 0), (false, 1), (true, 0)]
        .into_iter()
        .map_while(|(change, index)| {
            policy
                .address_at(cx.compute, cx.view.mode.network, change, index)
                .ok()
                .map(|a| Text::of(&a.to_string()))
        })
        .collect()
}

/// Hex in groups of 16 digits, so that a long one wraps between them.
fn spaced(hex: &str) -> faraday_port::Text {
    let mut out = faraday_port::Text::with_room(hex.len() + hex.len() / 16);
    for (i, c) in hex.chars().enumerate() {
        if i > 0 && i % 16 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}
