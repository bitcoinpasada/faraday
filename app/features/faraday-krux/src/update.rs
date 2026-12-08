use faraday_kernel::session::{
    Consent, Draw, KefId, KefJob, KefOpened, KefTime, NoRandomness, OpenKef, PlacedPair,
    PutOutboxPairBeside, SealFailure, SealFrom, SealKef, StopKef, TakeFile,
};
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FactsChanged, FlowFx, FlowMsg, Loss, Notice, Onward,
    Public, StepFlow, Steps, View,
};
use faraday_kernel::{ScanFor, Ticket};
use faraday_keys::kef::WRITTEN_VERSIONS;

use crate::read::{Go, Landing, OpenFailure, Read, Stage};
use crate::rules::{Code, IdChoice, Problem, sizes};
use crate::state::{Check, Field, Made, Said, Slot, Source, key_offer, wallet_offer};
use crate::{Krux, Out, Own, Press, Sealed, Seed};
use faraday_strings::EN;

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
    /// A wallet that is not loaded or is a silent payments wallet's, picked or sent on.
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

/// What a toast says.
#[derive(Public)]
pub enum Toast {
    /// The code's picture, or its file where it has none, is in the Outbox under this name.
    Saved(faraday_text::Text),
    /// The Outbox would not take the code's files.
    NotSaved,
}

fn position(s: Step) -> usize {
    STEPS.iter().position(|m| *m == s).unwrap_or(0)
}

impl Krux {
    /// The bytes the code holds: the text typed, or the key's entropy.
    pub(crate) fn plain_len(&self, view: &View<'_>) -> usize {
        match self.source {
            Source::Typed => self.text.bytes(),
            Source::Key(id, _) => key_offer(view, id).map_or(0, |(_, n)| n),
            Source::Wallet(..) => self.wallet_len,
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
                Source::Key(..) | Source::Wallet(..) => true,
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
            Slot::Make => self.at == Step::Make && !self.making(),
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
                    Source::Wallet(id, fp) => match wallet_offer(view, id) {
                        Some((d, f)) if f == fp => {
                            if d.len() > TEXT_MAX {
                                return Some(Refusal::TooLong);
                            }
                        }
                        Some(_) | None => return Some(Refusal::NoWallet),
                    },
                }
                view.facts.stick_in().then_some(Refusal::Stick)
            }
            Step::Make => self.make_refusal(view),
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
        self.options.problem().map(Refusal::Options)
    }

    /// A press on the card of the open step.
    fn press(&mut self, p: Press, cx: &Ctx<'_>) -> FlowFx<Krux> {
        let none = FlowFx::<Krux>::none();
        match p {
            Press::File(i) => {
                if self.at != Step::Read
                    || self.read.is_some()
                    || self.file.live()
                    || !cx.view.facts.may_load_keys()
                {
                    return none;
                }
                let Some(&id) = Krux::files(&cx.view).get(usize::from(i)) else {
                    return none;
                };
                self.not_code = false;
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
                self.handed = false;
                let _ = faraday_pass_field::update(
                    &mut self.read_pass,
                    faraday_pass_field::Msg::Clear,
                    cx,
                );
                none
            }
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
                    Source::Typed => {
                        if matches!(
                            self.options.id,
                            IdChoice::WordsFingerprint | IdChoice::Fingerprint(_)
                        ) {
                            self.options.id = IdChoice::Random(faraday_keys::kef::DEFAULT_ID_LEN);
                        }
                    }
                    Source::Key(id, fp) => {
                        if key_offer(&cx.view, id).map(|(f, _)| f) != Some(fp) {
                            return none;
                        }
                        self.options.id = IdChoice::WordsFingerprint;
                        if let Some(k) = cx.view.session.key(id) {
                            self.key_name = k.name.clone();
                        }
                    }
                    Source::Wallet(id, fp) => {
                        let Some((descriptor, found)) = wallet_offer(&cx.view, id) else {
                            return none;
                        };
                        if found != fp {
                            return none;
                        }
                        self.wallet_len = descriptor.len();
                        // The wallet's key is the id where it has one; else a random one.
                        self.options.id = match fp {
                            Some(f) => IdChoice::Fingerprint(f),
                            None => IdChoice::Random(faraday_keys::kef::DEFAULT_ID_LEN),
                        };
                        if let Some(w) = cx.view.session.wallet(id) {
                            self.key_name = w.name.clone();
                        }
                    }
                }
                self.source = source;
                none
            }
            Press::IdKey => {
                if self.at == Step::Make && !self.making() && matches!(self.source, Source::Key(..))
                {
                    self.options.id = IdChoice::WordsFingerprint;
                }
                none
            }
            Press::IdWallet => {
                if self.at == Step::Make
                    && !self.making()
                    && let Source::Wallet(_, Some(fp)) = self.source
                {
                    self.options.id = IdChoice::Fingerprint(fp);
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
                self.handed = false;
                self.read = Some(Read::new(code, 0));
                return self.time_ask();
            }
            None => self.not_code = true,
        }
        FlowFx::<Krux>::none()
    }

    /// The read ends with what it gave handed on: the read, the eye and the typed passphrase go.
    fn end_read(&mut self, cx: &Ctx<'_>) {
        self.read = None;
        self.handed = false;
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
    /// What the scanner reads has no part to go to here yet, so the read ends and it is dropped,
    /// never shown (`seeds/kef.rs:533-538, 692-700`).
    fn landed(&mut self, landing: Landing, cx: &Ctx<'_>) -> FlowFx<Krux> {
        // Whatever came out, it starts behind the eye, and an ask made over what was read before
        // opens nothing here.
        self.reveal.forget();
        match landing {
            Landing::Note | Landing::Bytes => FlowFx::<Krux>::none(),
            Landing::Deeper => {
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
                self.read = None;
                self.handed = true;
                self.clear_read(cx);
                FlowFx::<Krux>::none()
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
                faraday_keys::kef::count_with_change(self.options.count, number),
            )
        };
        let (id, count) = match &self.options.id {
            IdChoice::Random(_) => (KefId::Bytes(fresh.to_vec()), self.options.count),
            IdChoice::Label(l) => public(l.as_bytes().to_vec()),
            IdChoice::Fingerprint(f) => public(fingerprint_id(*f)),
            // The fingerprint of the key's words: worked out inside the key store.
            IdChoice::WordsFingerprint => match self.source {
                Source::Key(..) => (
                    KefId::WordsFingerprint,
                    faraday_keys::kef::count_with_change(self.options.count, number),
                ),
                Source::Typed | Source::Wallet(..) => {
                    self.said = Some(Said::Id);
                    return none;
                }
            },
        };
        let from = match self.source {
            Source::Typed => SealFrom::Plaintext(faraday_port::bytes::Bytes::new(
                self.text.secret().as_str().as_bytes().to_vec(),
            )),
            Source::Key(id, _) => SealFrom::Key(id),
            Source::Wallet(id, _) => match wallet_offer(&cx.view, id) {
                Some((d, _)) => {
                    SealFrom::Plaintext(faraday_port::bytes::Bytes::new(d.into_bytes()))
                }
                None => {
                    self.said = Some(Said::NoKey);
                    return none;
                }
            },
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
                    .map_or((self.options.version, self.options.count), |e| {
                        (e.version, e.count)
                    });
                // Low error correction is for version 5 only, taken from the code made.
                let low = self.options.low && version == 5;
                let text = faraday_codec::kef::base43_encode(&bytes);
                let ecc = if low {
                    faraday_codec::qr::Ecc::Low
                } else {
                    faraday_codec::qr::Ecc::Medium
                };
                let qr = faraday_codec::qr::encode_bounded(
                    cx.compute,
                    faraday_codec::qr::Payload::Alphanumeric(text.as_bytes()),
                    ecc,
                    LARGEST_CODE,
                )
                .ok();
                let put = self.files_of(
                    sealed.as_ref().ok(),
                    &bytes,
                    qr.as_ref(),
                    version,
                    count,
                    cx,
                );
                self.made = Some(Made::new(qr, version, count, bytes));
                self.at = Step::Code;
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

    /// The code's picture and file as the Outbox is given them (`main`'s `kef_save_files`): the
    /// names carry the version and the first bytes of the id, the picture is labelled with what is
    /// on the paper anyway (the version, the rounds and a typed id) and never says what the code
    /// holds. A code too large for one picture is a file alone. Public: the code is sealed.
    fn files_of(
        &self,
        envelope: Option<&faraday_keys::kef::Envelope>,
        bytes: &[u8],
        qr: Option<&faraday_codec::qr::QrMatrix>,
        version: u8,
        count: u32,
        cx: &Ctx<'_>,
    ) -> PutOutboxPairBeside {
        let id = envelope.map(|e| e.id.clone()).unwrap_or_default();
        let hex = faraday_crypto::hex::encode_string(&id[..id.len().min(4)]);
        let v = faraday_text::Text::num(u64::from(version));
        let name = |template: &'static str| faraday_text::Text::fill(template, &[&v, &hex]);
        let png = qr.map(|code| {
            let version_line = faraday_text::Text::fill(
                EN.kef_code_label_version,
                &[&v, &faraday_text::Text::num(u64::from(count))],
            );
            let mut lines = vec![version_line];
            if matches!(self.options.id, IdChoice::Label(_))
                && let Some(t) = faraday_codec::kef::id_text(&id)
            {
                lines.push(faraday_text::Text::fill(
                    EN.kef_code_label_id,
                    &[&faraday_text::Text::of(t)],
                ));
            }
            let lines: Vec<&str> = lines.iter().map(faraday_text::Text::as_str).collect();
            (
                name(EN.kef_code_png_name),
                faraday_organisms::labelled_png(cx.compute, code, EN.kef_code_title, &lines),
            )
        });
        PutOutboxPairBeside {
            png,
            file: (
                name(EN.kef_code_file_name),
                faraday_port::bytes::Bytes::new(bytes.to_vec()),
            ),
            secret: Consent::none(),
        }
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
        match got {
            Ok(placed) => {
                let name = placed.png.map_or(placed.file.name, |p| p.name);
                none.note(Toast::Saved(name))
            }
            Err(_) => none.note(Toast::NotSaved),
        }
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
        self.check_pass = faraday_pass_field::State::new(faraday_pass_field::Kind::KefMake);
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
                Field::Rounds => {
                    let _ = faraday_text_field::update(&mut self.rounds, msg, cx);
                    self.sync_rounds();
                }
                Field::Label => {
                    let _ = faraday_text_field::update(&mut self.label, msg, cx);
                    self.options.id =
                        IdChoice::Label(faraday_port::Text::of(self.label.secret().as_str()));
                }
            }
        }
        FlowFx::<Krux>::none()
    }

    /// The rounds the field says: whole digits only, else none, which the count's refusal names.
    pub(crate) fn sync_rounds(&mut self) {
        let t = self.rounds.secret().as_str();
        self.options.count = if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) {
            t.parse().unwrap_or(0)
        } else {
            0
        };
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
            .and_then(|m| faraday_keys::kef::unwrap(&m.wire).ok())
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
        none.change(OpenKef { envelope, forms }, ticket, |ticket, got| {
            FlowMsg::Own(Own::Compared { ticket, got })
        })
    }

    /// The open of Check my code answered. A late one (a Skip, a Back, a stick or a lock) is
    /// dropped. What opened is compared with what the code was made from.
    fn compared(
        &mut self,
        ticket: Ticket,
        got: Result<KefOpened, faraday_kernel::session::OpenFailure>,
        cx: &Ctx<'_>,
    ) {
        if !self.compare.take(ticket) || self.check != Check::Comparing {
            return;
        }
        match got {
            Ok(opened) => {
                let plain = opened.plaintext.expose();
                let same = match self.source {
                    Source::Typed => plain == self.text.secret().as_str().as_bytes(),
                    Source::Wallet(id, _) => {
                        wallet_offer(&cx.view, id).is_some_and(|(d, _)| plain == d.as_bytes())
                    }
                    // The key's words never leave the key store, so the code is known by what it
                    // is: the seed's entropy, as long as the key's.
                    Source::Key(id, _) => {
                        key_offer(&cx.view, id).is_some_and(|(_, n)| plain.len() == n)
                    }
                };
                self.check = if same { Check::Checked } else { Check::Other };
                if same {
                    self.check_pass =
                        faraday_pass_field::State::new(faraday_pass_field::Kind::KefMake);
                }
            }
            Err(_) => self.check = Check::Failed,
        }
    }

    /// A scanned Krux code's text: a Krux code opens a read, else the card says it is not one.
    fn scanned(&mut self, text: &faraday_text::secret::SecretText) -> FlowFx<Krux> {
        if self.at != Step::Read || self.read.is_some() {
            return FlowFx::<Krux>::none();
        }
        match Code::of(text.as_str().as_bytes()) {
            Some(code) => {
                self.not_code = false;
                self.handed = false;
                self.read = Some(Read::new(code, 0));
                return self.time_ask();
            }
            None => self.not_code = true,
        }
        FlowFx::<Krux>::none()
    }
}

/// The largest code written: a descriptor's (`docs/QR.md`).
const LARGEST_CODE: u8 = 25;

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

    fn answer(&self, s: Step) -> Option<Answer> {
        match s {
            Step::Contents => match self.source {
                Source::Typed if self.contents_ok() => Some(Answer::Typed(self.text.bytes())),
                Source::Key(_, fp) => Some(Answer::Key(self.key_name.clone(), fp)),
                Source::Wallet(..) => Some(Answer::Wallet(self.key_name.clone())),
                Source::Typed => None,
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
        self.read.is_some() || !self.text.is_empty() || self.make_pass.holds_any()
    }

    fn cancel(&self) -> CancelOffer {
        if self.text.holds_any()
            || self.make_pass.holds_any()
            || self.read_pass.holds_any()
            || self.check_pass.holds_any()
        {
            CancelOffer::Ask(TYPED)
        } else {
            CancelOffer::Now
        }
    }

    fn start(_carried: &mut Carried, cx: &Ctx<'_>) -> (Krux, FlowFx<Krux>) {
        let mut flow = Krux::new();
        // The rounds field starts at Krux's own count, which is also the options' count.
        let _ = faraday_text_field::update(
            &mut flow.rounds,
            faraday_text_field::Msg::Fill(faraday_text::secret::SecretText::of(
                &flow.options.count.to_string(),
            )),
            cx,
        );
        (flow, FlowFx::<Krux>::none())
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<Krux>, Refusal> {
        // A code on show: the container's Done closes it, as the read's own Done did.
        if self.at == Step::Read && self.showing_code() {
            return Ok(self.press(Press::CancelRead, cx));
        }
        if let Some(why) = self.forward_refusal(&cx.view) {
            return Err(why);
        }
        match self.at {
            Step::Read => {
                self.at = Step::Contents;
                Ok(FlowFx::<Krux>::none())
            }
            Step::Contents => {
                self.at = Step::Make;
                Ok(FlowFx::<Krux>::none())
            }
            Step::Make => Ok(self.make()),
            Step::Code if self.check.asking() => Ok(self.compare(cx)),
            Step::Code => Ok(FlowFx::<Krux>::none().out(Out::Leave(Ending::Finished))),
        }
    }

    fn onward(&self, view: &View<'_>) -> Onward<Refusal> {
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
        true
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<Krux> {
        match m {
            Own::Press(p) => self.press(p, cx),
            Own::Pass(slot, msg) => self.pass_msg(slot, msg, cx),
            Own::Taken { ticket, got } => self.taken(ticket, got),
            Own::Opened { ticket, got } => self.opened(ticket, got, cx),
            Own::Drawn { ticket, got } => self.drawn(ticket, got, cx),
            Own::Sealed { ticket, got } => self.sealed(ticket, got, cx),
            Own::Saved { ticket, got } => self.saved(ticket, got),
            Own::Compared { ticket, got } => {
                self.compared(ticket, got, cx);
                FlowFx::<Krux>::none()
            }
            Own::Field(f, msg) => self.field_msg(f, msg, cx),
            Own::Scanned(text) => self.scanned(&text),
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
                self.copying = false;
                self.read = None;
                self.reveal.forget();
                self.made = None;
                for slot in [Slot::Read, Slot::Text, Slot::Make, Slot::Check] {
                    let _ = faraday_pass_field::update(
                        self.pass_mut(slot),
                        faraday_pass_field::Msg::Clear,
                        cx,
                    );
                }
            }
            Notice::Left => {
                let out = self.read.as_ref().is_some_and(Read::working);
                let sealing = self.seal.live();
                if self.compare.live() {
                    return FlowFx::<Krux>::none()
                        .change(StopKef(KefJob::Open), (), |(), ()| FlowMsg::Own(Own::Ended));
                }
                if out {
                    return FlowFx::<Krux>::none()
                        .change(StopKef(KefJob::Open), (), |(), ()| FlowMsg::Own(Own::Ended));
                }
                if sealing {
                    return FlowFx::<Krux>::none()
                        .change(StopKef(KefJob::Seal), (), |(), ()| FlowMsg::Own(Own::Ended));
                }
            }
            Notice::Hide => self.reveal.hide(),
            Notice::Facts(_) | Notice::Shared(_) | Notice::LockStopped => {}
        }
        FlowFx::<Krux>::none()
    }

    /// The page is left (after `notice` stopped what ran): every typed secret and the read go.
    fn left(&mut self) {
        self.reset();
    }

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        match m {
            Own::Press(Press::Open) if !view.facts.may_load_keys() => Some(Refusal::Stick),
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
            Own::Press(Press::Source(Source::Wallet(id, fp)))
                if wallet_offer(view, *id).map(|(_, f)| f) != Some(*fp) =>
            {
                Some(Refusal::NoWallet)
            }
            Own::Press(_)
            | Own::Pass(..)
            | Own::Taken { .. }
            | Own::Opened { .. }
            | Own::Ended
            | Own::Drawn { .. }
            | Own::Sealed { .. }
            | Own::Scanned(_)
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
