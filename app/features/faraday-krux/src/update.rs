use faraday_dice::Pad;
use faraday_kernel::session::{
    CheckKef, Draw, KefId, KefJob, KefOpened, KefTime, NoRandomness, OpenKef, PlacedPair,
    SealFailure, SealFrom, SealKef, StopKef, TakeFile,
};
use faraday_kernel::shared::silent::{RecordCheck, record_check};
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FactsChanged, FlowFx, FlowMsg, Loss, Notice, Onward,
    Public, StepFlow, Steps, View, WalletId,
};
use faraday_kernel::{ScanFor, Ticket};
use faraday_keys::kef::WRITTEN_VERSIONS;
use faraday_text::secret::SecretText;

use crate::read::{Go, Landing, OpenFailure, Read, Stage};
use crate::rules::{Code, IdChoice, Problem, sizes};
use crate::state::{Check, Field, Made, OfWallet, Said, Slot, Source, key_offer};
use crate::{Compared, Krux, Out, Own, Press, Sealed, Seed};

/// What Cancel in the Krux flow loses.
const TYPED: Loss = Loss::new("krux.typed", |s| s.flow_loss_krux_typed);

/// The most bytes of typed text a code holds (`faraday_kef::COMPRESS_MAX`).
pub(crate) const TEXT_MAX: usize = faraday_kef::COMPRESS_MAX;

/// The flow's steps, in order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// Open a Krux code from Files.
    Read,
    /// What the code is made of: typed text.
    Contents,
    /// The passphrase and the options.
    Make,
    /// The code made. Not reached until the session owner seals one.
    Code,
}

/// The steps as Back and Forward walk them.
pub(crate) const STEPS: [Step; 4] = [Step::Read, Step::Contents, Step::Make, Step::Code];

/// Why a step or a message is refused.
#[derive(Public)]
pub enum Refusal {
    /// A secret press with a stick in the way.
    Stick,
    /// Next on Contents with nothing typed.
    Empty,
    /// Next on Contents with more than a code holds.
    TooLong,
    /// A key that is not loaded or has no 12 or 24 English words, picked or sent on.
    NoKey,
    /// A silent payments wallet whose key waits for its backup: its descriptor is its address.
    NoAddress,
    /// A silent payments record the loaded key with this fingerprint contradicts.
    Differs(faraday_text::Text),
    /// The wallet picked is no longer loaded.
    NoWallet,
    /// The Check my code passphrase is empty or one Faraday does not write.
    Check,
    /// Next on Make with no passphrase, or two that differ.
    Passphrase,
    /// Next on Make with options the format does not take.
    Options(Problem),
}

/// The value an answered step shows in Your choices.
#[derive(Public)]
pub enum Answer {
    /// The text typed, in bytes: never the text.
    Typed(usize),
    /// A loaded key's words, by its master fingerprint: never the words.
    Key(faraday_text::Text, [u8; 4]),
    /// A loaded wallet's descriptor, by the wallet's name.
    Wallet(faraday_text::Text),
}

/// What a toast says: the one every maker of a code says.
pub use faraday_present::kef_code::Toast;

fn position(s: Step) -> usize {
    STEPS.iter().position(|m| *m == s).unwrap_or(0)
}

impl Krux {
    /// The bytes the code holds: the text typed, or the key's entropy.
    pub(crate) fn plain_len(&self, view: &View<'_>) -> usize {
        match self.source {
            Source::Typed => self.text.bytes(),
            Source::Key(id, _) => key_offer(view, id).map_or(0, |(_, n)| n),
            Source::Wallet(_) => self.of_wallet.text.len(),
        }
    }

    /// The short timed run, asked once: the first read of a session sizes the estimate.
    fn time_ask(&mut self) -> FlowFx<Krux> {
        let none = FlowFx::<Krux>::none();
        if self.rate.is_some() || self.timing.live() {
            return none;
        }
        let ticket = self.timing.begin();
        none.change(KefTime, ticket, |ticket, got| {
            FlowMsg::Own(Own::Timed { ticket, got })
        })
    }

    /// The text typed is one a code holds.
    fn contents_ok(&self) -> bool {
        !self.text.is_empty() && self.text.bytes() <= TEXT_MAX
    }

    fn answered(&self, s: Step) -> bool {
        match s {
            Step::Read => true,
            Step::Contents => match self.source {
                Source::Typed => self.contents_ok(),
                Source::Key(..) => true,
                Source::Wallet(_) => !self.of_wallet.text.is_empty(),
            },
            Step::Make | Step::Code => false,
        }
    }

    /// Whether `slot`'s field takes a message on the step open.
    fn takes(&self, slot: Slot) -> bool {
        match slot {
            Slot::Read => {
                self.at == Step::Read
                    && self
                        .read
                        .as_ref()
                        .is_some_and(|r| r.stage() == crate::read::Stage::Ask)
            }
            Slot::Text => self.at == Step::Contents && !self.making(),
            Slot::Make => self.at == Step::Make && !self.making() && !self.dice.open,
            Slot::Check => self.at == Step::Code && self.check.asking(),
        }
    }

    /// Whether the bytes are drawn or the seal runs: the text, the passphrase and the options are
    /// held as they were asked for until it answers or is cancelled.
    pub(crate) fn making(&self) -> bool {
        self.draw.live() || self.seal.live()
    }

    fn pass_msg(&mut self, slot: Slot, msg: faraday_pass_field::Msg, cx: &Ctx<'_>) -> FlowFx<Krux> {
        if !self.takes(slot) {
            return FlowFx::<Krux>::none();
        }
        if matches!(msg, faraday_pass_field::Msg::Press(_)) {
            self.typing = None;
        }
        let fx = faraday_pass_field::update(self.pass_mut(slot), msg, cx);
        match slot {
            Slot::Read => fx.lift(
                |m| FlowMsg::Own(Own::Pass(Slot::Read, m)),
                |never| match never {},
            ),
            Slot::Text => fx.lift(
                |m| FlowMsg::Own(Own::Pass(Slot::Text, m)),
                |never| match never {},
            ),
            Slot::Make => fx.lift(
                |m| FlowMsg::Own(Own::Pass(Slot::Make, m)),
                |never| match never {},
            ),
            Slot::Check => fx.lift(
                |m| FlowMsg::Own(Own::Pass(Slot::Check, m)),
                |never| match never {},
            ),
        }
    }

    /// A code opened from Files stands on Read, its text or bytes on show.
    pub(crate) fn showing_code(&self) -> bool {
        self.read
            .as_ref()
            .is_some_and(|r| matches!(r.stage(), Stage::Note | Stage::Bytes))
    }

    /// Why Make the code is refused, in `main`'s order: a stick, the passphrase typed twice and
    /// one Faraday writes, then the options (`compute.rs:729-745`, `worker/kef_make.rs:74-87`).
    /// What `forward` refuses with on the open step, and so what Continue is drawn refused with.
    fn forward_refusal(&self, view: &View<'_>) -> Option<Refusal> {
        match self.at {
            Step::Read => None,
            Step::Code => self.check_refusal(view),
            Step::Contents => {
                match self.source {
                    Source::Typed => {
                        if self.text.is_empty() {
                            return Some(Refusal::Empty);
                        }
                        if self.text.bytes() > TEXT_MAX {
                            return Some(Refusal::TooLong);
                        }
                    }
                    Source::Key(id, fp) => {
                        if key_offer(view, id).map(|(f, _)| f) != Some(fp) {
                            return Some(Refusal::NoKey);
                        }
                    }
                    Source::Wallet(id) => {
                        if let Some(why) = self.wallet_refusal(id, view) {
                            return Some(why);
                        }
                    }
                }
                view.facts.stick_in().then_some(Refusal::Stick)
            }
            Step::Make => self.make_refusal(view),
        }
    }

    /// Why the wallet picked makes no code now: it is gone, a lock emptied what it gave, or its
    /// address waits for its key's backup.
    fn wallet_refusal(&self, id: WalletId, view: &View<'_>) -> Option<Refusal> {
        if self.of_wallet.text.is_empty() || view.session.wallet(id).is_none() {
            return Some(Refusal::NoWallet);
        }
        wallet_waits(id, view).then_some(Refusal::NoAddress)
    }

    /// Costs `record_check`'s derivations for a silent payments wallet. A loaded wallet is picked:
    /// its checksummed descriptor, public, and the fingerprint offered as the id where it has one
    /// key (`main`'s `wallet_text`). A silent payments wallet's descriptor is its address: none
    /// where a loaded key contradicts the record.
    fn pick_wallet(&mut self, id: WalletId, cx: &Ctx<'_>) -> FlowFx<Krux> {
        let none = FlowFx::<Krux>::none();
        let Some(w) = cx.view.session.wallet(id) else {
            return none;
        };
        if let Some(record) = w.policy.silent()
            && record_check(cx.compute, cx.view.session.keys(), record) == RecordCheck::Differs
        {
            let fp = faraday_keys::fp_text(record.fingerprint);
            return none.note(Refusal::Differs(faraday_text::Text::of(fp.as_str())));
        }
        let fp = match w.policy.keys() {
            [k] => k.fingerprint().map(|f| f.0),
            _ => None,
        };
        self.of_wallet = OfWallet {
            name: w.name.clone(),
            text: w.policy.to_descriptor_checksummed(),
            fp,
        };
        self.id_of_another();
        self.source = Source::Wallet(id);
        none
    }

    /// The id was the fingerprint of what the code was made of before: the default stands again.
    fn id_of_another(&mut self) {
        if matches!(
            self.options.id,
            IdChoice::WordsFingerprint | IdChoice::Fingerprint(_)
        ) {
            self.options.id = IdChoice::Random(faraday_keys::kef::DEFAULT_ID_LEN);
        }
    }

    /// What Continue is refused with on the Code card while Check my code asks the passphrase.
    fn check_refusal(&self, view: &View<'_>) -> Option<Refusal> {
        if !self.check.asking() {
            return None;
        }
        if view.facts.stick_in() {
            return Some(Refusal::Stick);
        }
        if self.check_pass.is_empty() {
            return Some(Refusal::Check);
        }
        None
    }

    fn make_refusal(&self, view: &View<'_>) -> Option<Refusal> {
        if view.facts.stick_in() {
            return Some(Refusal::Stick);
        }
        if !self.make_pass.ready()
            || !faraday_keys::kef::writable_passphrase(self.make_pass.secret().as_str())
        {
            return Some(Refusal::Passphrase);
        }
        self.options().problem().map(Refusal::Options)
    }

    /// A press on the card of the open step.
    fn press(&mut self, p: Press, cx: &Ctx<'_>) -> FlowFx<Krux> {
        let none = FlowFx::<Krux>::none();
        match p {
            Press::File(id) => {
                if self.at != Step::Read
                    || self.read.is_some()
                    || self.file.live()
                    || !cx.view.facts.may_load_keys()
                    || !cx
                        .view
                        .session
                        .inbox()
                        .iter()
                        .any(|f| f.id == id && f.kind.may_be_krux())
                {
                    return none;
                }
                self.not_taken_goes();
                let ticket = self.file.begin();
                none.change(TakeFile(id), ticket, |ticket, got| {
                    FlowMsg::Own(Own::Taken { ticket, got })
                })
            }
            Press::Open => self.open(),
            Press::Scan => {
                if self.at != Step::Read
                    || self.read.is_some()
                    || self.file.live()
                    || !cx.view.facts.may_load_keys()
                {
                    return none;
                }
                self.not_taken_goes();
                none.out(Out::Scan(ScanFor::Krux))
            }
            Press::NotEncrypted => {
                if let Some(read) = self.read.as_mut()
                    && let Some(landing) = read.not_encrypted(cx.compute)
                {
                    return self.landed(landing, cx);
                }
                none
            }
            // The note goes on, and the read ends: nothing of it stays here.
            Press::UsePassphrase => {
                let Some(note) = self.read.as_mut().and_then(Read::take_note) else {
                    return none;
                };
                self.end_read(cx);
                none.out(Out::Carry(note))
            }
            Press::ReadAsSeed => {
                let Some(read) = self.read.as_mut() else {
                    return none;
                };
                let id = read.code.id.clone();
                let Some(words) = read.note_as_seed() else {
                    return none;
                };
                self.end_read(cx);
                none.out(Out::Seed(Seed {
                    words,
                    sealed: Sealed::Entropy,
                    id,
                }))
            }
            // The eye shows only the note or bytes a read gave; a press while they show hides them.
            Press::Eye => match self.read.as_ref().map(Read::stage) {
                Some(Stage::Note | Stage::Bytes) => match self.reveal.press(()) {
                    Some(gate) => none.out(Out::Reveal(gate)),
                    None => none,
                },
                Some(_) | None => none,
            },
            Press::Hex => {
                if let Some(read) = self.read.as_mut()
                    && read.stage() == crate::read::Stage::Ask
                {
                    read.hex = !read.hex;
                    read.bad_hex = false;
                    // What was typed as one form is not carried into the other (`main`).
                    let _ = faraday_pass_field::update(
                        &mut self.read_pass,
                        faraday_pass_field::Msg::Clear,
                        cx,
                    );
                }
                none
            }
            Press::CancelMake => {
                if self.at != Step::Make {
                    return none;
                }
                let sealing = self.seal.live();
                self.draw.forget();
                self.seal.forget();
                if sealing {
                    return none
                        .change(StopKef(KefJob::Seal), (), |(), ()| FlowMsg::Own(Own::Ended));
                }
                none
            }
            Press::CancelRead => {
                if self.at != Step::Read {
                    return none;
                }
                let stopped = self.read.as_mut().is_some_and(|r| r.stop(&mut self.open));
                if stopped {
                    return none
                        .change(StopKef(KefJob::Open), (), |(), ()| FlowMsg::Own(Own::Ended));
                }
                self.read = None;
                self.handed = None;
                let _ = faraday_pass_field::update(
                    &mut self.read_pass,
                    faraday_pass_field::Msg::Clear,
                    cx,
                );
                none
            }
            Press::Dice => {
                // With a stick in the press is refused before it comes here (`refuses`).
                if self.at != Step::Make || self.making() {
                    return none;
                }
                self.dice.open = true;
                self.typing = None;
                none.out(Out::Dice)
            }
            Press::Pad(pad) => self.pad(pad),
            Press::Pass(slot, p) => self.pass_msg(slot, faraday_pass_field::Msg::Press(p), cx),
            Press::Key(slot, t) => {
                self.pass_msg(slot, faraday_pass_field::Msg::Key(t.key, t.by.into()), cx)
            }
            Press::Version(v) => {
                if self.at == Step::Make && !self.making() && WRITTEN_VERSIONS.contains(&v) {
                    self.options.version = v;
                    self.options.low &= self.options.low_offered();
                }
                none
            }
            Press::Low => {
                if self.at == Step::Make && !self.making() && self.options.low_offered() {
                    self.options.low = !self.options.low;
                }
                none
            }
            Press::Size(side) => {
                if self.at != Step::Make || self.making() {
                    return none;
                }
                let found = sizes(&self.options, self.plain_len(&cx.view))
                    .into_iter()
                    .find(|(s, _)| *s == usize::from(side));
                if let Some((_, options)) = found {
                    self.options = options;
                }
                none
            }
            Press::Source(source) => {
                if self.at != Step::Contents || self.making() {
                    return none;
                }
                match source {
                    Source::Typed => self.id_of_another(),
                    Source::Wallet(id) => return self.pick_wallet(id, cx),
                    Source::Key(id, fp) => {
                        if key_offer(&cx.view, id).map(|(f, _)| f) != Some(fp) {
                            return none;
                        }
                        self.options.id = IdChoice::WordsFingerprint;
                        if let Some(k) = cx.view.session.key(id) {
                            self.key_name = k.name.clone();
                        }
                    }
                }
                self.source = source;
                self.of_wallet = OfWallet::none();
                none
            }
            Press::IdKey => {
                if self.at == Step::Make && !self.making() {
                    match (self.source, self.of_wallet.fp) {
                        (Source::Key(..), _) => self.options.id = IdChoice::WordsFingerprint,
                        (Source::Wallet(_), Some(fp)) => {
                            self.options.id = IdChoice::Fingerprint(fp);
                        }
                        (Source::Wallet(_), None) | (Source::Typed, _) => {}
                    }
                }
                none
            }
            Press::IdLabel => {
                if self.at == Step::Make && !self.making() {
                    self.options.id =
                        IdChoice::Label(faraday_port::Text::of(self.label.secret().as_str()));
                    let _ = faraday_text_field::update(
                        &mut self.label,
                        faraday_text_field::Msg::Focus,
                        cx,
                    );
                    self.typing = Some(Field::Label);
                }
                none
            }
            Press::Field(f, p) => self.field_msg(f, faraday_text_field::Msg::Press(p), cx),
            Press::Typed(f, t) => self.field_msg(f, faraday_text_field::Msg::Key(t.key), cx),
            Press::Check => {
                if self.at == Step::Code
                    && self.check == Check::Idle
                    && self.made.is_some()
                    && !cx.view.facts.stick_in()
                {
                    self.check = Check::Asking;
                    // The check's field takes the keys at once, as `main` focused it.
                    self.typing = None;
                }
                none
            }
            Press::CheckSkip => {
                if self.at != Step::Code {
                    return none;
                }
                let comparing = self.check == Check::Comparing;
                self.check_off();
                if comparing {
                    return none
                        .change(StopKef(KefJob::Open), (), |(), ()| FlowMsg::Own(Own::Ended));
                }
                none
            }
            Press::Write => {
                let Some(took) = self.took.as_mut().filter(|_| self.at == Step::Code) else {
                    return none;
                };
                let names = faraday_present::take_away::waiting(
                    took.png.iter().chain(core::iter::once(&took.file)),
                    &cx.view,
                );
                if names.is_empty() {
                    return none;
                }
                took.wrote = true;
                none.out(Out::Write(names))
            }
            // The tool starts again; the files it made stay in the Outbox.
            Press::Another => {
                if self.at == Step::Code && self.took.is_some() {
                    self.reset();
                }
                none
            }
            Press::CopyByHand => {
                if self.at == Step::Code
                    && self.made.as_ref().is_some_and(|m| m.picture().is_some())
                    && self
                        .code_side()
                        .is_some_and(|s| s <= crate::rules::BY_HAND_MAX_SIDE)
                {
                    self.copying = !self.copying;
                }
                none
            }
            Press::Mark(b) => {
                if self.at == Step::Code && self.copying {
                    self.pin = b;
                }
                none
            }
            Press::ByRows(rows) => {
                if self.at == Step::Code && self.copying && self.by_rows != rows {
                    self.by_rows = rows;
                    self.pin = 0;
                }
                none
            }
            Press::Id(n) => {
                if self.at == Step::Make
                    && !self.making()
                    && matches!(
                        usize::from(n),
                        faraday_keys::kef::DEFAULT_ID_LEN | faraday_keys::kef::LONG_ID_LEN
                    )
                {
                    self.options.id = IdChoice::Random(usize::from(n));
                }
                none
            }
        }
    }

    /// The file asked for came: a Krux code opens a read, else the card says it is not one. An
    /// answer that is not the live ask's (after a lock, a Back or a newer press) is dropped.
    fn taken(
        &mut self,
        ticket: faraday_kernel::Ticket,
        got: Result<faraday_port::bytes::Bytes, faraday_keys::Refusal>,
    ) -> FlowFx<Krux> {
        if !self.file.take(ticket) || self.at != Step::Read || self.read.is_some() {
            return FlowFx::<Krux>::none();
        }
        match got.ok().and_then(|b| Code::of(b.expose())) {
            Some(code) => {
                self.not_code = false;
                self.handed = None;
                self.read = Some(Read::new(code, 0));
                return self.time_ask();
            }
            None => self.not_code = true,
        }
        FlowFx::<Krux>::none()
    }

    /// What the Read step says of a file or a code that was not taken goes as another is asked for,
    /// and as the step is left.
    fn not_taken_goes(&mut self) {
        self.not_code = false;
        self.handed = None;
    }

    /// The step on show is left: what it said of what was asked on it goes with it.
    fn step_left(&mut self) {
        self.not_taken_goes();
        self.said = None;
        self.typing = None;
    }

    /// The read ends with what it gave handed on: the read, the eye and the typed passphrase go.
    fn end_read(&mut self, cx: &Ctx<'_>) {
        self.read = None;
        self.handed = None;
        self.reveal.forget();
        self.clear_read(cx);
    }

    fn clear_read(&mut self, cx: &Ctx<'_>) {
        let _ = faraday_pass_field::update(&mut self.read_pass, faraday_pass_field::Msg::Clear, cx);
    }

    /// Open: the forms go to the session in one change, under a ticket.
    fn open(&mut self) -> FlowFx<Krux> {
        let none = FlowFx::<Krux>::none();
        if self.at != Step::Read {
            return none;
        }
        let Some(read) = self.read.as_mut() else {
            return none;
        };
        let typed = self.read_pass.job_copy();
        let Some(envelope) = read.code.envelope() else {
            return none;
        };
        match read.open(&typed, &mut self.open) {
            Go::Nothing => none,
            Go::Open(ticket, forms) => {
                none.change(OpenKef { envelope, forms }, ticket, |ticket, got| {
                    FlowMsg::Own(Own::Opened { ticket, got })
                })
            }
        }
    }

    /// The session's answer to an open. One that is not the live ask's (after a Cancel, a Back, a
    /// lock or a newer open) is dropped, and the read is not touched.
    fn opened(
        &mut self,
        ticket: Ticket,
        got: Result<KefOpened, faraday_kernel::session::OpenFailure>,
        cx: &Ctx<'_>,
    ) -> FlowFx<Krux> {
        let Some(read) = self.read.as_mut() else {
            return FlowFx::<Krux>::none();
        };
        let answer = match got {
            Ok(opened) => Ok((opened.plaintext, opened.retried)),
            Err(why) => Err(OpenFailure::from(why)),
        };
        match read.opened(ticket, answer, &mut self.open, cx.compute) {
            Some(Some(landing)) => self.landed(landing, cx),
            Some(None) | None => FlowFx::<Krux>::none(),
        }
    }

    /// Where an open's contents went. The note, the hex and a code inside are drawn on the read;
    /// a seed goes to the seed sheet with the code's id, and the read ends (`docs/KEF.md` §6).
    /// What the scanner reads goes up to be taken where its kind goes, and the read ends; where
    /// the parent has no place for it, it says so (`Own::Handed`), and it is never shown
    /// (`seeds/kef.rs:533-538, 692-700`).
    fn landed(&mut self, landing: Landing, cx: &Ctx<'_>) -> FlowFx<Krux> {
        // Whatever came out, it starts behind the eye, and an ask made over what was read before
        // opens nothing here.
        self.reveal.forget();
        match landing {
            // The passphrase opened the code and is of no more use.
            Landing::Note | Landing::Bytes | Landing::Deeper => {
                self.clear_read(cx);
                FlowFx::<Krux>::none()
            }
            Landing::Seed(sealed) => {
                let Some(read) = self.read.as_mut() else {
                    return FlowFx::<Krux>::none();
                };
                let id = read.code.id.clone();
                let words = read.take_seed();
                self.end_read(cx);
                match words {
                    Some(words) => {
                        FlowFx::<Krux>::none().out(Out::Seed(Seed { words, sealed, id }))
                    }
                    None => FlowFx::<Krux>::none(),
                }
            }
            Landing::Scanner => {
                let contents = self.read.as_mut().and_then(Read::take_contents);
                self.end_read(cx);
                let fx = FlowFx::<Krux>::none().out(Out::Forget);
                match contents {
                    Some(code) => fx.out(Out::Contents(code)),
                    None => fx,
                }
            }
        }
    }

    /// Make the code: the checks of the Make step, the bytes for the code drawn, then the seal
    /// (`compute.rs:729-757`, `539-580`).
    fn make(&mut self) -> FlowFx<Krux> {
        let none = FlowFx::<Krux>::none();
        if self.at != Step::Make || self.draw.live() || self.seal.live() {
            return none;
        }
        let Some(spec) = faraday_codec::kef::spec_of(self.options.version) else {
            self.said = Some(Said::Version);
            return none;
        };
        let random = match &self.options.id {
            IdChoice::Random(n) => *n,
            IdChoice::Label(_) | IdChoice::Fingerprint(_) | IdChoice::WordsFingerprint => 0,
        };
        self.said = None;
        self.made = None;
        // The files offered to write were the code's before.
        self.took = None;
        self.save.forget();
        let ticket = self.draw.begin();
        none.change(
            Draw {
                what: "kef code",
                n: spec.iv_len() + random + 4,
            },
            ticket,
            |ticket, got| FlowMsg::Own(Own::Drawn { ticket, got }),
        )
    }

    /// The bytes came: one draw for the IV, the id and the number the count's change is taken
    /// from. A draw that is not the live ask's is dropped.
    fn drawn(
        &mut self,
        ticket: Ticket,
        got: Result<faraday_port::bytes::Bytes, NoRandomness>,
        cx: &Ctx<'_>,
    ) -> FlowFx<Krux> {
        let none = FlowFx::<Krux>::none();
        if !self.draw.take(ticket) || self.at != Step::Make {
            return none;
        }
        // The passphrase is taken as it stands now: typed twice and one Faraday writes.
        if cx.view.facts.stick_in() {
            self.said = Some(Said::Stick);
            return none;
        }
        if !self.make_pass.ready()
            || !faraday_keys::kef::writable_passphrase(self.make_pass.secret().as_str())
        {
            self.said = Some(Said::Passphrase);
            return none;
        }
        let Ok(bytes) = got else {
            self.said = Some(Said::NoRandom);
            return none;
        };
        let Some(spec) = faraday_codec::kef::spec_of(self.options.version) else {
            self.said = Some(Said::Version);
            return none;
        };
        let drawn = bytes.expose();
        let iv_len = spec.iv_len();
        let random = match &self.options.id {
            IdChoice::Random(n) => *n,
            IdChoice::Label(_) | IdChoice::Fingerprint(_) | IdChoice::WordsFingerprint => 0,
        };
        let Some((iv, rest)) = drawn.split_at_checked(iv_len) else {
            self.said = Some(Said::NoRandom);
            return none;
        };
        let Some((fresh, number)) = rest.split_at_checked(random) else {
            self.said = Some(Said::NoRandom);
            return none;
        };
        let Ok(number) = <[u8; 4]>::try_from(number).map(u32::from_be_bytes) else {
            self.said = Some(Said::NoRandom);
            return none;
        };
        let public = |id: Vec<u8>| {
            (
                KefId::Bytes(id),
                faraday_keys::kef::count_with_change(self.rounds.count(), number),
            )
        };
        let (id, count) = match &self.options.id {
            IdChoice::Random(_) => (KefId::Bytes(fresh.to_vec()), self.rounds.count()),
            IdChoice::Label(l) => public(l.as_bytes().to_vec()),
            IdChoice::Fingerprint(f) => public(fingerprint_id(*f)),
            // The fingerprint of the key's words: worked out inside the key store.
            IdChoice::WordsFingerprint => match self.source {
                Source::Key(..) => (
                    KefId::WordsFingerprint,
                    faraday_keys::kef::count_with_change(self.rounds.count(), number),
                ),
                Source::Typed | Source::Wallet(_) => {
                    self.said = Some(Said::Id);
                    return none;
                }
            },
        };
        // The wallet the code is made of may have been removed, or its key held, since the pick.
        if let Source::Wallet(id) = self.source
            && let Some(why) = self.wallet_refusal(id, &cx.view)
        {
            self.said = Some(match why {
                Refusal::NoAddress => Said::NoAddress,
                _ => Said::NoWallet,
            });
            return none;
        }
        let from = match self.source {
            Source::Typed => SealFrom::Plaintext(faraday_port::bytes::Bytes::new(
                self.text.secret().as_str().as_bytes().to_vec(),
            )),
            Source::Key(id, _) => SealFrom::Key(id),
            Source::Wallet(_) => SealFrom::Plaintext(faraday_port::bytes::Bytes::new(
                self.of_wallet.text.as_bytes().to_vec(),
            )),
        };
        let ticket = self.seal.begin();
        none.change(
            SealKef {
                passphrase: self.make_pass.job_copy(),
                from,
                version: self.options.version,
                id,
                count,
                iv: iv.to_vec(),
            },
            ticket,
            |ticket, got| FlowMsg::Own(Own::Sealed { ticket, got }),
        )
    }

    /// The seal's answer. A late one (after a Cancel, a Left or a lock, or of an older make) is
    /// dropped. The picture is worked out here, not while drawing.
    fn sealed(
        &mut self,
        ticket: Ticket,
        got: Result<Vec<u8>, SealFailure>,
        cx: &Ctx<'_>,
    ) -> FlowFx<Krux> {
        let none = FlowFx::<Krux>::none();
        if !self.seal.take(ticket) || self.at != Step::Make {
            return none;
        }
        match got {
            Ok(bytes) => {
                let sealed = faraday_keys::kef::unwrap(&bytes);
                let (version, count) = sealed
                    .as_ref()
                    .map_or((self.options.version, self.rounds.count()), |e| {
                        (e.version, e.count)
                    });
                // Low error correction is for version 5 only, taken from the code made.
                let qr = faraday_present::kef_code::picture(
                    cx.compute,
                    &bytes,
                    version,
                    self.options.low,
                );
                let put = faraday_present::kef_code::pair(
                    matches!(self.options.id, IdChoice::Label(_)),
                    sealed.as_ref().ok(),
                    &bytes,
                    qr.as_ref(),
                    (version, count),
                    cx.compute,
                );
                self.made = Some(Made::new(qr, version, count, bytes));
                // The seal had the passphrase: a second code asks for it again, typed twice.
                let _ = faraday_pass_field::update(
                    &mut self.make_pass,
                    faraday_pass_field::Msg::Clear,
                    cx,
                );
                self.at = Step::Code;
                // The Make card's fields are gone: typing goes to the Code card's field.
                self.typing = None;
                self.check = Check::Idle;
                self.copying = false;
                self.pin = 0;
                self.by_rows = false;
                let ticket = self.save.begin();
                return none.change(put, ticket, |ticket, got| {
                    FlowMsg::Own(Own::Saved { ticket, got })
                });
            }
            Err(SealFailure::Sealing(e)) => self.said = Some(Said::of(e)),
            Err(SealFailure::Refused(faraday_kernel::session::KefRefusal::Stick)) => {
                self.said = Some(Said::Stick);
            }
            Err(SealFailure::Refused(
                faraday_kernel::session::KefRefusal::NoKey
                | faraday_kernel::session::KefRefusal::NotOffered,
            )) => self.said = Some(Said::NoKey),
            Err(SealFailure::Refused(_)) => self.said = Some(Said::Held),
            Err(SealFailure::Stopped) => {}
        }
        none
    }

    /// The put's answer: a toast names the picture's placed name, or the file's where there is
    /// no picture. One that is not the live put's (after a Left, a stick or a lock) is dropped.
    fn saved(
        &mut self,
        ticket: Ticket,
        got: Result<PlacedPair, faraday_keys::Refusal>,
    ) -> FlowFx<Krux> {
        let none = FlowFx::<Krux>::none();
        if !self.save.take(ticket) {
            return none;
        }
        self.took = got.as_ref().ok().map(|placed| crate::state::Took {
            png: placed.png.as_ref().map(|p| p.name.clone()),
            file: placed.file.name.clone(),
            wrote: false,
        });
        none.note(Toast::of(got))
    }

    /// The side of the picture the code made has, in modules.
    pub(crate) fn code_side(&self) -> Option<usize> {
        self.made
            .as_ref()
            .and_then(Made::picture)
            .map(faraday_codec::qr::QrMatrix::size)
    }

    /// Check my code ends: the field is wiped and the card is as before it was opened.
    fn check_off(&mut self) {
        self.check_pass = faraday_pass_field::State::new(
            faraday_pass_field::Kind::KefMake,
            faraday_pass_field::Where::KefCheck,
        );
        self.compare.forget();
        self.check = Check::Idle;
    }

    /// The Rounds or Label field takes a message: while the Make card is open and nothing is
    /// making. What the field now says is what the options hold.
    fn field_msg(&mut self, f: Field, msg: faraday_text_field::Msg, cx: &Ctx<'_>) -> FlowFx<Krux> {
        let on = self.at == Step::Make
            && !self.making()
            && match f {
                Field::Rounds => true,
                Field::Label => matches!(self.options.id, IdChoice::Label(_)),
            };
        if on {
            if matches!(msg, faraday_text_field::Msg::Press(_)) {
                self.typing = Some(f);
            }
            match f {
                Field::Rounds => self.rounds.update(msg, cx),
                Field::Label => {
                    let _ = faraday_text_field::update(&mut self.label, msg, cx);
                    self.options.id =
                        IdChoice::Label(faraday_port::Text::of(self.label.secret().as_str()));
                }
            }
        }
        FlowFx::<Krux>::none()
    }

    /// Whether the dice entry stands on the card on show, so it is drawn and has the keys.
    #[must_use]
    pub fn rolling(&self) -> bool {
        self.dice.open && self.at == Step::Make && !self.making()
    }

    /// Whether the dice entry is open, shown or behind another step: the composite puts the entry
    /// it hosts away once it is not.
    #[must_use]
    pub fn dice_open(&self) -> bool {
        self.dice.open
    }

    /// The bits the rounds add to each guess at the passphrase (`docs/KEF.md` §12), for the dice
    /// entry's strength line: none for a count Make refuses, which no code is sealed with.
    #[must_use]
    pub fn cost_bits(&self) -> f32 {
        let count = self.rounds.count();
        if crate::rules::count_taken(count) {
            (count as f32).log2()
        } else {
            0.0
        }
    }

    /// A press on the dice entry goes to the composite that hosts it; Cancel puts it away here
    /// too, with nothing filled.
    fn pad(&mut self, pad: Pad) -> FlowFx<Krux> {
        let none = FlowFx::<Krux>::none();
        if !self.rolling() {
            return none;
        }
        if pad == Pad::Close {
            self.dice.open = false;
        }
        none.out(Out::Pad(pad))
    }

    /// Use on the dice entry: its words fill the passphrase and its repeat, and the entry goes.
    /// Practice puts its public passphrase in their place (`docs/DEMO.md` §5.2). Rolls that made
    /// no word fill nothing (`main`'s `use_words`).
    fn rolled(&mut self, words: &SecretText, cx: &Ctx<'_>) -> FlowFx<Krux> {
        let none = FlowFx::<Krux>::none();
        if !self.rolling() {
            return none;
        }
        self.dice.open = false;
        self.typing = None;
        if words.as_str().is_empty() {
            return none;
        }
        let phrase = if cx.view.mode.practice {
            SecretText::of(faraday_pass_field::SAMPLE)
        } else {
            SecretText::of(words.as_str())
        };
        let fill = faraday_pass_field::Msg::Fill(phrase);
        self.pass_msg(Slot::Make, fill, cx)
    }

    /// The options as Make seals them: the version, low error correction and id chosen, and
    /// the count the Rounds field says, its one home.
    pub(crate) fn options(&self) -> crate::rules::Options {
        crate::rules::Options {
            count: self.rounds.count(),
            ..crate::rules::clone_options(&self.options)
        }
    }

    /// Check my code: the code made is opened under the passphrase typed again, in the forms
    /// the Read step tries.
    fn compare(&mut self, cx: &Ctx<'_>) -> FlowFx<Krux> {
        let none = FlowFx::<Krux>::none();
        if !self.check.asking() || self.compare.live() {
            return none;
        }
        let Some(envelope) = self
            .made
            .as_ref()
            .and_then(|m| faraday_keys::kef::unwrap(m.wire()).ok())
        else {
            return none;
        };
        if cx.view.facts.stick_in() || self.check_pass.is_empty() {
            return none;
        }
        let forms = faraday_keys::kef::reading_passphrases(self.check_pass.secret().as_str())
            .into_iter()
            .map(|z| faraday_port::bytes::Bytes::new(z.to_vec()))
            .collect();
        self.check = Check::Comparing;
        let ticket = self.compare.begin();
        match self.source {
            Source::Typed | Source::Wallet(_) => {
                none.change(OpenKef { envelope, forms }, ticket, |ticket, got| {
                    FlowMsg::Own(Own::Compared {
                        ticket,
                        got: Compared::Text(got),
                    })
                })
            }
            // A key's seed never leaves the key store: it opens the code and compares there.
            Source::Key(key, _) => none.change(
                CheckKef {
                    envelope,
                    forms,
                    key,
                },
                ticket,
                |ticket, got| {
                    FlowMsg::Own(Own::Compared {
                        ticket,
                        got: Compared::Key(got),
                    })
                },
            ),
        }
    }

    /// The open of Check my code answered. A late one (a Skip, a Back, a stick or a lock) is
    /// dropped. What opened is compared with what the code was made from.
    fn compared(&mut self, ticket: Ticket, got: Compared) {
        if !self.compare.take(ticket) || self.check != Check::Comparing {
            return;
        }
        let same = match got {
            Compared::Text(got) => got.map(|opened| {
                let made_of = match self.source {
                    Source::Wallet(_) => self.of_wallet.text.as_bytes(),
                    Source::Typed | Source::Key(..) => self.text.secret().as_str().as_bytes(),
                };
                opened.plaintext.expose().as_slice() == made_of
            }),
            Compared::Key(got) => got,
        };
        match same {
            Ok(same) => {
                self.check = if same { Check::Checked } else { Check::Other };
                if same {
                    self.check_pass = faraday_pass_field::State::new(
                        faraday_pass_field::Kind::KefMake,
                        faraday_pass_field::Where::KefCheck,
                    );
                }
            }
            Err(_) => self.check = Check::Failed,
        }
    }

    /// A scanned code: a Krux code opens a read, else the card says it is not one.
    fn code(&mut self, code: &[u8]) -> FlowFx<Krux> {
        if self.at != Step::Read || self.read.is_some() {
            return FlowFx::<Krux>::none();
        }
        match Code::of(code) {
            Some(code) => {
                self.not_code = false;
                self.handed = None;
                self.read = Some(Read::new(code, 0));
                return self.time_ask();
            }
            None => self.not_code = true,
        }
        FlowFx::<Krux>::none()
    }
}

/// Whether the wallet is a silent payments one whose key waits for its backup: its descriptor is
/// its address, which is not shown until then.
fn wallet_waits(id: WalletId, view: &View<'_>) -> bool {
    view.session
        .wallet(id)
        .is_some_and(|w| faraday_present::wallet_files::address_waits(w, view))
}

/// A fingerprint as Krux writes it as a code's id: its 8 lower-case hex characters as text.
fn fingerprint_id(f: [u8; 4]) -> Vec<u8> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    f.iter()
        .flat_map(|b| [HEX[usize::from(b >> 4)], HEX[usize::from(b & 15)]])
        .collect()
}

impl StepFlow for Krux {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    const JOBS: &'static [faraday_kernel::JobKind] = &[
        faraday_kernel::JobKind("session.kef_open"),
        faraday_kernel::JobKind("session.kef_seal"),
    ];

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: STEPS.to_vec(),
            known: true,
        }
    }

    fn at(&self) -> Step {
        self.at
    }

    /// Each step's section of the Guide; none where the guide has no section for it.
    fn guide_part(&self, s: Step) -> Option<&'static str> {
        match s {
            Step::Contents => Some("kef-tool.contents"),
            Step::Make => Some("kef-tool.make"),
            Step::Code => Some("kef-tool.code"),
            Step::Read => None,
        }
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        match s {
            Step::Contents => match self.source {
                Source::Typed if self.contents_ok() => Some(Answer::Typed(self.text.bytes())),
                Source::Key(_, fp) => Some(Answer::Key(self.key_name.clone(), fp)),
                Source::Wallet(_) if !self.of_wallet.text.is_empty() => {
                    Some(Answer::Wallet(self.of_wallet.name.clone()))
                }
                Source::Typed | Source::Wallet(_) => None,
            },
            Step::Read | Step::Make | Step::Code => None,
        }
    }

    fn back_stop(&self) -> Option<Step> {
        None
    }

    fn running(&self) -> bool {
        self.file.live()
            || self.making()
            || self.compare.live()
            || self.read.as_ref().is_some_and(Read::working)
    }

    fn begun(&self) -> bool {
        self.read.is_some() || self.dice.open || !self.text.is_empty() || self.make_pass.holds_any()
    }

    fn cancel(&self) -> CancelOffer {
        if self.dice.open
            || self.text.holds_any()
            || self.make_pass.holds_any()
            || self.read_pass.holds_any()
            || self.check_pass.holds_any()
        {
            CancelOffer::Ask(TYPED)
        } else {
            CancelOffer::Now
        }
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (Krux, FlowFx<Krux>) {
        (Krux::new(), FlowFx::<Krux>::none())
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<Krux>, Refusal> {
        // A code on show: the container's Done closes it, as the read's own Done did.
        if self.at == Step::Read && self.showing_code() {
            return Ok(self.press(Press::CancelRead, cx));
        }
        // Make is not there while the dice entry stands in the card's place.
        if self.rolling() {
            return Ok(FlowFx::<Krux>::none());
        }
        if let Some(why) = self.forward_refusal(&cx.view) {
            return Err(why);
        }
        match self.at {
            Step::Read => {
                self.step_left();
                self.at = Step::Contents;
                Ok(FlowFx::<Krux>::none())
            }
            Step::Contents => {
                self.step_left();
                self.at = Step::Make;
                Ok(FlowFx::<Krux>::none())
            }
            Step::Make => Ok(self.make()),
            Step::Code if self.check.asking() => Ok(self.compare(cx)),
            Step::Code => Ok(FlowFx::<Krux>::none().out(Out::Leave(Ending::Finished))),
        }
    }

    fn onward(&self, view: &View<'_>) -> Onward<Refusal> {
        if self.rolling() {
            return Onward::Hidden;
        }
        Onward::of(self.forward_refusal(view))
    }

    fn back(&mut self) -> Back {
        match position(self.at) {
            0 => Back::Leave,
            n => {
                if self.at == Step::Code {
                    self.check_off();
                    self.copying = false;
                }
                self.at = STEPS[n - 1];
                self.step_left();
                Back::Stepped
            }
        }
    }

    fn open(&mut self, s: Step) -> bool {
        if self.running() {
            return false;
        }
        let at = position(s);
        if !STEPS[..at].iter().all(|e| self.answered(*e)) || s == Step::Code {
            return false;
        }
        self.at = s;
        self.step_left();
        true
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<Krux> {
        // What Make said was wrong is said of the passphrase and the options as they stood.
        if matches!(
            m,
            Own::Press(_) | Own::Pass(..) | Own::Field(..) | Own::Rolled(_)
        ) {
            self.said = None;
        }
        match m {
            Own::Press(p) => self.press(p, cx),
            Own::Pass(slot, msg) => self.pass_msg(slot, msg, cx),
            Own::Pad(pad) => self.pad(pad),
            Own::Rolled(words) => self.rolled(&words, cx),
            Own::Taken { ticket, got } => self.taken(ticket, got),
            Own::Opened { ticket, got } => self.opened(ticket, got, cx),
            Own::Drawn { ticket, got } => self.drawn(ticket, got, cx),
            Own::Sealed { ticket, got } => self.sealed(ticket, got, cx),
            Own::Saved { ticket, got } => self.saved(ticket, got),
            Own::Compared { ticket, got } => {
                self.compared(ticket, got);
                FlowFx::<Krux>::none()
            }
            Own::Field(f, msg) => self.field_msg(f, msg, cx),
            Own::Scanned(text) => self.code(text.as_str().as_bytes()),
            Own::Code(code) => {
                let stopped = self.read.as_mut().is_some_and(|r| r.stop(&mut self.open));
                self.end_read(cx);
                let fx = self.code(code.expose());
                if stopped {
                    return fx.change(StopKef(KefJob::Open), (), |(), ()| FlowMsg::Own(Own::Ended));
                }
                fx
            }
            Own::Timed { ticket, got } => {
                if self.timing.take(ticket) && got.is_some() {
                    self.rate = got;
                }
                FlowFx::<Krux>::none()
            }
            Own::Reveal(a) => {
                let _ = self.reveal.answer(a);
                FlowFx::<Krux>::none()
            }
            Own::Ended => FlowFx::<Krux>::none(),
            Own::Handed(why) => {
                self.handed = Some(why);
                FlowFx::<Krux>::none()
            }
        }
    }

    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<Krux> {
        match n {
            // A stick arriving closes the read and empties every typed secret (`main`'s
            // `pass_field::stick_arrived` and the sheet's close).
            Notice::Facts(FactsChanged::Sticks) if cx.view.facts.stick_in() => {
                self.file.forget();
                self.open.forget();
                self.draw.forget();
                self.seal.forget();
                self.compare.forget();
                self.save.forget();
                self.check = Check::Idle;
                self.said = None;
                self.not_taken_goes();
                self.copying = false;
                self.dice.open = false;
                self.read = None;
                self.reveal.forget();
                self.made = None;
            }
            Notice::Hide => self.reveal.hide(),
            // A page left keeps the read, what was typed and what runs, until a lock (A13): an
            // open or a seal under way ends and is found on the way back. The ask out is
            // dropped, so a late answer opens nothing.
            Notice::Left => self.reveal.forget(),
            Notice::Facts(_) | Notice::Shared(_) | Notice::LockStopped => {}
        }
        FlowFx::<Krux>::none()
    }

    /// The person ended the flow: every typed secret and the read go.
    fn discard(&mut self) {
        self.reset();
    }

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        match m {
            Own::Press(Press::Open | Press::Dice) | Own::Pad(_) if !view.facts.may_load_keys() => {
                Some(Refusal::Stick)
            }
            Own::Press(Press::Version(v)) if !WRITTEN_VERSIONS.contains(v) => {
                Some(Refusal::Options(Problem::Version))
            }
            Own::Press(Press::Id(n))
                if !matches!(
                    usize::from(*n),
                    faraday_keys::kef::DEFAULT_ID_LEN | faraday_keys::kef::LONG_ID_LEN
                ) =>
            {
                Some(Refusal::Options(Problem::Id))
            }
            Own::Press(Press::Source(Source::Key(id, fp)))
                if key_offer(view, *id).map(|(f, _)| f) != Some(*fp) =>
            {
                Some(Refusal::NoKey)
            }
            Own::Press(Press::Source(Source::Wallet(id))) if wallet_waits(*id, view) => {
                Some(Refusal::NoAddress)
            }
            Own::Press(_)
            | Own::Pass(..)
            | Own::Pad(_)
            | Own::Rolled(_)
            | Own::Taken { .. }
            | Own::Opened { .. }
            | Own::Ended
            | Own::Handed(_)
            | Own::Drawn { .. }
            | Own::Sealed { .. }
            | Own::Scanned(_)
            | Own::Code(_)
            | Own::Timed { .. }
            | Own::Compared { .. }
            | Own::Saved { .. }
            | Own::Field(..)
            | Own::Reveal(_) => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        self.reset();
        Ending::Cancelled
    }
}
