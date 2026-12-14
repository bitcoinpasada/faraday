//! Decode a transaction as a step flow (`docs/FLOW-CONTAINER.md` §8): Transaction, where it is
//! chosen (a held file, a scan, or Type it's field), then Result, the transaction taken apart.
//! A tool left before its end keeps its result as a flow in progress; the typed text goes.

use faraday_kernel::Never;
use faraday_kernel::session::{FileKind, ReadFile, TakeFile};
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{
    AtLock, Back, CancelOffer, Carried, Ctx, Ending, FileId, FlowFx, FlowMsg, JobKind, Message,
    Notice, Onward, Public, ScanFor, StepFlow, Steps, View,
};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_text_field::{Last, Msg as FieldMsg};

use crate::Out;
use crate::state::Shown;
use crate::tx::{self, AmountsFrom, Read, Source};
use crate::typed::{TYPED_MAX, Typed, Why};
use crate::update::{Said, file_name, taken};

/// The card the flow is on.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum DecodeStep {
    /// The transaction is chosen: a held file, a scan, or typed.
    Transaction,
    /// The transaction taken apart.
    Result,
}

/// The flow's own messages.
#[derive(Message)]
pub enum DecodeOwn {
    /// Type it: the field opens.
    TypeIt,
    /// Another transaction: the field again, its text kept to be mended, the result gone.
    Another,
    /// A key, a pointer press, Shift or what the last frame drew, for Type it's field: the
    /// text-field part's own message (the caret, a character mended in the middle, Enter as
    /// Next). Withheld: it carries typed characters and a fill, which may be a mistyped secret.
    #[withheld]
    Field(FieldMsg),
    /// The clipboard's text, for the field. Withheld, as the text typed is.
    #[withheld]
    Pasted(SecretText),
    /// A scan's answer: the text is read as if typed, and Next pressed.
    #[withheld]
    Scanned(SecretText),
    /// A scan's answer that is no UTF-8 (a binary PSBT, or a UR or BBQr PSBT assembled to its
    /// bytes): read as a PSBT, by the reader the typed text takes; the field is left as it was.
    #[withheld]
    ScannedCode(Bytes),
    /// The field's Clear.
    Clear,
    /// The transaction's hex is shown or hidden.
    Hex,
    /// The transaction as a code on the QR sheet.
    Code,
    /// A held file is decoded.
    File(FileId),
    /// The session's answer to a file asked for.
    #[withheld]
    Taken(FileId, Result<Bytes, KeysRefusal>),
    /// Scan a transaction.
    Scan,
    /// Open Files, where a transaction is brought in.
    Files,
    /// A PSBT of Files read, for a finished transaction's amounts going in.
    #[withheld]
    Read(FileId, Result<Bytes, KeysRefusal>),
    /// Load a wallet: Restore opens, and Decode is where Back and the loaded wallet return.
    LoadWallet,
}

/// Decode's flow: the step, Type it's field and the transaction on show. A lock drops both.
#[derive(AtLock)]
pub struct DecodeFlow {
    #[lock(public)]
    at: DecodeStep,
    /// Type it's field, while open.
    #[lock(typed)]
    typed: Option<Typed>,
    #[lock(session)]
    shown: Option<Shown>,
}

type Fx = FlowFx<DecodeFlow>;

impl DecodeFlow {
    pub(crate) fn new() -> DecodeFlow {
        DecodeFlow {
            at: DecodeStep::Transaction,
            typed: None,
            shown: None,
        }
    }

    pub(crate) fn typed(&self) -> Option<&Typed> {
        self.typed.as_ref()
    }

    /// The shown transaction, serialized and in hex: the text of its code on the QR sheet.
    fn transaction_hex(&self) -> Option<Text> {
        self.shown().map(|on| {
            Text::of(&faraday_crypto::hex::encode_string(
                &faraday_bip::bitcoin::consensus::serialize(&on.decoded.tx),
            ))
        })
    }

    pub(crate) fn shown(&self) -> Option<&Shown> {
        self.shown.as_ref()
    }

    /// A transaction taken apart is on show, on the Result card.
    pub(crate) fn show(&mut self, shown: Shown) {
        self.shown = Some(shown);
        self.at = DecodeStep::Result;
    }

    pub(crate) fn toggle_hex(&mut self) {
        if let Some(s) = self.shown.as_mut() {
            s.show_hex = !s.show_hex;
        }
    }

    /// The field opens (empty, or as it was), with the caret in it.
    fn open_typed(&mut self, cx: &Ctx<'_>) {
        self.at = DecodeStep::Transaction;
        self.typed
            .get_or_insert_with(Typed::new)
            .apply(FieldMsg::Focus, cx);
    }

    /// The clipboard's or a scan's text replaces the field's, the caret at its end. Nothing, or
    /// over [`TYPED_MAX`], leaves what was typed and says why under the field. Returns whether
    /// it was taken.
    fn paste(&mut self, text: SecretText, cx: &Ctx<'_>) -> bool {
        let Some(t) = self.typed.as_mut() else {
            return false;
        };
        let why = if text.as_str().is_empty() {
            Some(Why::PastedNothing)
        } else if text.len() > TYPED_MAX {
            Some(Why::TooLarge)
        } else {
            None
        };
        t.refuse(why);
        if why.is_some() {
            return false;
        }
        t.apply(FieldMsg::Fill(text), cx);
        true
    }

    /// Costs what `tx::read` and `take_apart` cost: the field's text is read, and the Result card
    /// opens on what it is; otherwise the field says why, and so does a note.
    fn read_field(&mut self, cx: &Ctx<'_>, source: Source) -> Fx {
        let Some(t) = self.typed.as_mut() else {
            return Fx::none();
        };
        match t.next(cx.compute) {
            Some(read) => self.take_apart(cx, read, source),
            None => Fx::none().note(Said::Why(Why::NotATransaction)),
        }
    }

    /// Costs what `tx::decode` costs. A PSBT is taken apart as it states its amounts; a finished
    /// transaction has no amounts going in here (the Inbox's PSBTs are `tx::amounts_in`'s).
    fn take_apart(&mut self, cx: &Ctx<'_>, read: Read, source: Source) -> Fx {
        let finished = matches!(read, Read::Transaction(_));
        let (tx, prevouts, from) = match read {
            Read::Psbt(p) => {
                let prevouts = tx::prevouts_of(&p);
                (
                    p.unsigned_tx().clone(),
                    prevouts,
                    AmountsFrom::Psbt(source.clone()),
                )
            }
            Read::Transaction(tx) => {
                let (prevouts, from) = tx::amounts_in(&tx, &[]);
                (tx, prevouts, from)
            }
        };
        match tx::decode(
            cx.compute,
            &tx,
            &prevouts,
            cx.view.session.wallets(),
            cx.view.mode.network,
            source,
        ) {
            Ok(mut decoded) => {
                decoded.amounts_from = from;
                self.show(Shown::new(decoded));
                if finished {
                    self.ask_psbts(cx)
                } else {
                    Fx::none()
                }
            }
            Err(refused) => Fx::none().note(Said::Refused(refused)),
        }
    }
}

/// The Inbox holds a file read as a transaction: the Transaction step's pick lists them.
pub(crate) fn holds_transaction(view: &View<'_>) -> bool {
    view.session
        .inbox()
        .iter()
        .any(|f| f.kind == FileKind::Transaction)
}

impl DecodeFlow {
    /// A finished transaction is on show: every PSBT of Files that holds no secret is read, for
    /// the amounts its inputs spend (`docs/COMPARE.md` §2.2). The transaction shows at once, its
    /// amounts as not known until the reads are in.
    fn ask_psbts(&mut self, cx: &Ctx<'_>) -> Fx {
        let s = cx.view.session;
        let ids: Vec<FileId> = s
            .inbox()
            .iter()
            .chain(s.outbox())
            .filter(|f| !f.secret && f.kind == FileKind::Psbt)
            .map(|f| f.id)
            .collect();
        let Some(on) = self.shown.as_mut() else {
            return Fx::none();
        };
        on.waiting = ids.clone();
        on.psbts.clear();
        let mut fx = Fx::none();
        for id in ids {
            fx = fx.change(ReadFile(id), id, |id, done| {
                FlowMsg::Own(DecodeOwn::Read(id, done))
            });
        }
        fx
    }

    /// Costs a PSBT parse, and once the last read is in what `tx::decode` costs. A PSBT of Files
    /// arrived for the transaction on show; with every one in, the amounts are taken from those
    /// of this unsigned transaction. A read after a lock or a newer transaction finds nothing
    /// waiting for it.
    fn read_psbt(&mut self, cx: &Ctx<'_>, id: FileId, bytes: Option<&[u8]>) {
        let Some(on) = self.shown.as_mut() else {
            return;
        };
        let Some(at) = on.waiting.iter().position(|w| *w == id) else {
            return;
        };
        on.waiting.remove(at);
        if let (Some(bytes), Some(name)) = (bytes, file_name(cx, id))
            && let Some(psbt) = faraday_psbt::Psbt::read(cx.compute, bytes)
        {
            on.psbts.push((Source::File(name), psbt));
        }
        if !on.waiting.is_empty() || on.psbts.is_empty() {
            return;
        }
        let have: Vec<(Source, &faraday_psbt::Psbt)> =
            on.psbts.iter().map(|(n, p)| (n.clone(), p)).collect();
        let (prevouts, from) = tx::amounts_in(&on.decoded.tx, &have);
        // An amount over the most money refuses the whole: the transaction stays as it was.
        if let Ok(mut decoded) = tx::decode(
            cx.compute,
            &on.decoded.tx,
            &prevouts,
            cx.view.session.wallets(),
            cx.view.mode.network,
            on.decoded.source.clone(),
        ) {
            decoded.amounts_from = from;
            on.decoded = decoded;
        }
    }
}

impl StepFlow for DecodeFlow {
    type Step = DecodeStep;
    type Own = DecodeOwn;
    type Out = Out;
    type Refusal = Never;
    type Answer = Source;
    const JOBS: &'static [JobKind] = &[];

    fn steps(&self) -> Steps<DecodeStep> {
        Steps {
            list: vec![DecodeStep::Transaction, DecodeStep::Result],
            known: true,
        }
    }

    /// The Result card only while a transaction is on show (a lock drops it).
    fn at(&self) -> DecodeStep {
        match self.shown {
            Some(_) => self.at,
            None => DecodeStep::Transaction,
        }
    }

    /// Each step's section of the Guide.
    fn guide_part(&self, s: DecodeStep) -> Option<&'static str> {
        Some(match s {
            DecodeStep::Transaction => "decode.opening",
            DecodeStep::Result => "decode.summary",
        })
    }

    fn answer(&self, s: DecodeStep) -> Option<Source> {
        match s {
            DecodeStep::Transaction => self.shown.as_ref().map(|on| on.decoded.source.clone()),
            DecodeStep::Result => None,
        }
    }

    fn back_stop(&self) -> Option<DecodeStep> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    /// A transaction on show, or text in the field.
    fn begun(&self) -> bool {
        self.shown.is_some() || self.typed.as_ref().is_some_and(|t| !t.text().is_empty())
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (DecodeFlow, Fx) {
        (DecodeFlow::new(), Fx::none())
    }

    /// Next reads Type it's field while it is open; the other ways in go on by their own
    /// presses. Done ends the flow from its result.
    fn onward(&self, _view: &View<'_>) -> Onward<Never> {
        match self.at() {
            DecodeStep::Transaction if self.typed.is_some() => Onward::Ready,
            DecodeStep::Transaction => Onward::Hidden,
            DecodeStep::Result => Onward::Ready,
        }
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<Fx, Never> {
        Ok(match self.at() {
            DecodeStep::Transaction => self.read_field(cx, Source::Typed),
            // Done: the flow is over, so nothing of it stays to be gone back to.
            DecodeStep::Result => {
                *self = DecodeFlow::new();
                Fx::none().out(Out::Leave(Ending::Finished))
            }
        })
    }

    fn back(&mut self) -> Back {
        match self.at() {
            DecodeStep::Result => {
                self.at = DecodeStep::Transaction;
                Back::Stepped
            }
            DecodeStep::Transaction => Back::Leave,
        }
    }

    fn open(&mut self, s: DecodeStep) -> bool {
        match s {
            DecodeStep::Transaction => {
                self.at = DecodeStep::Transaction;
                true
            }
            DecodeStep::Result => {
                self.shown.is_some() && {
                    self.at = DecodeStep::Result;
                    true
                }
            }
        }
    }

    fn own(&mut self, m: DecodeOwn, cx: &Ctx<'_>) -> Fx {
        match m {
            DecodeOwn::TypeIt => {
                self.open_typed(cx);
                Fx::none()
            }
            DecodeOwn::Another => {
                self.shown = None;
                self.open_typed(cx);
                Fx::none()
            }
            DecodeOwn::Field(m) => {
                let Some(t) = self.typed.as_mut() else {
                    return Fx::none();
                };
                t.apply(m, cx);
                match t.after_field() {
                    // Enter is Next.
                    Last::Enter => self.read_field(cx, Source::Typed),
                    _ => Fx::none(),
                }
            }
            DecodeOwn::Pasted(text) => {
                self.paste(text, cx);
                Fx::none()
            }
            DecodeOwn::Scanned(text) => {
                self.shown = None;
                self.open_typed(cx);
                if self.paste(text, cx) {
                    self.read_field(cx, Source::Scanned)
                } else {
                    // The answer was empty or too large: the field says so, and so does a note.
                    match self.typed.as_ref().and_then(Typed::refused) {
                        Some(why) => Fx::none().note(Said::Why(why)),
                        None => Fx::none(),
                    }
                }
            }
            DecodeOwn::ScannedCode(code) => {
                self.shown = None;
                // Bytes are no hex: only a PSBT is taken, anything else is refused as typed is.
                match tx::read(cx.compute, code.expose().as_slice(), true) {
                    Some(read) => self.take_apart(cx, read, Source::Scanned),
                    None => Fx::none().note(Said::Why(Why::NotATransaction)),
                }
            }
            DecodeOwn::Clear => {
                if let Some(t) = self.typed.as_mut() {
                    t.apply(FieldMsg::Clear, cx);
                    t.refuse(None);
                }
                Fx::none()
            }
            DecodeOwn::Hex => {
                self.toggle_hex();
                Fx::none()
            }
            DecodeOwn::Code => match self.transaction_hex() {
                Some(hex) => Fx::none().out(Out::Code(faraday_kernel::CodeOf::Transaction, hex)),
                None => Fx::none(),
            },
            DecodeOwn::File(id) => Fx::none().change(TakeFile(id), id, |id, done| {
                FlowMsg::Own(DecodeOwn::Taken(id, done))
            }),
            DecodeOwn::Taken(id, Ok(bytes)) => match taken(cx, id, bytes.expose()) {
                Ok((read, source)) => self.take_apart(cx, read, source),
                Err(said) => Fx::none().note(said),
            },
            DecodeOwn::Taken(_, Err(_)) => Fx::none().note(Said::NoSuchFile),
            DecodeOwn::Scan => Fx::none().out(Out::Scan(ScanFor::Psbt)),
            DecodeOwn::Files => Fx::none().out(Out::Files),
            DecodeOwn::LoadWallet => Fx::none().out(Out::LoadWallet),
            DecodeOwn::Read(id, Ok(bytes)) => {
                self.read_psbt(cx, id, Some(bytes.expose()));
                Fx::none()
            }
            DecodeOwn::Read(id, Err(_)) => {
                self.read_psbt(cx, id, None);
                Fx::none()
            }
        }
    }

    /// A wallet loaded or dropped, or another network: what each output pays is looked up again
    /// for the wallets the session holds now.
    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> Fx {
        if let Notice::Shared(Changed::Session(
            session::Changed::WalletCame(_)
            | session::Changed::WalletGone(_)
            | session::Changed::Network(_),
        )) = n
            && let Some(on) = self.shown.as_mut()
        {
            tx::relook(
                cx.compute,
                &mut on.decoded,
                cx.view.session.wallets(),
                cx.view.mode.network,
            );
        }
        Fx::none()
    }

    /// The person ended the flow: the typed text goes (it may be a mistyped secret).
    fn discard(&mut self) {
        self.typed = None;
    }

    fn refuses(&self, _m: &DecodeOwn, _view: &View<'_>) -> Option<Never> {
        None
    }

    fn cancelled(&mut self) -> Ending {
        *self = DecodeFlow::new();
        Ending::Cancelled
    }
}
