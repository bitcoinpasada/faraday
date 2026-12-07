//! Check a signed message: the flow and the check itself (`main`'s `Session::check_message`,
//! `screens/check_message.rs`).

use faraday_kernel::{
    AtLock, Back, CancelOffer, Carried, Ctx, Ending, FlowFx, Message, Notice, Onward, Public,
    StepFlow, Steps, View, WalletId, Width,
};
use faraday_port::Text;
use faraday_psbt::bitcoin::Address;
use faraday_psbt::message::{Error, Format as Standard, parse_signed, verify};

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
}

impl Source {
    fn duplicate(&self) -> Source {
        match self {
            Source::Named(name) => Source::Named(name.duplicate()),
            Source::Scanned => Source::Scanned,
        }
    }
}

/// The flow's own messages.
#[derive(Message)]
pub enum CheckOwn {
    /// A signed message came in (a file of Files, a paste, a scan, the Practice sample, or the
    /// one Sign a message just made): checked at once. The text is withheld from the log.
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
    /// Another message: back to the pick.
    Another,
    /// Open the wallet the signing address matched.
    OpenWallet,
    /// Scan a message in.
    Scan,
}

/// Why a press is refused: nothing of Check a signed message's own is.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum CheckRefusal {
    /// Open the wallet, with no wallet matched.
    NoWallet,
}

impl CheckFlow {
    pub(crate) fn new() -> CheckFlow {
        CheckFlow {
            at: CheckStep::Pick,
            name: None,
            outcome: None,
        }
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
    fn answer(&self, s: CheckStep) -> Option<Source> {
        let (name, _) = self.shown()?;
        (s == CheckStep::Pick).then(|| name.duplicate())
    }

    fn back_stop(&self) -> Option<CheckStep> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        self.outcome.is_some()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    fn width(&self, _s: CheckStep) -> Width {
        Width::Column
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
        }
    }

    fn notice(&mut self, _n: &Notice<'_>, _cx: &Ctx<'_>) -> FlowFx<CheckFlow> {
        FlowFx::<CheckFlow>::none()
    }

    /// The page is left: the flow holds no typed field (the name and outcome are public, the text
    /// checked is the Files area's).
    fn left(&mut self) {}

    fn refuses(&self, m: &CheckOwn, _view: &View<'_>) -> Option<CheckRefusal> {
        match m {
            CheckOwn::OpenWallet if self.matched().is_none() => Some(CheckRefusal::NoWallet),
            CheckOwn::OpenWallet
            | CheckOwn::Brought { .. }
            | CheckOwn::Scanned(_)
            | CheckOwn::Another
            | CheckOwn::Scan => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
}

impl CheckFlow {
    /// A message came in under a name: checked, and its result on show.
    fn bring(&mut self, cx: &Ctx<'_>, name: Source, text: &Text) -> FlowFx<CheckFlow> {
        self.outcome = Some(match check_message(cx, text) {
            Some(report) => Outcome::Checked(Box::new(report)),
            None => Outcome::NotSigned,
        });
        self.name = Some(name);
        self.at = CheckStep::Result;
        FlowFx::<CheckFlow>::none()
    }

    /// Back to the pick, with nothing on show.
    fn again(&mut self) {
        *self = CheckFlow::new();
    }
}
