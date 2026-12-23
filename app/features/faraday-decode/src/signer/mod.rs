//! Check a signer, with Compare folded in (F270), as a step flow (`docs/SIGNER-CHECK.md` §3,
//! §11; `docs/FLOW-CONTAINER.md`): Sent, Returned, then the Result. The PSBT sent to a device and
//! the one it returned, or an original and its replacement, are each a file of Files or a scan;
//! the Result says whether the device did only what it was asked, and how the two differ.
//!
//! Everything kept is public data (two PSBTs or transactions and the result on them), kept until a
//! lock as Decode's is: the tile reopens a kept flow as it was. There is no Cancel: the flow keeps
//! nothing a person would lose.

mod present;
mod run;
pub(crate) mod side;
mod words;

use faraday_kernel::Never;
use faraday_kernel::session::{FileKind, ReadFile};
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{
    AtLock, Back, CancelOffer, Carried, Ctx, Ending, FileId, FlowFx, FlowMsg, JobKind, Message,
    Notice, Onward, Public, ScanFor, StepFlow, Steps, View,
};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::Out;
use crate::update::Said;
use run::Made;
pub use side::Slot;
use side::{Origin, Seen, Side};

/// The card the flow is on.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum SignerStep {
    /// The PSBT that went to the device, or an original.
    Sent,
    /// The PSBT that came back, or a replacement.
    Returned,
    /// The fee bump where it applies, the verdict, the findings and the differences.
    Result,
}

/// The flow's own messages.
#[derive(Message)]
pub enum SignerOwn {
    /// The tile or the Check page's row: a kept flow reopens as it was; otherwise Files is read
    /// and the cards open on the default pair where Files has one.
    Open,
    /// Files' ⋮ **Check a signer** on this file: the flow opens afresh with it as Returned.
    File(FileId),
    /// Sign a transaction's **Compare** on a fee bump result (`docs/COMPARE.md` §3.4): the flow
    /// opens afresh with this file of Files, the original, as Sent and the PSBT under review, as
    /// the review holds it and named as the spend names it, as Returned. Withheld: it carries
    /// the PSBT's bytes.
    #[withheld]
    Pair(FileId, Bytes, Text),
    /// A file of Files, read for the lists. Withheld: it carries a file's bytes.
    #[withheld]
    Read(FileId, Result<Bytes, KeysRefusal>),
    /// A listed file chosen for a card.
    Pick(Slot, FileId),
    /// A card's **Scan**.
    Scan(Slot),
    /// The scan's answer, for the card that asked. Withheld, as any scan's text is.
    #[withheld]
    Scanned(SecretText),
    /// The scan's answer as bytes (a binary PSBT), for the card that asked. Withheld, as any
    /// scan's code is.
    #[withheld]
    ScannedCode(Bytes),
    /// The Result's **Load the seed** (`seed`) or **Load {fp}**: Add a key opens for that key.
    Load([u8; 4], bool),
    /// The Result's **Swap**: the two exchanged and checked again.
    Swap,
    /// The Result's **Choose again**: the Returned card opens.
    Again,
    /// Open Files, where a PSBT is brought in.
    Files,
    /// **Bring in from** the stick that is in.
    Stick,
}

/// What a press on Check a signer's own controls sends.
#[derive(Clone, PartialEq, faraday_present::Pressed)]
pub enum SignerPress {
    /// A listed file chosen for a card.
    Pick(Slot, FileId),
    /// A card's **Scan**.
    Scan(Slot),
    /// **Swap**.
    Swap,
    /// **Choose again**.
    Again,
    /// **Open Files**.
    Files,
    /// **Bring in from** the stick that is in.
    Stick,
    /// A key that signed whose seed is not loaded: its row, **Load the seed**.
    LoadSeed([u8; 4]),
    /// A key only the fee bump names: **Load {fp}**.
    LoadKey([u8; 4]),
}

impl From<SignerPress> for SignerOwn {
    fn from(press: SignerPress) -> SignerOwn {
        match press {
            SignerPress::Pick(slot, id) => SignerOwn::Pick(slot, id),
            SignerPress::Scan(slot) => SignerOwn::Scan(slot),
            SignerPress::Swap => SignerOwn::Swap,
            SignerPress::Again => SignerOwn::Again,
            SignerPress::Files => SignerOwn::Files,
            SignerPress::Stick => SignerOwn::Stick,
            SignerPress::LoadSeed(fp) => SignerOwn::Load(fp, true),
            SignerPress::LoadKey(fp) => SignerOwn::Load(fp, false),
        }
    }
}

/// What a card shows in Your choices: the side's name, marked where Files no longer holds it.
#[derive(Public)]
pub struct Chosen {
    /// The file's name, or "Scanned".
    pub name: Text,
    /// Files holds no file of this name with these bytes any more.
    pub differs: bool,
}

/// What the flow does once the files it asked for are read.
#[derive(Public, Copy, PartialEq, Eq)]
enum Then {
    /// Nothing more.
    Nothing,
    /// The default pair, where Files has one.
    Default,
    /// This file as Returned, and Sent found for it.
    Returned(FileId),
    /// This file as Sent, Returned already put.
    Sent(FileId),
}

/// Check a signer's flow. A lock drops all of it.
#[derive(AtLock)]
pub struct SignerFlow {
    #[lock(public)]
    at: SignerStep,
    #[lock(session)]
    sent: Option<Side>,
    #[lock(session)]
    returned: Option<Side>,
    /// The result for `sent` and `returned` against the keys and wallets loaded (`Made`'s
    /// invariant): replaced whenever either changes or a key or a wallet comes or goes.
    #[lock(session)]
    made: Option<Made>,
    /// The PSBTs and finished transactions of Files, as the cards list them.
    #[lock(session)]
    files: Vec<Seen>,
    /// The files asked for and not answered yet, in the lists' order.
    #[lock(public)]
    asked: Vec<FileId>,
    /// Every file asked for in this reading, in the lists' order (From the stick, then For the
    /// stick).
    #[lock(public)]
    order: Vec<FileId>,
    #[lock(public)]
    then: Then,
    /// The card whose scan is in flight.
    #[lock(public)]
    scanning: Option<Slot>,
}

type Fx = FlowFx<SignerFlow>;

impl SignerFlow {
    fn new() -> SignerFlow {
        SignerFlow {
            at: SignerStep::Sent,
            sent: None,
            returned: None,
            made: None,
            files: Vec::new(),
            asked: Vec::new(),
            order: Vec::new(),
            then: Then::Nothing,
            scanning: None,
        }
    }

    pub(crate) fn side(&self, slot: Slot) -> Option<&Side> {
        match slot {
            Slot::Sent => self.sent.as_ref(),
            Slot::Returned => self.returned.as_ref(),
        }
    }

    pub(crate) fn made(&self) -> Option<&Made> {
        self.made.as_ref()
    }

    pub(crate) fn files(&self) -> &[Seen] {
        &self.files
    }

    /// Files is still being read for the lists.
    pub(crate) fn reading(&self) -> bool {
        !self.asked.is_empty()
    }

    /// Every PSBT and finished transaction of Files is asked for, From the stick then For the
    /// stick; what is read replaces the lists.
    fn read_files(&mut self, cx: &Ctx<'_>, then: Then) -> Fx {
        let s = cx.view.session;
        self.files.clear();
        self.order = s
            .inbox()
            .iter()
            .chain(s.outbox())
            .filter(|f| !f.secret && matches!(f.kind, FileKind::Psbt | FileKind::Transaction))
            .map(|f| f.id)
            .collect();
        self.asked = self.order.clone();
        self.then = then;
        if self.asked.is_empty() {
            return self.settle(cx);
        }
        let mut fx = Fx::none();
        for id in self.asked.clone() {
            fx = fx.change(ReadFile(id), id, |id, done| {
                FlowMsg::Own(SignerOwn::Read(id, done))
            });
        }
        fx
    }

    /// Costs what `Seen::of` costs. A file read: it joins the lists in its place; once every
    /// file asked for is in, what was waiting on them is done.
    fn read(&mut self, cx: &Ctx<'_>, id: FileId, bytes: Option<&[u8]>) -> Fx {
        let Some(at) = self.asked.iter().position(|a| *a == id) else {
            return Fx::none();
        };
        self.asked.remove(at);
        let s = cx.view.session;
        let name = s
            .inbox()
            .iter()
            .chain(s.outbox())
            .find(|f| f.id == id)
            .map(|f| f.name.duplicate());
        if let (Some(bytes), Some(name)) = (bytes, name)
            && let Some(seen) = Seen::of(cx.compute, id, name, bytes)
        {
            self.files.retain(|f| f.id != id);
            self.files.push(seen);
            let order = &self.order;
            self.files
                .sort_by_key(|f| order.iter().position(|o| *o == f.id).unwrap_or(usize::MAX));
        }
        if self.asked.is_empty() {
            self.settle(cx)
        } else {
            Fx::none()
        }
    }

    /// Costs what `Side::of` costs. A scan's answer: it goes to the card that asked, named
    /// "Scanned", and nowhere else.
    fn scanned(&mut self, cx: &Ctx<'_>, bytes: &[u8]) -> Fx {
        let Some(slot) = self.scanning.take() else {
            return Fx::none();
        };
        let name = Text::of(EN.signer_scanned);
        match Side::of(cx.compute, bytes, name, Origin::Scanned) {
            Some(side) => {
                self.put(cx, slot, side);
                Fx::none()
            }
            None => Fx::none().note(Said::NotATransaction),
        }
    }

    /// Every file is read: the default pair, or a file as Returned with its Sent, is put on the
    /// cards and the check runs; the marks of a kept side are worked out again.
    fn settle(&mut self, cx: &Ctx<'_>) -> Fx {
        let mut again = false;
        match core::mem::replace(&mut self.then, Then::Nothing) {
            Then::Nothing => again = true,
            Then::Default => {
                if let Some((a, b)) = side::default_pair(&self.files) {
                    self.put_file(cx, Slot::Sent, a);
                    self.put_file(cx, Slot::Returned, b);
                }
            }
            Then::Sent(id) => {
                if let Some(a) = self.files.iter().position(|f| f.id == id) {
                    self.put_file(cx, Slot::Sent, a);
                }
            }
            Then::Returned(id) => {
                if let Some(r) = self.files.iter().position(|f| f.id == id) {
                    self.put_file(cx, Slot::Returned, r);
                    match side::sent_for(&self.files, r) {
                        Some(a) => {
                            self.put_file(cx, Slot::Sent, a);
                        }
                        None => self.at = SignerStep::Sent,
                    }
                }
            }
        }
        self.mark();
        // A finished transaction's amounts come from the PSBTs of Files, which may have changed.
        if again && self.made.is_some() {
            self.run(cx);
        }
        Fx::none()
    }

    /// Whether Files still holds each side's file: the same name and bytes in either box is the
    /// file.
    fn mark(&mut self) {
        let files = &self.files;
        for side in [self.sent.as_mut(), self.returned.as_mut()]
            .into_iter()
            .flatten()
        {
            side.differs = side.origin == Origin::File && !files.iter().any(|f| side.is(f));
        }
    }

    /// Costs what `Side::of` costs, and what `run::made` costs once both cards hold one. The
    /// file at `place` of the lists on `slot`.
    fn put_file(&mut self, cx: &Ctx<'_>, slot: Slot, place: usize) -> bool {
        let Some(f) = self.files.get(place) else {
            return false;
        };
        match Side::of(cx.compute, &f.bytes, f.name.duplicate(), Origin::File) {
            Some(side) => {
                self.put(cx, slot, side);
                true
            }
            None => false,
        }
    }

    /// Costs what `run::made` costs once both cards hold one. `side` goes on `slot`, the result
    /// goes, and the card that follows opens: the other one asked, or the Result once both are
    /// in, which is then made.
    fn put(&mut self, cx: &Ctx<'_>, slot: Slot, side: Side) {
        self.made = None;
        match slot {
            Slot::Sent => {
                // The Returned file may not be the Sent one.
                if self.returned.as_ref().is_some_and(|r| {
                    r.origin == Origin::File && r.name == side.name && r.bytes == side.bytes
                }) {
                    self.returned = None;
                }
                self.sent = Some(side);
            }
            Slot::Returned => self.returned = Some(side),
        }
        self.at = match (self.sent.is_some(), self.returned.is_some(), slot) {
            (true, true, _) => SignerStep::Result,
            (_, _, Slot::Sent) => SignerStep::Returned,
            (_, _, Slot::Returned) => SignerStep::Sent,
        };
        self.run(cx);
    }

    /// Costs what `run::made` costs where both cards hold one: the result is made again for the
    /// two kept, against the keys and wallets loaded now.
    fn run(&mut self, cx: &Ctx<'_>) {
        self.made = match (&self.sent, &self.returned) {
            (Some(a), Some(b)) => Some(run::made(cx, a, b, &self.files)),
            _ => None,
        };
    }

    /// A file of Files came in or went: it is read for the lists, or leaves them, and each kept
    /// side's mark is worked out again.
    fn file_changed(&mut self, cx: &Ctx<'_>, id: FileId, came: bool) -> Fx {
        if !came {
            self.files.retain(|f| f.id != id);
            self.asked.retain(|a| *a != id);
            self.mark();
            if self.made.is_some() {
                self.run(cx);
            }
            return Fx::none();
        }
        let s = cx.view.session;
        let Some(f) = s.inbox().iter().chain(s.outbox()).find(|f| f.id == id) else {
            return Fx::none();
        };
        if f.secret || !matches!(f.kind, FileKind::Psbt | FileKind::Transaction) {
            return Fx::none();
        }
        self.order = s.inbox().iter().chain(s.outbox()).map(|f| f.id).collect();
        self.asked.push(id);
        Fx::none().change(ReadFile(id), id, |id, done| {
            FlowMsg::Own(SignerOwn::Read(id, done))
        })
    }
}

impl StepFlow for SignerFlow {
    type Step = SignerStep;
    type Own = SignerOwn;
    type Out = Out;
    type Refusal = Never;
    type Answer = Chosen;
    const JOBS: &'static [JobKind] = &[];

    fn steps(&self) -> Steps<SignerStep> {
        Steps {
            list: vec![SignerStep::Sent, SignerStep::Returned, SignerStep::Result],
            known: true,
        }
    }

    /// The Result only while one is made (a lock drops it).
    fn at(&self) -> SignerStep {
        match (self.at, &self.made) {
            (SignerStep::Result, None) => SignerStep::Sent,
            (at, _) => at,
        }
    }

    /// Each step's section of the Guide.
    fn guide_part(&self, s: SignerStep) -> Option<&'static str> {
        Some(match s {
            SignerStep::Sent => "signer-check.sent",
            SignerStep::Returned => "signer-check.returned",
            SignerStep::Result => "signer-check.result",
        })
    }

    fn answer(&self, s: SignerStep) -> Option<Chosen> {
        let side = match s {
            SignerStep::Sent => self.sent.as_ref(),
            SignerStep::Returned => self.returned.as_ref(),
            SignerStep::Result => None,
        }?;
        Some(Chosen {
            name: side.name.duplicate(),
            differs: side.differs,
        })
    }

    fn back_stop(&self) -> Option<SignerStep> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        self.sent.is_some() || self.returned.is_some()
    }

    /// No Cancel: the flow keeps nothing a person would lose (`docs/FLOWS.md`, Flows in
    /// progress, item 4).
    fn cancel(&self) -> CancelOffer {
        CancelOffer::NotOffered
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (SignerFlow, Fx) {
        (SignerFlow::new(), Fx::none())
    }

    /// A card is chosen by its rows or its scan; the Result's Done ends the flow, which stays
    /// kept for the tile to reopen.
    fn onward(&self, _view: &View<'_>) -> Onward<Never> {
        match self.at() {
            SignerStep::Sent | SignerStep::Returned => Onward::Hidden,
            SignerStep::Result => Onward::Ready,
        }
    }

    fn forward(&mut self, _cx: &Ctx<'_>) -> Result<Fx, Never> {
        Ok(match self.at() {
            SignerStep::Sent | SignerStep::Returned => Fx::none(),
            SignerStep::Result => Fx::none().out(Out::Leave(Ending::Finished)),
        })
    }

    fn back(&mut self) -> Back {
        match self.at() {
            SignerStep::Result => {
                self.at = SignerStep::Returned;
                Back::Stepped
            }
            SignerStep::Returned => {
                self.at = SignerStep::Sent;
                Back::Stepped
            }
            SignerStep::Sent => Back::Leave,
        }
    }

    fn open(&mut self, s: SignerStep) -> bool {
        if s == SignerStep::Result && self.made.is_none() {
            return false;
        }
        self.at = s;
        true
    }

    fn own(&mut self, m: SignerOwn, cx: &Ctx<'_>) -> Fx {
        match m {
            SignerOwn::Open => {
                if self.begun() {
                    // Kept as it was; Files is read again for the lists and the marks.
                    self.read_files(cx, Then::Nothing)
                } else {
                    *self = SignerFlow::new();
                    self.read_files(cx, Then::Default)
                }
            }
            SignerOwn::File(id) => {
                *self = SignerFlow::new();
                self.read_files(cx, Then::Returned(id))
            }
            // The PSBT under review stands on Returned as a scan's does: it is no file of Files.
            SignerOwn::Pair(id, bytes, name) => {
                *self = SignerFlow::new();
                self.returned = Side::of(cx.compute, bytes.expose(), name, Origin::Scanned);
                self.read_files(cx, Then::Sent(id))
            }
            SignerOwn::Read(id, Ok(bytes)) => self.read(cx, id, Some(bytes.expose())),
            SignerOwn::Read(id, Err(_)) => self.read(cx, id, None),
            SignerOwn::Pick(slot, id) => match self.files.iter().position(|f| f.id == id) {
                Some(place) if self.put_file(cx, slot, place) => Fx::none(),
                Some(_) => Fx::none().note(Said::NotATransaction),
                None => Fx::none().note(Said::NoSuchFile),
            },
            SignerOwn::Scan(slot) => {
                self.scanning = Some(slot);
                Fx::none().out(Out::Scan(match slot {
                    Slot::Sent => ScanFor::CheckSent,
                    Slot::Returned => ScanFor::CheckReturned,
                }))
            }
            // What is read goes to the card that asked, named "Scanned", and nowhere else.
            SignerOwn::Scanned(text) => self.scanned(cx, text.as_str().as_bytes()),
            SignerOwn::ScannedCode(code) => self.scanned(cx, code.expose()),
            SignerOwn::Load(fingerprint, seed) => {
                Fx::none().out(Out::LoadKey { fingerprint, seed })
            }
            SignerOwn::Swap => {
                core::mem::swap(&mut self.sent, &mut self.returned);
                self.run(cx);
                Fx::none()
            }
            SignerOwn::Again => {
                self.at = SignerStep::Returned;
                Fx::none()
            }
            SignerOwn::Files => Fx::none().out(Out::Files),
            SignerOwn::Stick => Fx::none().out(Out::Stick),
        }
    }

    /// A key or a wallet came or went, or the network changed, while a result is kept: it is
    /// made again, since the nonce lines and which outputs are the person's depend on them. A
    /// file came into Files or left it: the lists and the marks follow.
    /// A page left keeps the flow as it is, kept for the tile; a scan asked for is not waited on.
    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> Fx {
        if matches!(n, Notice::Left) {
            self.scanning = None;
        }
        let Notice::Shared(Changed::Session(c)) = n else {
            return Fx::none();
        };
        match c {
            session::Changed::KeyCame(_)
            | session::Changed::KeyGone(_)
            | session::Changed::WalletCame(_)
            | session::Changed::WalletGone(_)
            | session::Changed::Network(_) => {
                if self.made.is_some() {
                    self.run(cx);
                }
                Fx::none()
            }
            session::Changed::FileCame(id) if self.begun() || !self.order.is_empty() => {
                self.file_changed(cx, *id, true)
            }
            session::Changed::FileGone(id) => self.file_changed(cx, *id, false),
            session::Changed::FileCame(_)
            | session::Changed::Held(_)
            | session::Changed::HeldReleased(_)
            | session::Changed::HeldByFlow(_)
            | session::Changed::Renamed => Fx::none(),
        }
    }

    /// The person ended the flow: a scan asked for is not waited on.
    fn discard(&mut self) {
        self.scanning = None;
    }

    fn refuses(&self, _m: &SignerOwn, _view: &View<'_>) -> Option<Never> {
        None
    }

    fn cancelled(&mut self) -> Ending {
        *self = SignerFlow::new();
        Ending::Cancelled
    }
}
