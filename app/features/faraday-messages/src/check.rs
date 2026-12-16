//! Check a signed message: the flow and the check itself (`main`'s `Session::check_message`,
//! `screens/check_message.rs`).

use faraday_kernel::session::{FileKind, ReadFile};
use faraday_kernel::{
    AtLock, Back, CancelOffer, Carried, Ctx, Ending, FileId, FlowFx, FlowMsg, Message, Notice,
    Onward, Public, SampleAsk, StepFlow, Steps, Ticket, View, Waiting, WalletId,
};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::Text;
use faraday_port::ask::{Clipboard, Failure};
use faraday_port::bytes::Bytes;
use faraday_psbt::bitcoin::Address;
use faraday_psbt::message::{Error, Format as Standard, parse_signed, verify};
use faraday_text::secret::SecretText;

use crate::Out;
use crate::sign::Format;

/// The card the flow is on: the pick has no message yet, the result shows the check.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum CheckStep {
    /// The check flow's first step: where the signed message comes from.
    Pick,
    /// The check flow's second step: the verdict on the message.
    Result,
}

/// The farthest an address is looked for in a wallet, on each chain (`main`'s 100).
const LOOKED: u32 = 100;

/// Why a signature does not hold: `faraday_psbt::message::Error`, as a public value.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Why {
    /// The message's format is not one the check reads.
    UnsupportedFormat,
    /// The signature's variant is not one the check reads.
    UnsupportedVariant,
    /// The address is not of a kind the check reads.
    UnsupportedAddress,
    /// The signature is malformed.
    Malformed,
    /// The signature does not match the message and address.
    Invalid,
}

/// The verdict of `faraday_psbt::message::verify`.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The signature holds, in this format.
    Valid(Format),
    /// The signature does not hold, for this reason.
    Refused(Why),
}

/// Where the signing address was found among the wallets: the wallet, the chain and the index.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Found {
    /// The wallet the address belongs to.
    pub wallet: WalletId,
    /// Whether the address is on the change chain.
    pub change: bool,
    /// The address's index on its chain.
    pub index: u32,
}

/// What a signed message says and what the check made of it. Public: the message, its address
/// and its signature are not secret.
#[derive(Public, PartialEq, Eq)]
pub struct Report {
    /// The address that signed.
    pub address: Text,
    /// The message as signed.
    pub message: Text,
    /// The message with its hidden and direction characters marked, as it is drawn.
    pub shown: Text,
    /// What the check made of the signature.
    pub verdict: Verdict,
    /// Where the address was found among the wallets, if it was.
    pub found: Option<Found>,
}

/// What came of a text brought in: a report, or "not a signed message" for the network loaded
/// (the text does not parse, its address does not parse or is for another network).
#[derive(Public, PartialEq, Eq)]
pub enum Outcome {
    /// The text is not a signed message for the network loaded.
    NotSigned,
    /// The text is a signed message, with the check's report.
    Checked(Box<Report>),
}

/// Costs an address derivation per address tried, up to 202 for each wallet. Checks a signed
/// message and looks for its address among each wallet's receive and change addresses at
/// indexes 0 to 100. `None` where the text is not a signed message for the loaded network.
fn check_message(cx: &Ctx<'_>, text: &str) -> Option<Report> {
    let signed = parse_signed(text)?;
    let network = cx.view.session.keys().network();
    let address = signed
        .address
        .parse::<Address<_>>()
        .ok()?
        .require_network(network.into())
        .ok()?;
    let verdict = match verify(&address, &signed.message, &signed.signature) {
        Ok(checked) => Verdict::Valid(Format::of(checked.format)),
        Err(Error::UnsupportedFormat) => Verdict::Refused(Why::UnsupportedFormat),
        Err(Error::UnsupportedVariant) => Verdict::Refused(Why::UnsupportedVariant),
        Err(Error::UnsupportedAddress) => Verdict::Refused(Why::UnsupportedAddress),
        Err(Error::Malformed) => Verdict::Refused(Why::Malformed),
        Err(Error::Invalid) => Verdict::Refused(Why::Invalid),
    };
    let found = cx.view.session.wallets().iter().find_map(|w| {
        w.policy
            .find_address(cx.compute, network, &address, LOOKED)
            .map(|(change, index)| Found {
                wallet: w.id,
                change,
                index,
            })
    });
    Some(Report {
        address: signed.address,
        shown: Text::of(&faraday_text_field::visible::visible(&signed.message)),
        message: signed.message,
        verdict,
        found,
    })
}

impl Format {
    pub(crate) fn of(standard: Standard) -> Format {
        match standard {
            Standard::Bip322 => Format::Bip322,
            Standard::Bip137 => Format::Bip137,
        }
    }
}

/// Check a signed message's state: the file or text on show and what the check made of it.
#[derive(AtLock)]
pub struct CheckFlow {
    #[lock(public)]
    at: CheckStep,
    /// The name the message came under (a file's name, or the made message's).
    #[lock(session)]
    name: Option<Source>,
    /// What the check made of the text on show: public, and gone at a lock.
    #[lock(session)]
    outcome: Option<Outcome>,
    /// The read under way: begun at every file pressed and let go by Another and leaving, so only
    /// the answer of the last file pressed is checked.
    #[lock(public)]
    read: Waiting,
    /// The file of the Inbox being read, until the session answers.
    #[lock(public)]
    reading: Option<FileId>,
    /// Why the last file pressed or the paste was not checked, shown on the pick.
    #[lock(public)]
    problem: Option<CheckRefusal>,
    /// The clipboard's read under way: only its latest answer is taken.
    #[lock(public)]
    paste: Waiting,
}

faraday_kernel::plain_at_lock!(Outcome);
faraday_kernel::plain_at_lock!(Source);

/// What a message on show came under: a name, or a scan, which `present` words.
#[derive(Public, PartialEq, Eq)]
pub enum Source {
    /// The message came in under this name.
    Named(Text),
    /// The message came from a scan.
    Scanned,
    /// The message came from the clipboard.
    Pasted,
}

impl Source {
    fn duplicate(&self) -> Source {
        match self {
            Source::Named(name) => Source::Named(name.duplicate()),
            Source::Scanned => Source::Scanned,
            Source::Pasted => Source::Pasted,
        }
    }
}

/// The flow's own messages.
#[derive(Message)]
pub enum CheckOwn {
    /// A signed message came in (a file of Files, a paste, a scan, or the one Sign a message
    /// just made): checked at once. The text is withheld from the log.
    #[withheld]
    Brought {
        /// The name the message came under.
        name: Text,
        /// The signed message's text.
        text: Text,
    },
    /// A signed message a scan read: named as a scan is (a scan has no file name), checked at
    /// once. Withheld from the log.
    #[withheld]
    Scanned(Text),
    /// A signed message's file of the Inbox, by its handle: read, then checked under its name.
    File(FileId),
    /// The session's answer to a file's read, for the ticket that asked. Withheld from the log:
    /// it carries the file's bytes.
    #[withheld]
    Read(Ticket, FileId, Result<Bytes, KeysRefusal>),
    /// Another message: back to the pick.
    Another,
    /// Open the wallet the signing address matched.
    OpenWallet,
    /// Scan a message in.
    Scan,
    /// Paste a message: the clipboard is read.
    Paste,
    /// The clipboard's answer, for the read that asked. Withheld from the log: the text is the
    /// clipboard's, which may be anything.
    #[withheld]
    Clipboard(Ticket, Result<SecretText, Failure>),
    /// Open Files, where a signed message comes in.
    Files,
    /// **Bring in from** the stick that is in.
    Stick,
    /// Practice's Use a sample: the sample signed message comes into the Inbox, where the pick
    /// lists it.
    Sample,
}

/// Why a press is refused, or a file brought in was not checked.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum CheckRefusal {
    /// Open the wallet, with no wallet matched.
    NoWallet,
    /// The file is no longer in the Inbox, or the session could not read it
    /// (`decode_file_gone`).
    FileGone,
    /// The file is not text (`address_check_not_text`).
    NotText,
    /// The clipboard held nothing (`pasted_nothing`).
    PastedNothing,
}

impl CheckFlow {
    pub(crate) fn new() -> CheckFlow {
        CheckFlow {
            at: CheckStep::Pick,
            name: None,
            outcome: None,
            read: Waiting::default(),
            reading: None,
            problem: None,
            paste: Waiting::default(),
        }
    }

    /// Why the last file pressed was not checked.
    #[must_use]
    pub fn problem(&self) -> Option<CheckRefusal> {
        self.problem
    }

    /// Whether a file of the Inbox is being read.
    #[must_use]
    pub fn reading(&self) -> bool {
        self.reading.is_some()
    }

    /// The name and the outcome on show.
    pub fn shown(&self) -> Option<(&Source, &Outcome)> {
        Some((self.name.as_ref()?, self.outcome.as_ref()?))
    }

    /// The wallet the signing address matched.
    pub(crate) fn matched(&self) -> Option<Found> {
        match self.outcome.as_ref()? {
            Outcome::Checked(report) => report.found,
            Outcome::NotSigned => None,
        }
    }
}

impl StepFlow for CheckFlow {
    type Step = CheckStep;
    type Own = CheckOwn;
    type Out = Out;
    type Refusal = CheckRefusal;
    type Answer = Source;
    const JOBS: &'static [faraday_kernel::JobKind] = &[];

    fn steps(&self) -> Steps<CheckStep> {
        Steps {
            list: vec![CheckStep::Pick, CheckStep::Result],
            known: true,
        }
    }

    fn at(&self) -> CheckStep {
        self.at
    }

    /// The pick is answered once a message is on show, by the name it came under.
    /// Each step's section of the Guide.
    fn guide_part(&self, s: CheckStep) -> Option<&'static str> {
        Some(match s {
            CheckStep::Pick => "check-message.opening",
            CheckStep::Result => "check-message.verdict",
        })
    }

    fn answer(&self, s: CheckStep) -> Option<Source> {
        let (name, _) = self.shown()?;
        (s == CheckStep::Pick).then(|| name.duplicate())
    }

    fn back_stop(&self) -> Option<CheckStep> {
        None
    }

    fn running(&self) -> bool {
        self.reading.is_some()
    }

    fn begun(&self) -> bool {
        self.outcome.is_some()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (CheckFlow, FlowFx<CheckFlow>) {
        (CheckFlow::new(), FlowFx::<CheckFlow>::none())
    }

    fn onward(&self, _view: &View<'_>) -> Onward<CheckRefusal> {
        match self.at {
            // Bringing a message is a choice: a file or a scan moves on by itself.
            CheckStep::Pick => Onward::Hidden,
            CheckStep::Result => Onward::Ready,
        }
    }

    fn forward(&mut self, _cx: &Ctx<'_>) -> Result<FlowFx<CheckFlow>, CheckRefusal> {
        match self.at {
            CheckStep::Pick => Ok(FlowFx::<CheckFlow>::none()),
            CheckStep::Result => Ok(FlowFx::<CheckFlow>::none().out(Out::Leave(Ending::Finished))),
        }
    }

    fn back(&mut self) -> Back {
        match self.at {
            CheckStep::Result => {
                self.again();
                Back::Stepped
            }
            CheckStep::Pick => Back::Leave,
        }
    }

    fn open(&mut self, s: CheckStep) -> bool {
        match s {
            CheckStep::Pick => {
                self.again();
                true
            }
            CheckStep::Result => {
                self.outcome.is_some() && {
                    self.at = CheckStep::Result;
                    true
                }
            }
        }
    }

    fn own(&mut self, m: CheckOwn, cx: &Ctx<'_>) -> FlowFx<CheckFlow> {
        match m {
            CheckOwn::Brought { name, text } => self.bring(cx, Source::Named(name), &text),
            CheckOwn::Scanned(text) => self.bring(cx, Source::Scanned, &text),
            CheckOwn::File(id) => self.ask_file(id),
            CheckOwn::Read(ticket, id, done) => self.read(cx, ticket, id, done),
            CheckOwn::Another => {
                self.again();
                FlowFx::<CheckFlow>::none()
            }
            CheckOwn::OpenWallet => match self.matched() {
                Some(found) => FlowFx::<CheckFlow>::none().out(Out::Wallet(found.wallet)),
                None => FlowFx::<CheckFlow>::none(),
            },
            CheckOwn::Scan => {
                FlowFx::<CheckFlow>::none().out(Out::Scan(faraday_kernel::ScanFor::CheckMessage))
            }
            // Only where the product has a clipboard: Paste is drawn nowhere else.
            CheckOwn::Paste if cx.view.facts.abilities.clipboard => {
                self.problem = None;
                let ticket = self.paste.begin();
                FlowFx::<CheckFlow>::none().ask(Clipboard, ticket, |t, a| {
                    FlowMsg::Own(CheckOwn::Clipboard(t, a))
                })
            }
            CheckOwn::Paste => FlowFx::<CheckFlow>::none(),
            CheckOwn::Clipboard(ticket, answer) => self.pasted(cx, ticket, answer),
            CheckOwn::Files => FlowFx::<CheckFlow>::none().out(Out::Files),
            CheckOwn::Stick => FlowFx::<CheckFlow>::none().out(Out::Stick),
            CheckOwn::Sample => FlowFx::<CheckFlow>::none().out(Out::Sample(SampleAsk::Message)),
        }
    }

    /// A page left keeps the check as it is; a read still out is let go, so its answer is
    /// dropped.
    fn notice(&mut self, n: &Notice<'_>, _cx: &Ctx<'_>) -> FlowFx<CheckFlow> {
        if matches!(n, Notice::Left) {
            self.let_go();
        }
        FlowFx::<CheckFlow>::none()
    }

    /// The person ended the flow: it holds no typed field (the name and outcome are public, the
    /// text checked is the Files area's); a read still out is let go.
    fn discard(&mut self) {
        self.let_go();
    }

    fn refuses(&self, m: &CheckOwn, view: &View<'_>) -> Option<CheckRefusal> {
        match m {
            CheckOwn::OpenWallet if self.matched().is_none() => Some(CheckRefusal::NoWallet),
            CheckOwn::File(id) if !message_file(view, *id) => Some(CheckRefusal::FileGone),
            CheckOwn::OpenWallet
            | CheckOwn::File(_)
            | CheckOwn::Read(..)
            | CheckOwn::Brought { .. }
            | CheckOwn::Scanned(_)
            | CheckOwn::Another
            | CheckOwn::Scan
            | CheckOwn::Paste
            | CheckOwn::Clipboard(..)
            | CheckOwn::Files
            | CheckOwn::Stick
            | CheckOwn::Sample => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
}

impl CheckFlow {
    /// A read still out is let go, so its answer is dropped.
    fn let_go(&mut self) {
        self.reading = None;
        self.read.forget();
        self.paste.forget();
    }

    /// A message came in under a name: checked, and its result on show.
    fn bring(&mut self, cx: &Ctx<'_>, name: Source, text: &Text) -> FlowFx<CheckFlow> {
        self.outcome = Some(match check_message(cx, text) {
            Some(report) => Outcome::Checked(Box::new(report)),
            None => Outcome::NotSigned,
        });
        self.name = Some(name);
        self.problem = None;
        self.at = CheckStep::Result;
        FlowFx::<CheckFlow>::none()
    }

    /// Back to the pick, with nothing on show; the waits are carried over the rebuild, so a read
    /// or a paste still out is dropped and the next one never has its number.
    fn again(&mut self) {
        let read = self.read.carry();
        let paste = self.paste.carry();
        *self = CheckFlow::new();
        self.read = read;
        self.paste = paste;
    }

    /// The clipboard's answer to the live paste: its text is checked, as a pasted message; an
    /// empty clipboard is said on the pick.
    fn pasted(
        &mut self,
        cx: &Ctx<'_>,
        ticket: Ticket,
        answer: Result<SecretText, Failure>,
    ) -> FlowFx<CheckFlow> {
        if !self.paste.take(ticket) {
            return FlowFx::<CheckFlow>::none();
        }
        match answer {
            Ok(text) if !text.as_str().trim().is_empty() => {
                self.bring(cx, Source::Pasted, &Text::of(text.as_str()))
            }
            Ok(_) | Err(_) => {
                self.problem = Some(CheckRefusal::PastedNothing);
                FlowFx::<CheckFlow>::none()
            }
        }
    }

    /// Asks the session for the file's bytes under a new ticket; the pick waits for the answer.
    fn ask_file(&mut self, id: FileId) -> FlowFx<CheckFlow> {
        let ticket = self.read.begin();
        self.reading = Some(id);
        self.problem = None;
        FlowFx::<CheckFlow>::none().change(ReadFile(id), (ticket, id), |(ticket, id), done| {
            FlowMsg::Own(CheckOwn::Read(ticket, id, done))
        })
    }

    /// The session's answer to the live read: a text file is checked under its name; a file
    /// gone or not text is said on the pick.
    fn read(
        &mut self,
        cx: &Ctx<'_>,
        ticket: Ticket,
        id: FileId,
        done: Result<Bytes, KeysRefusal>,
    ) -> FlowFx<CheckFlow> {
        if self.reading != Some(id) || !self.read.take(ticket) {
            return FlowFx::<CheckFlow>::none();
        }
        self.reading = None;
        let name = cx
            .view
            .session
            .inbox()
            .iter()
            .find(|f| f.id == id)
            .map(|f| f.name.duplicate());
        let (Ok(bytes), Some(name)) = (done, name) else {
            self.problem = Some(CheckRefusal::FileGone);
            return FlowFx::<CheckFlow>::none();
        };
        match std::str::from_utf8(bytes.expose()) {
            Ok(text) => self.bring(cx, Source::Named(name), &Text::of(text)),
            Err(_) => {
                self.problem = Some(CheckRefusal::NotText);
                FlowFx::<CheckFlow>::none()
            }
        }
    }
}

/// Whether the file is in the Inbox and was read as a signed message: the files the pick lists.
/// The Inbox holds a signed message's file: the Pick step lists them, else says it holds none.
pub(crate) fn holds_message(view: &View<'_>) -> bool {
    view.session
        .inbox()
        .iter()
        .any(|f| f.kind == FileKind::Message)
}

pub(crate) fn message_file(view: &View<'_>, id: FileId) -> bool {
    view.session
        .inbox()
        .iter()
        .any(|f| f.id == id && f.kind == FileKind::Message)
}
