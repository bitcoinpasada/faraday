//! The Nonce check page as a step flow (`docs/FLOWS.md`, Nonce check and Nonce history; F227):
//! choose a signed PSBT or a finished transaction of Files, then its check, every signature
//! against its key and the transaction, compared with the open vaults' history, with all inputs
//! or one chosen. The check's rules are the nonce check part's and its words the presentation
//! kernel's (`faraday_present::nonce_card`), the same as Spend's Finish card says them.
//!
//! Everything kept is public (a PSBT or transaction and its check), dropped at a lock. A key
//! found to have used a nonce before stays found until the page leaves that file (Back to the
//! list, or another file chosen), also when the vault closes or the history is turned off.

mod present;

use faraday_bip::bitcoin::Transaction;
use faraday_kernel::Never;
use faraday_kernel::session::{FileKind, ReadFile};
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::vaults::{self, History, NoteNonces};
use faraday_kernel::{
    AtLock, Back, CancelOffer, Carried, Ctx, Edits, Ending, FileId, FlowFx, FlowMsg, JobKind,
    Message, Notice, Onward, Public, StepFlow, Steps, View,
};
use faraday_keys::Refusal as KeysRefusal;
use faraday_nonce_check::{NonceCheck, check_here, raw_as_psbt};
use faraday_port::bytes::Bytes;
use faraday_psbt::Psbt;
use faraday_text::Text;

use crate::Out;
use crate::tx::{self, Source};
use crate::update::Said;

/// The card the flow is on.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum NonceStep {
    /// The files to check, and Open Files.
    Choose,
    /// The chosen file's check.
    Check,
}

/// The flow's own messages.
#[derive(Message)]
pub enum NonceOwn {
    /// The tile or the Check page's row: a file kept is shown as it was; else the first file of
    /// Files to check; else the list.
    Open,
    /// A file of Files chosen: it is read and checked.
    Pick(FileId),
    /// The file's bytes. Withheld: it carries a file's bytes.
    #[withheld]
    Read(FileId, Result<Bytes, KeysRefusal>),
    /// A PSBT of Files read for the outputs a raw transaction's inputs spend. Withheld: it
    /// carries a file's bytes.
    #[withheld]
    Prevouts(FileId, Result<Bytes, KeysRefusal>),
    /// All inputs (`None`) or one input's signatures chosen.
    Input(Option<usize>),
    /// **Decode it**: Decode opens on the file.
    Decode,
    /// **Open Files**.
    Files,
    /// The vaults answered the note of the check's entries.
    Noted,
}

/// What a press on the Nonce check page's own controls sends.
#[derive(Clone, PartialEq, faraday_present::Pressed)]
pub enum NoncePress {
    /// A file of Files chosen.
    Pick(FileId),
    /// All inputs, or one input.
    Input(Option<usize>),
    /// **Decode it**.
    Decode,
    /// **Open Files**.
    Files,
}

impl From<NoncePress> for NonceOwn {
    fn from(press: NoncePress) -> NonceOwn {
        match press {
            NoncePress::Pick(id) => NonceOwn::Pick(id),
            NoncePress::Input(at) => NonceOwn::Input(at),
            NoncePress::Decode => NonceOwn::Decode,
            NoncePress::Files => NonceOwn::Files,
        }
    }
}

/// What the Check card shows in Your choices: the file's name.
#[derive(Public)]
pub struct Checked(pub Text);

/// The file on show and its check.
struct Shown {
    id: FileId,
    name: Text,
    psbt: Psbt,
    check: NonceCheck,
    /// The session's keys and wallets the check was made against.
    edits: Edits,
    /// How many entries were last noted, so a note is sent once per change.
    noted: Option<usize>,
    /// Whether the file is a raw transaction, wrapped for the check: a finished transaction.
    raw: bool,
    /// Whether the file is a finished transaction ([`Shown::is_finished`]), worked out with the
    /// check.
    finished: bool,
    /// How many signatures each input has, worked out with the check.
    sigs: Vec<usize>,
}

impl Shown {
    /// Costs a pass over the inputs and the check's rows. The file and its check, with what the
    /// card reads worked out once.
    fn new(
        id: FileId,
        name: Text,
        psbt: Psbt,
        check: NonceCheck,
        edits: Edits,
        raw: bool,
    ) -> Shown {
        let mut shown = Shown {
            id,
            name,
            psbt,
            check,
            edits,
            noted: None,
            raw,
            finished: raw,
            sigs: Vec::new(),
        };
        shown.count();
        shown
    }

    /// A lookup per input and row. Whether the file is a finished transaction: a raw one, or a
    /// PSBT whose inputs are all final with every spent output read and nothing wrong (main's
    /// rule: only such a PSBT finalizes, so a final input whose output does not read is refused).
    fn is_finished(&self) -> bool {
        self.raw
            || (self
                .psbt
                .inner()
                .inputs
                .iter()
                .all(|i| i.final_script_sig.is_some() || i.final_script_witness.is_some())
                && self.check.unread == 0
                && !self.check.wrong())
    }

    /// Costs a pass over the inputs and the check's rows. Each input's signatures counted, and
    /// whether the file is a finished transaction.
    fn count(&mut self) {
        self.finished = self.is_finished();
        let mut sigs = vec![0; self.psbt.inner().inputs.len()];
        for r in &self.check.rows {
            if let Some(n) = sigs.get_mut(r.input) {
                *n += 1;
            }
        }
        self.sigs = sigs;
    }
}

/// A raw transaction read, waiting for the PSBTs of Files that may state the outputs its inputs
/// spend (as Decode reads its amounts, `tx::amounts_in`).
struct Raw {
    id: FileId,
    name: Text,
    bytes: Vec<u8>,
    tx: Transaction,
    /// The PSBTs asked for and not read yet.
    waiting: Vec<FileId>,
    /// The PSBTs read, by name.
    psbts: Vec<(Source, Psbt)>,
}

/// The Nonce check's flow. A lock drops all of it.
#[derive(AtLock)]
pub struct NonceFlow {
    #[lock(public)]
    at: NonceStep,
    #[lock(session)]
    shown: Option<Shown>,
    /// A raw transaction whose inputs' outputs are being looked for.
    #[lock(session)]
    raw: Option<Raw>,
    /// The file asked for and not read yet.
    #[lock(public)]
    asked: Option<FileId>,
    /// The input whose signatures are shown; `None` for all.
    #[lock(public)]
    only: Option<usize>,
}

// A PSBT, a transaction and a nonce check hold public values only.
faraday_kernel::plain_at_lock!(Shown);
faraday_kernel::plain_at_lock!(Raw);

type Fx = FlowFx<NonceFlow>;

/// Whether a file of Files is one the page checks: a PSBT or a finished transaction, never a
/// secret.
pub(crate) fn checkable(f: &session::FileView) -> bool {
    !f.secret && matches!(f.kind, FileKind::Psbt | FileKind::Transaction)
}

impl NonceFlow {
    pub(crate) fn new() -> NonceFlow {
        NonceFlow {
            at: NonceStep::Choose,
            shown: None,
            raw: None,
            asked: None,
            only: None,
        }
    }

    /// The check on show, for the card.
    pub(crate) fn check(&self) -> Option<&NonceCheck> {
        self.shown.as_ref().map(|s| &s.check)
    }

    /// The input chosen.
    pub(crate) fn only(&self) -> Option<usize> {
        self.only
    }

    /// The file on show's name.
    pub(crate) fn shown_name(&self) -> Option<&Text> {
        self.shown.as_ref().map(|s| &s.name)
    }

    /// The file on show's id.
    pub(crate) fn shown_id(&self) -> Option<FileId> {
        self.shown.as_ref().map(|s| s.id)
    }

    /// Costs what `check_here` costs. The file read: a PSBT is checked at once; a raw
    /// transaction first has every PSBT of Files that holds no secret read, for the outputs its
    /// inputs spend.
    fn read(&mut self, cx: &Ctx<'_>, id: FileId, bytes: &[u8]) -> Fx {
        if self.asked != Some(id) {
            return Fx::none();
        }
        self.asked = None;
        let Some(name) = crate::update::file_name(cx, id) else {
            return Fx::none().note(Said::NoSuchFile);
        };
        if let Some((psbt, _)) = Psbt::read_kept(cx.compute, bytes) {
            return self.checked(cx, id, name, psbt, false);
        }
        let Some(tx) = faraday_psbt::transaction::read_raw(bytes) else {
            return Fx::none().note(Said::NotATransaction);
        };
        let s = cx.view.session;
        let waiting: Vec<FileId> = s
            .inbox()
            .iter()
            .chain(s.outbox())
            .filter(|f| !f.secret && f.kind == FileKind::Psbt)
            .map(|f| f.id)
            .collect();
        self.raw = Some(Raw {
            id,
            name,
            bytes: bytes.to_vec(),
            tx,
            waiting: waiting.clone(),
            psbts: Vec::new(),
        });
        if waiting.is_empty() {
            return self.raw_done(cx);
        }
        let mut fx = Fx::none();
        for psbt in waiting {
            fx = fx.change(ReadFile(psbt), psbt, |psbt, done| {
                FlowMsg::Own(NonceOwn::Prevouts(psbt, done))
            });
        }
        fx
    }

    /// Costs a PSBT parse, and with the last one in what `check_here` costs. A PSBT of Files
    /// read for the raw transaction waiting; a read for none waiting finds nothing.
    fn prevouts(&mut self, cx: &Ctx<'_>, id: FileId, bytes: Option<&[u8]>) -> Fx {
        let Some(raw) = self.raw.as_mut() else {
            return Fx::none();
        };
        let Some(at) = raw.waiting.iter().position(|w| *w == id) else {
            return Fx::none();
        };
        raw.waiting.remove(at);
        if let (Some(bytes), Some(name)) = (bytes, crate::update::file_name(cx, id))
            && let Some(psbt) = Psbt::read(cx.compute, bytes)
        {
            raw.psbts.push((Source::File(name), psbt));
        }
        if raw.waiting.is_empty() {
            self.raw_done(cx)
        } else {
            Fx::none()
        }
    }

    /// Costs a parse and a wrap and what `check_here` costs. Every PSBT is in: the raw
    /// transaction is checked with the outputs the PSBTs of the same transaction state, none
    /// where two disagree.
    fn raw_done(&mut self, cx: &Ctx<'_>) -> Fx {
        let Some(raw) = self.raw.take() else {
            return Fx::none();
        };
        let have: Vec<(Source, &Psbt)> = raw.psbts.iter().map(|(n, p)| (n.clone(), p)).collect();
        let (prevouts, _) = tx::amounts_in(&raw.tx, &have);
        let Some(psbt) = raw_as_psbt(cx.compute, &raw.bytes, &prevouts) else {
            return Fx::none().note(Said::NotATransaction);
        };
        self.checked(cx, raw.id, raw.name, psbt, true)
    }

    /// Costs what `check_here` costs. The check made and compared with the history, and the
    /// Check card opened; a new file starts with no key found.
    fn checked(&mut self, cx: &Ctx<'_>, id: FileId, name: Text, psbt: Psbt, raw: bool) -> Fx {
        let mut check = check_here(cx.compute, cx.view.session, &psbt);
        check.against(&cx.view.vaults.nonces());
        self.shown = Some(Shown::new(
            id,
            name,
            psbt,
            check,
            cx.view.session.edits(),
            raw,
        ));
        self.only = None;
        self.at = NonceStep::Check;
        self.note(cx)
    }

    /// Costs what `check_here` costs where the session's keys or wallets changed, else a map
    /// lookup per signature and a pass over the rows where the history moved. The check kept in step: made again with
    /// the key found kept, or compared again; then noted.
    fn follow(&mut self, cx: &Ctx<'_>) -> Fx {
        let Some(s) = self.shown.as_mut() else {
            return Fx::none();
        };
        let history = cx.view.vaults.nonces();
        let edits = cx.view.session.edits();
        if s.edits != edits {
            let mut check = check_here(cx.compute, cx.view.session, &s.psbt);
            check.used_before = std::mem::take(&mut s.check.used_before);
            check.against(&history);
            s.check = check;
            s.edits = edits;
            s.count();
        } else if s.check.history_gen != history.generation() {
            s.check.against(&history);
            s.count();
        }
        self.note(cx)
    }

    /// The entries the check found valid, noted once per change, with a vault open and the
    /// history on (03 §7.5: Decode notes after each check and after it compares again).
    fn note(&mut self, cx: &Ctx<'_>) -> Fx {
        let Some(s) = self.shown.as_mut() else {
            return Fx::none();
        };
        let entries = s.check.entries();
        if entries.is_empty()
            || s.noted == Some(entries.len())
            || cx.view.vaults.nonces().history() == History::Off
        {
            return Fx::none();
        }
        s.noted = Some(entries.len());
        Fx::none().change(
            NoteNonces {
                tx: s.check.tx,
                entries,
            },
            (),
            |(), _| FlowMsg::Own(NonceOwn::Noted),
        )
    }
}

impl StepFlow for NonceFlow {
    type Step = NonceStep;
    type Own = NonceOwn;
    type Out = Out;
    type Refusal = Never;
    type Answer = Checked;
    const JOBS: &'static [JobKind] = &[];

    fn steps(&self) -> Steps<NonceStep> {
        Steps {
            list: vec![NonceStep::Choose, NonceStep::Check],
            known: true,
        }
    }

    /// The Check card only while a file is on show (a lock drops it).
    fn at(&self) -> NonceStep {
        match (self.at, &self.shown) {
            (NonceStep::Check, None) => NonceStep::Choose,
            (at, _) => at,
        }
    }

    /// Each step's section of the Guide; none where the guide has no section for it.
    fn guide_part(&self, s: NonceStep) -> Option<&'static str> {
        match s {
            NonceStep::Check => Some("nonce-check.result"),
            NonceStep::Choose => None,
        }
    }

    fn answer(&self, s: NonceStep) -> Option<Checked> {
        match s {
            NonceStep::Choose => self.shown.as_ref().map(|s| Checked(s.name.duplicate())),
            NonceStep::Check => None,
        }
    }

    fn back_stop(&self) -> Option<NonceStep> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        self.shown.is_some()
    }

    /// No Cancel: the flow keeps nothing a person would lose.
    fn cancel(&self) -> CancelOffer {
        CancelOffer::NotOffered
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (NonceFlow, Fx) {
        (NonceFlow::new(), Fx::none())
    }

    /// The list is chosen from by its rows; the check's Done ends the flow.
    fn onward(&self, _view: &View<'_>) -> Onward<Never> {
        match self.at() {
            NonceStep::Choose => Onward::Hidden,
            NonceStep::Check => Onward::Ready,
        }
    }

    fn forward(&mut self, _cx: &Ctx<'_>) -> Result<Fx, Never> {
        Ok(match self.at() {
            NonceStep::Choose => Fx::none(),
            NonceStep::Check => Fx::none().out(Out::Leave(Ending::Finished)),
        })
    }

    /// Back from the check leaves that file, and with it any key found in it (F227).
    fn back(&mut self) -> Back {
        match self.at() {
            NonceStep::Check => {
                *self = NonceFlow::new();
                Back::Stepped
            }
            NonceStep::Choose => Back::Leave,
        }
    }

    fn open(&mut self, s: NonceStep) -> bool {
        match s {
            NonceStep::Check if self.shown.is_none() => false,
            NonceStep::Choose => {
                *self = NonceFlow::new();
                true
            }
            NonceStep::Check => {
                self.at = s;
                true
            }
        }
    }

    fn own(&mut self, m: NonceOwn, cx: &Ctx<'_>) -> Fx {
        match m {
            // A file on show stays; else the first file of Files to check is read, and with
            // none the list waits for one.
            NonceOwn::Open => {
                if self.shown.is_some() {
                    return self.follow(cx);
                }
                *self = NonceFlow::new();
                let s = cx.view.session;
                match s.inbox().iter().chain(s.outbox()).find(|f| checkable(f)) {
                    Some(f) => self.own(NonceOwn::Pick(f.id), cx),
                    None => Fx::none(),
                }
            }
            NonceOwn::Pick(id) => {
                let s = cx.view.session;
                if !s
                    .inbox()
                    .iter()
                    .chain(s.outbox())
                    .any(|f| f.id == id && checkable(f))
                {
                    return Fx::none().note(Said::NoSuchFile);
                }
                // Another file: what was found in the one before is let go with it.
                *self = NonceFlow::new();
                self.asked = Some(id);
                Fx::none().change(ReadFile(id), id, |id, done| {
                    FlowMsg::Own(NonceOwn::Read(id, done))
                })
            }
            NonceOwn::Read(id, Ok(bytes)) => self.read(cx, id, bytes.expose()),
            NonceOwn::Prevouts(id, Ok(bytes)) => self.prevouts(cx, id, Some(bytes.expose())),
            NonceOwn::Prevouts(id, Err(_)) => self.prevouts(cx, id, None),
            NonceOwn::Read(id, Err(_)) => {
                if self.asked == Some(id) {
                    self.asked = None;
                }
                Fx::none().note(Said::NoSuchFile)
            }
            NonceOwn::Input(at) => {
                if at.is_none_or(|i| self.has_input(i)) {
                    self.only = at;
                }
                Fx::none()
            }
            NonceOwn::Decode => match self.shown_id() {
                Some(id) => Fx::none().out(Out::DecodeFile(id)),
                None => Fx::none(),
            },
            NonceOwn::Files => Fx::none().out(Out::Files),
            NonceOwn::Noted => Fx::none(),
        }
    }

    /// A key or a wallet came or went, or the nonce history moved, while a check is on show: it
    /// is made or compared again, a key found kept.
    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> Fx {
        // A page left keeps the file on show, kept for the tile, as Check a signer's is; an ask
        // out is not waited on.
        if matches!(n, Notice::Left) {
            self.asked = None;
        }
        match n {
            Notice::Shared(Changed::Session(
                session::Changed::KeyCame(_)
                | session::Changed::KeyGone(_)
                | session::Changed::WalletCame(_)
                | session::Changed::WalletGone(_)
                | session::Changed::Network(_),
            ))
            | Notice::Shared(Changed::Vaults(vaults::Changed::Nonces)) => self.follow(cx),
            _ => Fx::none(),
        }
    }

    /// The person ended the flow: an ask out is not waited on.
    fn discard(&mut self) {
        self.asked = None;
    }

    fn refuses(&self, _m: &NonceOwn, _view: &View<'_>) -> Option<Never> {
        None
    }

    fn cancelled(&mut self) -> Ending {
        *self = NonceFlow::new();
        Ending::Cancelled
    }
}

impl NonceFlow {
    /// Whether the file on show has input `i`. A lookup.
    fn has_input(&self, i: usize) -> bool {
        self.shown
            .as_ref()
            .is_some_and(|s| i < s.psbt.inner().inputs.len())
    }

    /// How many signatures each input of the file on show has.
    pub(crate) fn sigs(&self) -> &[usize] {
        self.shown.as_ref().map_or(&[], |s| &s.sigs)
    }

    /// Whether the file on show is a finished transaction.
    pub(crate) fn finished(&self) -> bool {
        self.shown.as_ref().is_some_and(|s| s.finished)
    }
}
