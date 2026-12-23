use faraday_bip::keys::Network;
use faraday_core_wallet::{Passphrase, read_file};
use faraday_crypto::work::Compute;
use faraday_kernel::session::{
    AddRefusal, AddWallet, ConfirmWallet, FileKind, TakeFile, WalletSource,
};
use faraday_kernel::{
    Allow, Back, CancelOffer, Carried, Ctx, Ending, FileId, FlowFx, FlowMsg, Job, JobKind, Notice,
    Onward, Public, StepFlow, Steps, Ticket, View,
};
use faraday_pass_field as pass;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_port::event::Typed;
use faraday_present::confirm::WalletConfirm;
use faraday_text::secret::SecretText;

use crate::pairs::active_pairs;
use crate::result::Faulted;
use crate::state::{Done, Sheet, Ticked};
use crate::{CoreImport, Out, Own, Press};

/// The job that reads the file.
pub(crate) const READ: JobKind = JobKind("core_import.read");

/// The flow's steps, in order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// The file and its passphrase.
    File,
    /// What was found.
    Result,
}

const STEPS: [Step; 2] = [Step::File, Step::Result];

/// Why a step or a message is refused.
#[derive(Public)]
pub enum Refusal {
    /// A stick is in the way of the passphrase and of Read; the medium it is.
    Stick(faraday_port::values::Medium),
    /// No file is chosen.
    NoFile,
    /// The chosen file is not in Files (any more).
    NoneInFiles,
    /// The file is being read or the wallet added.
    Busy,
    /// The file is not whole, so nothing of it goes to Wallets: why, worded where it is shown.
    NotWhole(WhyNotWhole),
}

/// Why a file is not whole: the first failed record, or only the verdict.
#[derive(Public)]
pub enum WhyNotWhole {
    /// The first failed record and what failed in it.
    Record(Text, Faulted),
    /// The passphrase does not open the wallet.
    WrongPassphrase,
    /// Not whole, with no record to name.
    Other,
}

/// What a toast says.
#[derive(Public)]
pub enum Toast {
    /// The passphrase field refused a key.
    Pass(pass::Refused),
    /// A press refused by the Enter that was typed in the field.
    Refused(Refusal),
    /// The session refused the wallet: its own refusal, worded where it is shown.
    NotAdded(Box<faraday_keys::Refusal>),
    /// The wallet the sheet's hold added: its name and how many of its keys nothing vouches for.
    Added(Text, usize),
}

/// How a read ended, as the Result shows it (`main`'s `Verdict`).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Every record and every key read passed.
    Whole,
    /// A record failed.
    NotWhole,
    /// The passphrase does not open the wallet.
    WrongPassphrase,
}

/// The value an answered step shows in Your choices.
#[derive(Public)]
pub enum Answer {
    /// The file chosen, by its name.
    File(Text),
    /// The verdict of the check on the file.
    Verdict(Verdict),
}

/// What the job reads: the file, owned, for the worker, and the passphrase taken from the field.
struct ReadWork {
    ticket: Ticket,
    name: Text,
    bytes: Bytes,
    beside: Vec<Text>,
    mode: Network,
    passphrase: Option<SecretText>,
}

/// Costs what `read_file` costs: its passphrase stretch.
fn run(w: ReadWork, c: &Compute) -> FlowMsg<Step, Own> {
    let done = read_file(
        c,
        &w.name,
        w.bytes.expose(),
        &w.beside,
        w.mode,
        w.passphrase.as_ref(),
    );
    FlowMsg::Own(Own::Read {
        ticket: w.ticket,
        done: Box::new(Done(done)),
    })
}

/// A wallet's name from its file's: the stem less `-wallet`, its words split at `-` and `_` and
/// each begun in capitals (`main`'s `name_of_file`).
fn name_of_file(file: &str) -> Text {
    let stem = match file.rfind('.') {
        Some(i) if i > 0 => &file[..i],
        _ => file,
    };
    let words: Vec<String> = stem // public text: a file name
        .strip_suffix("-wallet")
        .unwrap_or(stem)
        .split(['-', '_'])
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str()) // public text: a file name
                .unwrap_or_default()
        })
        .collect();
    Text::of(&words.join(" ")) // public text: a file name
}

/// What the session's refusal of the wallet is shown as: a wallet of several keys waits for the
/// sheet that shows its keys.
pub(crate) fn not_added(why: &AddRefusal) -> faraday_keys::Refusal {
    match why {
        AddRefusal::Refused(why) => why.clone(),
        AddRefusal::Unconfirmed(_) => faraday_keys::Refusal::Unconfirmed,
    }
}

impl CoreImport {
    /// The verdict of the wallet read, where one was.
    pub(crate) fn verdict(&self) -> Option<Verdict> {
        let w = self.wallet()?;
        Some(match (w.passphrase, w.is_whole()) {
            (Passphrase::Wrong, _) => Verdict::WrongPassphrase,
            (_, true) => Verdict::Whole,
            (_, false) => Verdict::NotWhole,
        })
    }

    /// The file a read would take: chosen and in Files as a wallet file.
    fn in_files(&self, view: &View<'_>) -> Option<FileId> {
        let id = (*self.chosen)?;
        view.session
            .inbox()
            .iter()
            .any(|f| f.id == id)
            .then_some(id)
    }

    /// Why Read is refused now, the one place the button, Enter and the step's forward ask
    /// (`main`'s `read`: the stick first, then the file in Files).
    pub(crate) fn blocked(&self, view: &View<'_>) -> Option<Refusal> {
        if self.running() {
            return Some(Refusal::Busy);
        }
        if (self.chosen.is_some() || self.pass.holds_any()) && view.facts.stick_in() {
            return Some(Refusal::Stick(view.facts.medium));
        }
        if self.chosen.is_none() {
            return Some(Refusal::NoFile);
        }
        if self.in_files(view).is_none() {
            return Some(Refusal::NoneInFiles);
        }
        None
    }

    /// Read: the file's bytes are asked for; the file stays in Files.
    fn read(&mut self, view: &View<'_>) -> Result<FlowFx<CoreImport>, Refusal> {
        if let Some(why) = self.blocked(view) {
            return Err(why);
        }
        let id = (*self.chosen).ok_or(Refusal::NoFile)?;
        self.gone = false;
        let ticket = self.reading.begin();
        Ok(
            FlowFx::<CoreImport>::none().change(TakeFile(id), ticket, |ticket, done| {
                FlowMsg::Own(Own::Taken {
                    ticket,
                    got: done.ok(),
                })
            }),
        )
    }

    /// The file's bytes came: the job reads them with the passphrase typed, which leaves the
    /// field here whatever comes of the read.
    fn taken(&mut self, ticket: Ticket, got: Option<Bytes>, cx: &Ctx<'_>) -> FlowFx<CoreImport> {
        if !self.reading.take(ticket) {
            return FlowFx::<CoreImport>::none();
        }
        let Some(bytes) = got else {
            self.gone = true;
            return FlowFx::<CoreImport>::none();
        };
        // A stick that came while the bytes were on their way: nothing is read, the field is empty.
        if cx.view.facts.stick_in() {
            return FlowFx::<CoreImport>::none();
        }
        let passphrase = (!self.pass.is_empty()).then(|| self.pass.take());
        let _ = pass::update(&mut self.pass, pass::Msg::Clear, cx);
        let beside: Vec<Text> = cx
            .view
            .session
            .inbox()
            .iter()
            .map(|f| f.name.clone())
            .collect();
        let work = ReadWork {
            ticket: self.reading.begin(),
            name: self.name.clone(),
            bytes,
            beside,
            mode: cx.view.mode.network,
            passphrase,
        };
        FlowFx::<CoreImport>::none().job(Job::new(READ, work, run))
    }

    /// The read ended: the Result's wallet is kept, or the reader's refusal, on the File card.
    fn read_done(&mut self, ticket: Ticket, done: Box<Done>) -> FlowFx<CoreImport> {
        if !self.reading.take(ticket) {
            return FlowFx::<CoreImport>::none();
        }
        self.at = if done.0.is_ok() {
            Step::Result
        } else {
            Step::File
        };
        self.done = Some(*done);
        FlowFx::<CoreImport>::none()
    }

    /// Why Take is refused: only a whole file goes to Wallets (`main`'s `take_refused`).
    fn not_whole(&self) -> Option<Refusal> {
        let w = self.wallet()?;
        if w.is_whole() {
            return None;
        }
        Some(Refusal::NotWhole(
            match (w.failures.first(), self.verdict()) {
                (Some(f), _) => WhyNotWhole::Record(f.record.clone(), f.fault.into()),
                (None, Some(Verdict::WrongPassphrase)) => WhyNotWhole::WrongPassphrase,
                (None, _) => WhyNotWhole::Other,
            },
        ))
    }

    /// Take: the pair's descriptors go to the session as a wallet read from a file is added.
    fn take(&mut self, pair: usize, cx: &Ctx<'_>) -> FlowFx<CoreImport> {
        let Some(w) = self.wallet() else {
            return FlowFx::<CoreImport>::none();
        };
        let pairs = active_pairs(w);
        let Some(chosen) = pairs.get(pair) else {
            return FlowFx::<CoreImport>::none();
        };
        let mut text = Text::new();
        for (i, t) in chosen.texts.iter().enumerate() {
            if i > 0 {
                text.push('\n');
            }
            text.push_str(t);
        }
        let policy = match faraday_intake::wallet::read_wallet(cx.compute, &text) {
            Ok(policy) => policy,
            Err(faraday_intake::wallet::Refusal::NotAWallet(why)) => {
                return FlowFx::<CoreImport>::none().note(Toast::NotAdded(Box::new(
                    faraday_keys::Refusal::NotAWallet(why),
                )));
            }
        };
        self.confirm = None;
        let ticket = self.adding.begin();
        FlowFx::<CoreImport>::none().change(
            AddWallet {
                policy,
                name: Some(name_of_file(&self.name)),
                source: WalletSource::Named(self.name.clone()),
            },
            ticket,
            |ticket, done| {
                FlowMsg::Own(Own::Added {
                    ticket,
                    done: done.map_err(Box::new),
                })
            },
        )
    }

    /// Costs what `WalletConfirm::of` costs. The wallet was added or refused. A wallet of several
    /// keys comes in only through the wallet confirmation sheet, its rows worked out now, once: it
    /// waits there for its hold. Core's pair gives no checksum of the wallet (each half carries
    /// its own), so the sheet's is the wallet's own, worked out (`docs/WALLETS.md` §3.5).
    fn added(
        &mut self,
        ticket: Ticket,
        done: Result<faraday_kernel::WalletId, Box<AddRefusal>>,
        cx: &Ctx<'_>,
    ) -> FlowFx<CoreImport> {
        if !self.adding.take(ticket) {
            return FlowFx::<CoreImport>::none();
        }
        match done.map_err(|boxed| *boxed) {
            Ok(id) => FlowFx::<CoreImport>::none().out(Out::Took(id)),
            Err(AddRefusal::Unconfirmed(confirm)) => {
                let sheet = WalletConfirm::of(cx, confirm);
                let ticks = vec![false; sheet.keys().len()];
                self.confirm = Some(Sheet(sheet, ticks));
                FlowFx::<CoreImport>::none()
            }
            Err(why) => {
                FlowFx::<CoreImport>::none().note(Toast::NotAdded(Box::new(not_added(&why))))
            }
        }
    }

    /// The sheet's hold: the session checks the wallet again and adds it.
    fn confirm_sheet(&mut self) -> FlowFx<CoreImport> {
        let Some(Sheet(sheet, ticks)) = self.confirm.take() else {
            return FlowFx::<CoreImport>::none();
        };
        let ticket = self.adding.begin();
        let unchecked = sheet.unchecked(&ticks);
        let confirm = sheet.into_confirm();
        self.ticked = Some(Ticked(Box::new(confirm.policy.clone()), ticks, unchecked));
        FlowFx::<CoreImport>::none().change(ConfirmWallet(confirm), ticket, |ticket, done| {
            FlowMsg::Own(Own::Confirmed { ticket, done })
        })
    }

    /// The session answered the confirmation.
    fn confirmed(
        &mut self,
        ticket: Ticket,
        done: Result<faraday_kernel::WalletId, faraday_keys::Refusal>,
        cx: &Ctx<'_>,
    ) -> FlowFx<CoreImport> {
        if !self.adding.take(ticket) {
            return FlowFx::<CoreImport>::none();
        }
        let ticked = self.ticked.take();
        match done {
            Ok(id) => {
                // The keys ticked on the sheet are the wallet's key checks (F286); the wallet
                // is told added with how many keys stay unchecked.
                let unchecked = ticked.as_ref().map_or(0, |t| t.2);
                let name = cx
                    .view
                    .session
                    .wallet(id)
                    .map(|w| w.name.clone())
                    .unwrap_or_default();
                let mut fx = FlowFx::<CoreImport>::none().note(Toast::Added(name, unchecked));
                if let Some(Ticked(from, ticks, _)) = ticked.filter(|t| t.1.contains(&true)) {
                    fx = fx.out(Out::Ticked {
                        wallet: id,
                        from,
                        ticks,
                    });
                }
                fx.out(Out::Took(id))
            }
            Err(why) => FlowFx::<CoreImport>::none().note(Toast::NotAdded(Box::new(why))),
        }
    }

    fn press(&mut self, press: Press, cx: &Ctx<'_>) -> FlowFx<CoreImport> {
        match press {
            Press::Files => FlowFx::<CoreImport>::none().out(Out::Files),
            Press::Stick => FlowFx::<CoreImport>::none().out(Out::Stick),
            Press::File(id) => {
                // A file chosen, on the card or in Files over a Result: what was read of another
                // is dropped, and this one is read from the File card.
                let Some(file) = cx.view.session.inbox().iter().find(|f| f.id == id) else {
                    return FlowFx::<CoreImport>::none();
                };
                self.name = file.name.clone();
                self.at = Step::File;
                *self.chosen = Some(id);
                self.done = None;
                self.gone = false;
                self.confirm = None;
                FlowFx::<CoreImport>::none()
            }
            Press::PassKey(t) => self.key(t, cx),
            Press::Pass(p) => {
                let _ = pass::update(&mut self.pass, pass::Msg::Press(p), cx);
                FlowFx::<CoreImport>::none()
            }
            Press::Take(i) => self.take(i, cx),
            Press::Confirm => self.confirm_sheet(),
            Press::Decline => {
                self.confirm = None;
                FlowFx::<CoreImport>::none()
            }
            Press::Tick(n) => {
                if let Some(Sheet(sheet, ticks)) = self.confirm.as_mut() {
                    sheet.tick(ticks, usize::from(n));
                }
                FlowFx::<CoreImport>::none()
            }
            Press::Another => {
                self.tidy();
                FlowFx::<CoreImport>::none()
            }
        }
    }

    /// One key typed, for the passphrase field: Enter reads, a refused
    /// character is said.
    fn key(&mut self, Typed { key, by }: Typed, cx: &Ctx<'_>) -> FlowFx<CoreImport> {
        if self.at != Step::File || self.running() {
            return FlowFx::<CoreImport>::none();
        }
        let _ = pass::update(&mut self.pass, pass::Msg::Key(key, by.into()), cx);
        match self.pass.last() {
            pass::Last::Refused(why) => FlowFx::<CoreImport>::none().note(Toast::Pass(why)),
            pass::Last::Enter => match self.read(&cx.view) {
                Ok(fx) => fx,
                Err(why) => FlowFx::<CoreImport>::none().note(Toast::Refused(why)),
            },
            pass::Last::Nothing
            | pass::Last::Typed
            | pass::Last::Moved
            | pass::Last::Escape
            | pass::Last::Ignored => FlowFx::<CoreImport>::none(),
        }
    }
}

impl StepFlow for CoreImport {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    const JOBS: &'static [faraday_kernel::JobKind] = &[faraday_kernel::JobKind("core_import.read")];

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: STEPS.to_vec(),
            known: true,
        }
    }

    fn at(&self) -> Step {
        self.at
    }

    /// Each step's section of the Guide.
    fn guide_part(&self, s: Step) -> Option<&'static str> {
        Some(match s {
            Step::File => "core-wallet.file",
            Step::Result => "core-wallet.result",
        })
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        match s {
            Step::File => (self.chosen.is_some()).then(|| Answer::File(self.name.clone())),
            Step::Result => self.verdict().map(Answer::Verdict),
        }
    }

    fn back_stop(&self) -> Option<Step> {
        None
    }

    fn running(&self) -> bool {
        self.reading.live() || self.adding.live()
    }

    fn begun(&self) -> bool {
        self.chosen.is_some() || self.pass.holds_any()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (CoreImport, FlowFx<CoreImport>) {
        (CoreImport::new(), FlowFx::<CoreImport>::none())
    }

    fn onward(&self, view: &View<'_>) -> Onward<Refusal> {
        match self.at {
            Step::File => Onward::of(self.blocked(view)),
            Step::Result if self.wallet().is_some() => Onward::Ready,
            Step::Result => Onward::Hidden,
        }
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<CoreImport>, Refusal> {
        match self.at {
            Step::File => self.read(&cx.view),
            Step::Result => Ok(FlowFx::<CoreImport>::none().out(Out::Leave(Ending::Finished))),
        }
    }

    fn back(&mut self) -> Back {
        match self.at {
            Step::File => Back::Leave,
            Step::Result => {
                self.at = Step::File;
                self.confirm = None;
                Back::Stepped
            }
        }
    }

    fn open(&mut self, s: Step) -> bool {
        // The open step's own press does nothing; the Result opens once a file was read.
        if s == Step::Result && self.wallet().is_none() {
            return false;
        }
        self.at = s;
        true
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<CoreImport> {
        match m {
            Own::Press(p) => {
                let own = Own::Press(p.clone());
                if faraday_kernel::withheld_own(self, &own, &cx.view).is_some()
                    || self.refuses(&own, &cx.view).is_some()
                {
                    return FlowFx::<CoreImport>::none();
                }
                self.press(p, cx)
            }
            Own::Key(t) => self.key(t, cx),
            Own::Taken { ticket, got } => self.taken(ticket, got, cx),
            Own::Read { ticket, done } => self.read_done(ticket, done),
            Own::Added { ticket, done } => self.added(ticket, done, cx),
            Own::Confirmed { ticket, done } => self.confirmed(ticket, done, cx),
        }
    }

    fn notice(&mut self, n: &Notice<'_>, _cx: &Ctx<'_>) -> FlowFx<CoreImport> {
        match n {
            // A page left keeps the file chosen and the passphrase until a lock (A13); a read or
            // an add asked is let go, so its answer is dropped.
            Notice::Left => {
                self.reading.forget();
                self.adding.forget();
            }
            Notice::Hide | Notice::Facts(_) | Notice::Shared(_) | Notice::LockStopped => {}
        }
        FlowFx::<CoreImport>::none()
    }

    /// The person ended the flow: the file chosen, the passphrase and the read go.
    fn discard(&mut self) {
        self.tidy();
    }

    fn allow(m: &Own) -> Allow {
        match m {
            // The eye still passes while a read or an add runs; nothing else on the cards does.
            Own::Press(Press::Pass(pass::Press::Eye)) => Allow::ALWAYS,
            Own::Press(
                Press::Pass(_)
                | Press::PassKey(_)
                | Press::File(_)
                | Press::Files
                | Press::Stick
                | Press::Take(_)
                | Press::Confirm
                | Press::Decline
                | Press::Tick(_)
                | Press::Another,
            ) => Allow::NOT_WHILE_BUSY,
            // The field's keys and the answers the flow waits on.
            Own::Key(_)
            | Own::Taken { .. }
            | Own::Read { .. }
            | Own::Confirmed { .. }
            | Own::Added { .. } => Allow::ALWAYS,
        }
    }

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        let Own::Press(p) = m else {
            return None;
        };
        match p {
            Press::Pass(_)
            | Press::PassKey(_)
            | Press::Files
            | Press::Stick
            | Press::Another
            | Press::Confirm
            | Press::Decline
            | Press::Tick(_) => None,
            Press::File(id) => {
                let wallet_file = view
                    .session
                    .inbox()
                    .iter()
                    .any(|f| f.id == *id && f.kind == FileKind::CoreWallet);
                (!wallet_file).then_some(Refusal::NoneInFiles)
            }
            Press::Take(_) => self.not_whole(),
        }
    }

    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
}
