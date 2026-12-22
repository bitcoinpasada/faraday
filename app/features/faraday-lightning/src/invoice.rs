//! Decode a Lightning invoice: a BOLT 11 invoice or a BOLT 12 offer, typed, pasted or scanned
//! and taken apart (`main`'s `invoice/mod.rs`, `flow.rs`).
//!
//! Read only: nothing is paid, signed or stored. The reading is `faraday_codec::bolt11::decode`'s
//! or `bolt12::decode`'s, which refuse what the standards say to refuse; neither takes a
//! `Compute` token. The flow keeps what was read as a value; `present` arranges the rows and
//! words the refusals.

use faraday_codec::{bolt11, bolt12};
use faraday_kernel::session::ReadFile;
use faraday_kernel::{
    AtLock, Back, CancelOffer, Carried, Ctx, Ending, FileId, FlowFx, FlowMsg, Message, Onward,
    Public, ScanFor, StepFlow, Steps, Ticket, View, Waiting,
};
use faraday_port::ask::{Clipboard, Failure};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_text_field::{Last, Rules};

use crate::Out;

/// The most characters the field takes: more than any invoice is read at (`bolt12::MAX_LEN`, the
/// longer), so a text that is too long is refused by name (`main`'s `FIELD_MAX`).
pub const FIELD_MAX: usize = bolt12::MAX_LEN + 64;

/// The card the flow is on.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum InvoiceStep {
    /// The invoice flow's first step: the field to paste or scan an invoice into.
    Input,
    /// The invoice flow's second step: what the invoice or offer says.
    Result,
}

/// What reading the text gave: an invoice, an offer, or the standard's refusal of it.
pub enum Read {
    /// A BOLT 11 invoice that decoded.
    Invoice(Box<bolt11::Invoice>),
    /// A BOLT 12 offer that decoded.
    Offer(Box<bolt12::Offer>),
    /// A BOLT 11 invoice that was refused, with the reason.
    Refused(bolt11::Error),
    /// A BOLT 12 offer that was refused, with the reason.
    OfferRefused(bolt12::Error),
}

// An invoice or an offer is public; a lock drops it with the `Option` that holds it.
faraday_kernel::plain_at_lock!(Read);

/// Decode's state: the text in the field and what reading it gave.
#[derive(AtLock)]
pub struct InvoiceFlow {
    #[lock(public)]
    at: InvoiceStep,
    /// The text typed or scanned: a pasted invoice is no secret, but the field is the part's.
    #[lock(typed)]
    field: faraday_text_field::State,
    /// `None` before the first decode and after the text changes.
    #[lock(session)]
    read: Option<Read>,
    /// The clipboard or the file asked for.
    #[lock(session)]
    asked: Waiting,
}

/// The flow's own messages.
#[derive(Message)]
pub enum InvoiceOwn {
    /// A key or a press on the field. Withheld: it carries typed characters.
    #[withheld]
    Field(faraday_text_field::Msg),
    /// A text came in (a scan, a read card's way over, a paste): it fills the field and is
    /// decoded at once. Withheld.
    #[withheld]
    Brought(Text),
    /// Decode the text in the field.
    Decode,
    /// Empty the field.
    Clear,
    /// Scan an invoice into the field.
    Scan,
    /// The clipboard's text into the field, decoded at once.
    Paste,
    /// The clipboard's answer to the ask under this ticket. Withheld, as the text typed is.
    #[withheld]
    Clipboard(Ticket, Result<SecretText, Failure>),
    /// A text file in Files into the field, decoded at once.
    File(FileId),
    /// The file's bytes, answered to the ask under this ticket. Withheld.
    #[withheld]
    Filed(Ticket, Result<Bytes, faraday_keys::Refusal>),
}

/// Why a press is refused: nothing of Decode's is (Decode with an empty field reads nothing, as in
/// `main`; Paste is offered only where the product has a clipboard).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum InvoiceRefusal {}

impl InvoiceFlow {
    /// An invoice typed and not decoded yet is in the field.
    pub(crate) fn holds_typed(&self) -> bool {
        self.read.is_none() && !self.field.is_empty()
    }

    pub(crate) fn new() -> InvoiceFlow {
        InvoiceFlow {
            at: InvoiceStep::Input,
            field: faraday_text_field::State::new(Rules::public().capped(FIELD_MAX)),
            read: None,
            asked: Waiting::default(),
        }
    }

    /// The page as it opens. The count of asks goes on, so the clipboard's or a file's late
    /// answer to an ask made before is never taken for a later one's.
    fn restart(&mut self) {
        *self = InvoiceFlow {
            asked: self.asked.carry(),
            ..InvoiceFlow::new()
        };
    }

    /// The field, for `present`.
    pub fn field(&self) -> &faraday_text_field::State {
        &self.field
    }

    /// What decoding the text gave, once decoded.
    pub fn read(&self) -> Option<&Read> {
        self.read.as_ref()
    }

    fn blank(&self) -> bool {
        self.field.secret().as_str().trim().is_empty()
    }

    /// Reads the text in the field, once; the Result card opens on it.
    fn decode(&mut self) {
        if self.blank() {
            return;
        }
        let text = self.field.secret().as_str();
        self.read = Some(if is_offer(text) {
            match bolt12::decode(text) {
                Ok(o) => Read::Offer(Box::new(o)),
                Err(e) => Read::OfferRefused(e),
            }
        } else {
            match bolt11::decode(text) {
                Ok(i) => Read::Invoice(Box::new(i)),
                Err(e) => Read::Refused(e),
            }
        });
        self.at = InvoiceStep::Result;
    }

    /// A key or press on the field: a character other than white space and Enter, which
    /// decodes, and Backspace. A change of the text drops what was read.
    fn typed(&mut self, m: faraday_text_field::Msg, cx: &Ctx<'_>) -> FlowFx<InvoiceFlow> {
        if let faraday_text_field::Msg::Key(Key::Char(c)) = &m
            && (c.is_control() || c.is_whitespace())
        {
            return FlowFx::<InvoiceFlow>::none();
        }
        let before = self.field.secret().clone();
        let fx = faraday_text_field::update(&mut self.field, m, cx).lift(
            |m| FlowMsg::Own(InvoiceOwn::Field(m)),
            |never| match never {},
        );
        if !before.ct_eq(self.field.secret()) {
            self.read = None;
        }
        if self.field.last() == Last::Enter {
            self.decode();
        }
        fx
    }

    fn fill(&mut self, text: &str, cx: &Ctx<'_>) {
        let mut taken = faraday_text::Text::new();
        for c in text.chars().take(FIELD_MAX) {
            taken.push(c);
        }
        let _ = faraday_text_field::update(
            &mut self.field,
            faraday_text_field::Msg::Fill(SecretText::of(&taken)),
            cx,
        );
        self.read = None;
    }
}

/// Whether the text is an offer, an invoice request or another BOLT 12 form, told by its prefix
/// after any `lightning:`.
fn is_offer(text: &str) -> bool {
    let t = text.trim();
    let t = match t.get(..10) {
        Some(p) if p.eq_ignore_ascii_case("lightning:") => t[10..].trim_start(),
        _ => t,
    };
    ["lno1", "lnr1", "lni1"]
        .iter()
        .any(|p| t.get(..4).is_some_and(|h| h.eq_ignore_ascii_case(p)))
}

impl StepFlow for InvoiceFlow {
    type Step = InvoiceStep;
    type Own = InvoiceOwn;
    type Out = Out;
    type Refusal = InvoiceRefusal;
    type Answer = Text;
    const JOBS: &'static [faraday_kernel::JobKind] = &[];

    fn steps(&self) -> Steps<InvoiceStep> {
        Steps {
            list: vec![InvoiceStep::Input, InvoiceStep::Result],
            known: true,
        }
    }

    fn at(&self) -> InvoiceStep {
        self.at
    }

    /// Each step's section of the Guide; none where the guide has no section for it.
    fn guide_part(&self, s: InvoiceStep) -> Option<&'static str> {
        match s {
            InvoiceStep::Input => Some("invoice.field"),
            InvoiceStep::Result => None,
        }
    }

    fn answer(&self, s: InvoiceStep) -> Option<Text> {
        (s == InvoiceStep::Input && self.read.is_some())
            .then(|| Text::of(self.field.secret().as_str()))
    }

    fn back_stop(&self) -> Option<InvoiceStep> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        !self.field.is_empty()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (InvoiceFlow, FlowFx<InvoiceFlow>) {
        (InvoiceFlow::new(), FlowFx::<InvoiceFlow>::none())
    }

    fn onward(&self, _view: &View<'_>) -> Onward<InvoiceRefusal> {
        // Decode with an empty field reads nothing and refuses nothing.
        Onward::Ready
    }

    fn forward(&mut self, _cx: &Ctx<'_>) -> Result<FlowFx<InvoiceFlow>, InvoiceRefusal> {
        if self.at == InvoiceStep::Result {
            return Ok(FlowFx::<InvoiceFlow>::none().out(Out::Leave(Ending::Finished)));
        }
        self.decode();
        Ok(FlowFx::<InvoiceFlow>::none())
    }

    fn back(&mut self) -> Back {
        match self.at {
            InvoiceStep::Result => {
                self.at = InvoiceStep::Input;
                Back::Stepped
            }
            InvoiceStep::Input => Back::Leave,
        }
    }

    fn open(&mut self, s: InvoiceStep) -> bool {
        match s {
            InvoiceStep::Input => {
                self.at = InvoiceStep::Input;
                true
            }
            InvoiceStep::Result => {
                self.read.is_some() && {
                    self.at = InvoiceStep::Result;
                    true
                }
            }
        }
    }

    fn own(&mut self, m: InvoiceOwn, cx: &Ctx<'_>) -> FlowFx<InvoiceFlow> {
        match m {
            InvoiceOwn::Field(m) => return self.typed(m, cx),
            InvoiceOwn::Brought(text) => {
                self.fill(&text, cx);
                self.decode();
            }
            InvoiceOwn::Decode => self.decode(),
            InvoiceOwn::Clear => self.restart(),
            InvoiceOwn::Scan => {
                return FlowFx::<InvoiceFlow>::none().out(Out::Scan(ScanFor::Invoice));
            }
            InvoiceOwn::Paste if !cx.view.facts.abilities.clipboard => {}
            InvoiceOwn::Paste => {
                let ticket = self.asked.begin();
                return FlowFx::<InvoiceFlow>::none().ask(Clipboard, ticket, |t, a| {
                    FlowMsg::Own(InvoiceOwn::Clipboard(t, a))
                });
            }
            // An empty clipboard fills nothing.
            InvoiceOwn::Clipboard(ticket, answer) => {
                if let (true, Ok(text)) = (self.asked.take(ticket), answer) {
                    self.fill(text.as_str(), cx);
                    self.decode();
                }
            }
            InvoiceOwn::File(id) => {
                let ticket = self.asked.begin();
                return FlowFx::<InvoiceFlow>::none().change(ReadFile(id), ticket, |t, done| {
                    FlowMsg::Own(InvoiceOwn::Filed(t, done))
                });
            }
            // A file's text, as `main` read it: each stray byte a stand-in, white space around
            // it dropped. A file gone fills nothing.
            InvoiceOwn::Filed(ticket, done) => {
                if let (true, Ok(bytes)) = (self.asked.take(ticket), done) {
                    let text = faraday_text::Text::from_utf8_lossy(bytes.expose());
                    self.fill(text.trim(), cx);
                    self.decode();
                }
            }
        }
        FlowFx::<InvoiceFlow>::none()
    }

    /// The person ended the flow: it starts afresh.
    fn discard(&mut self) {
        self.restart();
    }

    fn refuses(&self, m: &InvoiceOwn, _view: &View<'_>) -> Option<InvoiceRefusal> {
        match m {
            InvoiceOwn::Decode
            | InvoiceOwn::Field(_)
            | InvoiceOwn::Brought(_)
            | InvoiceOwn::Clear
            | InvoiceOwn::Scan
            | InvoiceOwn::Paste
            | InvoiceOwn::Clipboard(..)
            | InvoiceOwn::File(_)
            | InvoiceOwn::Filed(..) => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
}
