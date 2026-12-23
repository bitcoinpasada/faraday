use faraday_bip::keys::{Network, ScriptType};
use faraday_forms::Form;
use faraday_kernel::session::{KeepCheck, Mark, NotKept, ReadFile};
use faraday_kernel::{
    AtLock, Back, CancelOffer, Carried, Ctx, Ending, FactsChanged, FlowFx, FlowMsg, KeyId, Notice,
    Onward, Public, ScanFor, SelfTest, StepFlow, Steps, Ticket, View,
};
use faraday_keys::Keys;
use faraday_pass_field as pass;
use faraday_port::event::{Key, Typed};
use faraday_port::values::Medium;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_ways_in::correct::{Offered, Outcome, Press as Fix};
use faraday_ways_in::{self as ways, LineKey, PartProblem, Took};
use faraday_word_grid as grid;

use crate::account::{Account, coin};
use crate::compare;
use crate::flow::{Answer, Facts, Flow, Problem, Setup, Step, step};
use crate::made::{self, Refused};
use crate::multisig_check;
use crate::path;
use crate::{Field, Out, Own, Page, Press, Said};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// A stick is in the way of keys and secrets; the medium it is.
    Stick(Medium),
    /// Keep this key before the self-test has passed.
    SelfTest,
    /// Not offered here now: a press under the confirmation sheet while it stands, or one of the
    /// Result's while the wallet is being added.
    NotOffered,
}

/// Whether `msg`, pressed with a stick in, begins what needs the stick out: the Seed card's
/// **Type the words** and **Scan a SeedQR**, which take a seed (FLOWS, decisions 8 and 9). The
/// device asks for the stick to be pulled and sends the press again once it is. The Setup card's
/// Scan reads a public setup and waits for nothing.
#[must_use]
pub fn waits_for_the_stick(state: &crate::State, msg: &crate::Msg) -> bool {
    let flow = state.inner();
    flow.begun
        && flow.open == step::SEED
        && match msg {
            FlowMsg::Own(Own::Press(Press::Ways(ways::Press::Scan))) => true,
            FlowMsg::Own(Own::Press(Press::Ways(ways::Press::Form(code)))) => {
                *code == Form::Words.code()
                    || Form::from_code(*code)
                        .is_some_and(|f| f == Form::Krux || ways::Parts::takes(f))
            }
            FlowMsg::Own(Own::Press(Press::KruxScan | Press::KruxFile(_))) => true,
            _ => false,
        }
}

impl Flow {
    /// The press the open card's Continue makes: none where the card is one choice (a way in, a
    /// passphrase or no passphrase, an account row). Both `onward` and `forward` read it.
    fn onward_press(&self, view: &View<'_>) -> Option<Press> {
        if !self.begun {
            return None;
        }
        match self.at() {
            // Check a multisig setup's Result: Add this wallet, or Open the wallet once it is
            // loaded here; none while the add is out or its sheet stands.
            Step::Result if self.for_check => {
                if self.sheet.is_some() || self.adding_wallet.live() {
                    None
                } else if self.loaded(view).is_some() {
                    Some(Press::OpenWallet)
                } else {
                    Some(Press::Add)
                }
            }
            // A setup is taken by the press on its way: the card has no Continue.
            Step::Setup => None,
            Step::Seed if self.takes_parts() => Some(Press::Parts),
            Step::Seed => self.types_words().then_some(Press::Words),
            Step::Passphrase if self.facts.is_some() => Some(Press::Done),
            Step::Passphrase => self.adding.then_some(Press::UsePass),
            Step::Account => self.path_open.then_some(Press::UsePath),
            Step::Result => Some(Press::Done),
        }
    }
}

impl StepFlow for Flow {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    // The session's compare, which runs while its answer is waited for.
    const JOBS: &'static [faraday_kernel::JobKind] = &[faraday_kernel::JobKind("session.compare")];

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: self.order().into_iter().map(Step::of).collect(),
            known: true,
        }
    }

    fn at(&self) -> Step {
        Step::of(self.open_card())
    }

    /// Each card's section of the Guide. Check a multisig setup has its own Setup and Result;
    /// the seed and passphrase it asks for are My seed makes my wallet's cards.
    fn guide_part(&self, s: Step) -> Option<&'static str> {
        Some(match s {
            Step::Setup => "multisig-check.setup",
            Step::Seed => "seed-check.seed",
            Step::Passphrase => "seed-check.passphrase",
            Step::Account => "seed-check.account",
            Step::Result if self.for_check => "multisig-check.result",
            Step::Result => "seed-check.result",
        })
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        let k = s.number();
        if !self.answered(k) {
            return None;
        }
        Some(match s {
            Step::Setup => Answer::Setup,
            Step::Seed => Answer::Words,
            Step::Passphrase => Answer::Key,
            Step::Account => Answer::Account,
            Step::Result => Answer::Made,
        })
    }

    fn back_stop(&self) -> Option<Step> {
        None
    }

    /// A compare is out: the check is in the session until it answers, so nothing that drops
    /// the Result goes before then.
    fn running(&self) -> bool {
        compare::out(self) || self.adding_wallet.live() || self.sheet.is_some()
    }

    fn begun(&self) -> bool {
        self.begun
    }

    /// A Cancel ends the flow at once, as it always has.
    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    fn start(_carried: &mut Carried, cx: &Ctx<'_>) -> (Flow, FlowFx<Flow>) {
        (Flow::idle(fresh_keys(&cx.view)), FlowFx::<Flow>::none())
    }

    fn onward(&self, view: &View<'_>) -> Onward<Refusal> {
        match self.onward_press(view) {
            None => Onward::Hidden,
            Some(p) => Onward::of(self.refuses(&Own::Press(p), view)),
        }
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<Flow>, Refusal> {
        let Some(p) = self.onward_press(&cx.view) else {
            return Ok(FlowFx::<Flow>::none());
        };
        if let Some(why) = self.refuses(&Own::Press(p.clone()), &cx.view) {
            return Err(why);
        }
        Ok(press(self, p, cx))
    }

    /// The card before: the later cards are dropped, as a press on its row always did. Back from
    /// the flow's first card (the Seed card, or Check a multisig setup's Setup card) leaves.
    fn back(&mut self) -> Back {
        // Over a codex32 string's correction Back is Check the boxes: the string is back as typed.
        if self.open == step::SEED && self.correction.is_open() {
            self.correction.press(Fix::CheckBoxes);
            return Back::Stepped;
        }
        let order = self.order();
        let at = self.place(self.open_card()).unwrap_or(0);
        let Some(&before) = at.checked_sub(1).and_then(|n| order.get(n)) else {
            return Back::Leave;
        };
        if before == step::SEED && self.shares {
            // The shares waiting stay in, for Continue to take them on again.
            reset_cards(self, step::PASSPHRASE, true);
            self.shares = false;
            self.typing = true;
            self.open = step::SEED;
        } else if self.for_check {
            check_step_to(self, before);
        } else {
            step_to(self, before);
        }
        Back::Stepped
    }

    /// A row of Your choices: an earlier card goes back to it, dropping the later cards; a later
    /// answered card is shown. A card not reached is left as it was.
    fn open(&mut self, s: Step) -> bool {
        let k = s.number();
        if self.place(k).is_none() {
            return true;
        }
        if self.for_check {
            check_step_to(self, k);
            return true;
        }
        if k < self.open {
            step_to(self, k);
            true
        } else if self.answered(k) {
            open_card(self, k);
            true
        } else {
            false
        }
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<Flow> {
        match m {
            Own::Begin { for_check } => begin(self, for_check, cx),
            Own::File(id) => {
                let ticket = self.filing.begin();
                FlowFx::<Flow>::none().change(ReadFile(id), ticket, |ticket, done| {
                    FlowMsg::Own(Own::FileRead {
                        ticket,
                        got: done.ok(),
                    })
                })
            }
            Own::FileRead { ticket, got } => {
                if !self.filing.take(ticket) {
                    return FlowFx::<Flow>::none();
                }
                match got {
                    Some(bytes) => file_read(self, bytes.expose(), cx),
                    None => FlowFx::<Flow>::none(),
                }
            }
            Own::OpenFile { words } => open_file(self, words, cx),
            Own::Scanned(text) => scanned(self, &text, cx),
            Own::ScannedCode(code) => {
                // Only a seed is read from bytes; the setup's and the compare's scans take text.
                if takes_seed_scan(self) {
                    return seed_read(self, code.expose(), cx);
                }
                FlowFx::<Flow>::none()
            }
            // The card that asked takes it: one left meanwhile does not.
            Own::Opened(words) => {
                if self.begun && self.open == step::SEED {
                    take_words(self, words.as_str());
                }
                FlowFx::<Flow>::none()
            }
            Own::OpenedPart(part) => {
                if self.begun && self.open == step::SEED {
                    return seed_read(self, part.as_str().as_bytes(), cx);
                }
                FlowFx::<Flow>::none()
            }
            Own::Key(field, key) => typed(self, field, key, cx),
            Own::TypeWords => type_words(self),
            Own::Press(p) => press(self, p, cx),
            Own::Kept { ticket, done } => kept(self, ticket, done, cx),
            Own::Compared { ticket, done } => compare::compared(self, ticket, done, cx),
            Own::CompareTaken(ticket, done) => compare::taken(self, ticket, done, cx),
            Own::SetupTaken(ticket, done) => crate::setup_pick::taken(self, ticket, done, cx),
            Own::WalletAdded { ticket, done } => wallet_added(self, ticket, done, cx),
            Own::WalletConfirmed { ticket, done } => wallet_confirmed(self, ticket, done, cx),
        }
    }

    fn begins(m: &Own) -> bool {
        matches!(
            m,
            Own::Begin { .. } | Own::OpenFile { .. } | Own::FileRead { .. }
        )
    }

    fn notice(&mut self, notice: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<Flow> {
        // A stick arriving: the words typed, the shares waiting and the passphrase go, and a card
        // that waited for them goes back to the Seed card. The parts of a form still being typed
        // stay, as the words half typed do (`main`'s `stick_attached`).
        if let Notice::Facts(FactsChanged::Sticks) = notice
            && cx.view.facts.stick_in()
            && self.begun
        {
            self.words.clear();
            self.typed = false;
            if self.shares {
                self.drop_waiting();
            }
            self.adding = false;
            // The compare's field goes as typed text goes; a compare out still brings the check
            // back.
            compare::close(self);
            if self.open == step::PASSPHRASE && self.facts.is_none() {
                // A re-read card kept the key for the read: no card reaches it now.
                self.keys.check_forget();
                self.open = step::SEED;
            }
        }
        // The page was left: Suggest corrections and Check a string are of one visit, as on Add a
        // key. The strings in stay with their marks, and a string typed to add stays typed.
        if matches!(notice, Notice::Left) {
            self.correction.leave();
            self.ways.take_unreadable(false);
            if self.string_check.on() {
                self.string_check.leave();
                AtLock::at_lock(self.ways.field_mut());
            }
        }
        FlowFx::<Flow>::none()
    }

    /// The person ended the check: the words, the passphrase and the key go.
    fn discard(&mut self) {
        self.end();
    }

    fn refuses(&self, msg: &Own, view: &View<'_>) -> Option<Refusal> {
        let card = view.facts.medium;
        let stick = view.facts.stick_in();
        // The confirmation sheet is modal: while it stands only its hold and its Cancel are
        // live, so nothing under it changes the wallet it shows (F254).
        let sheet_press = matches!(msg, Own::Press(Press::Confirm | Press::Decline));
        // The sheet's keys are ticked where they stand, before the hold.
        let ticks = matches!(msg, Own::Press(Press::Tick(_)));
        let under_sheet = !sheet_press && !ticks && matches!(msg, Own::Press(_) | Own::Key(..));
        if (sheet_press && self.sheet.is_none()) || (under_sheet && self.sheet.is_some()) {
            return Some(Refusal::NotOffered);
        }
        // The Result's presses wait while the wallet is being added.
        if self.adding_wallet.live() && matches!(msg, Own::Press(_)) {
            return Some(Refusal::NotOffered);
        }
        match msg {
            // Open from a Files file.
            Own::OpenFile { .. } | Own::File(_) if stick => Some(Refusal::Stick(card)),
            Own::OpenFile { .. } | Own::File(_) => None,
            // The passphrase fields take nothing with a stick in the way, and a passphrase typed
            // is not used.
            Own::Press(Press::AddPass | Press::UseFaraday | Press::Pass(pass::Press::Box(_)))
                if stick =>
            {
                Some(Refusal::Stick(card))
            }
            // Practice's sample seed is a seed typed; Compare's sample is a public key.
            Own::Press(Press::Sample) if stick && self.open == step::SEED => {
                Some(Refusal::Stick(card))
            }
            Own::Press(Press::Sample)
                if self.open == step::SEED && !matches!(view.facts.selftest, SelfTest::Passed) =>
            {
                Some(Refusal::SelfTest)
            }
            Own::Press(Press::UsePass) if stick && !self.pass.is_empty() => {
                Some(Refusal::Stick(card))
            }
            // Enough parts are in, and no string waits for its answer.
            Own::Press(Press::Parts) if self.correction.is_open() => {
                (!self.correction_goes_on()).then_some(Refusal::NotOffered)
            }
            Own::Press(Press::Parts)
                if self.clash.is_some() || !self.parts.ready(self.ways.form()) =>
            {
                Some(Refusal::NotOffered)
            }
            Own::Press(Press::Part) if self.clash.is_some() || self.correction.is_open() => {
                Some(Refusal::NotOffered)
            }
            // A passphrase typed with a hardware keyboard is shown once before it is used.
            Own::Press(Press::UsePass) if self.pass.waits() => Some(Refusal::NotOffered),
            // Keep this key loads a key as Add a key does: after the self-test, and with no stick
            // in the way.
            Own::Press(Press::Keep) if !matches!(view.facts.selftest, SelfTest::Passed) => {
                Some(Refusal::SelfTest)
            }
            Own::Press(Press::Keep) if !view.facts.may_load_keys() => Some(Refusal::Stick(card)),
            Own::Press(_)
            | Own::Key(..)
            | Own::Begin { .. }
            | Own::TypeWords
            | Own::Scanned(_)
            | Own::ScannedCode(_)
            | Own::FileRead { .. }
            | Own::Opened(_)
            | Own::OpenedPart(_)
            | Own::Kept { .. }
            | Own::Compared { .. }
            | Own::CompareTaken(..)
            | Own::SetupTaken(..)
            | Own::WalletAdded { .. }
            | Own::WalletConfirmed { .. } => None,
        }
    }

    /// A Cancel: the words, the passphrase and the key go.
    fn cancelled(&mut self) -> Ending {
        self.end();
        Ending::Cancelled
    }
}

/// The check's store: the mode's network, and in Practice only the published samples.
fn fresh_keys(view: &View<'_>) -> Keys {
    let mut keys = Keys::on(
        view.mode.network,
        matches!(view.facts.selftest, SelfTest::Passed),
    );
    if view.mode.practice {
        match view.mode.samples {
            None => keys.set_demo(&[], &[], &[]),
            Some(samples) => {
                let handouts: Vec<faraday_keys::Handout> = samples
                    .handouts
                    .iter()
                    .map(|h| faraday_keys::Handout {
                        name: h.name,
                        words: h.words,
                        plain: faraday_bip::keys::Fingerprint(h.plain),
                        with_passphrase: faraday_bip::keys::Fingerprint(h.with_passphrase),
                    })
                    .collect();
                let public: Vec<faraday_bip::keys::Fingerprint> = samples
                    .public
                    .iter()
                    .map(|f| faraday_bip::keys::Fingerprint(*f))
                    .collect();
                keys.set_demo(&handouts, &public, samples.nodes);
            }
        }
    }
    keys
}

fn network(view: &View<'_>) -> Network {
    view.mode.network
}

/// The flow starts again, nothing held. Its tickets go on counting, so that an answer the flow
/// before asked for is never taken as the answer to an ask of this one.
fn renew(f: &mut Flow, for_check: bool, cx: &Ctx<'_>) {
    f.end();
    let keeping = f.keeping.carry();
    let comparing = f.comparing.carry();
    let filing = f.filing.carry();
    let taking = f.taking.carry();
    let setup_taking = f.setup_taking.carry();
    let adding_wallet = f.adding_wallet.carry();
    *f = Flow::new(fresh_keys(&cx.view), for_check);
    f.keeping = keeping;
    f.comparing = comparing;
    f.filing = filing;
    f.taking = taking;
    f.setup_taking = setup_taking;
    f.adding_wallet = adding_wallet;
}

/// The key is gone: the same flow starts again on its first card, as a Result whose key is gone
/// does.
pub(crate) fn restart_flow(f: &mut Flow, cx: &Ctx<'_>) {
    let for_check = f.for_check;
    renew(f, for_check, cx);
}

/// The flow opens on its first card (Check a multisig setup's Setup card, else the Seed card),
/// nothing held.
fn begin(f: &mut Flow, for_check: bool, cx: &Ctx<'_>) -> FlowFx<Flow> {
    renew(f, for_check, cx);
    let page = if for_check {
        Page::MultisigCheck
    } else {
        Page::SeedCheck
    };
    FlowFx::<Flow>::none().out(Out::Open(page))
}

/// The flow opens on the words of a Files file: a file that is not a BIP-39 seed opens it with
/// the card's line.
fn open_file(f: &mut Flow, words: Option<SecretText>, cx: &Ctx<'_>) -> FlowFx<Flow> {
    let fx = begin(f, false, cx);
    match words {
        Some(w) => take_words(f, w.as_str()),
        None => f.problem = Some(Problem::NotSeed),
    }
    fx
}

/// Costs what [`seed_read`] costs. The flow opens on the bytes of a Files file, taken as the Seed
/// card's scanner takes them (`main`'s `open_on_file`): a share on its form, seed words without
/// their notes and places, and a file that is neither with the card's line.
fn file_read(f: &mut Flow, bytes: &[u8], cx: &Ctx<'_>) -> FlowFx<Flow> {
    let fx = begin(f, false, cx);
    let text = core::str::from_utf8(bytes).unwrap_or_default();
    if faraday_intake::part_of(text).is_some() {
        return fx.and(seed_read(f, text.trim().as_bytes(), cx));
    }
    let words = SecretText::of(&faraday_intake::file_words(text));
    fx.and(seed_read(f, words.as_str().as_bytes(), cx))
}

/// Drops the cards from `from` on. The key is forgotten when `forget` and the Passphrase card or
/// the Seed card is dropped.
fn reset_cards(f: &mut Flow, from: u8, forget: bool) {
    if from <= step::PASSPHRASE && forget {
        f.keys.check_forget();
    }
    if from == step::SETUP {
        f.setup = None;
        f.setup_scan = false;
        f.checking = false;
        f.seed_answer = None;
        f.adding_wallet.forget();
        f.sheet = None;
        f.setup_taking.forget();
        f.setup_name = None;
    }
    // A scan asked on the Seed card ends with any card dropped, so its late answer is not taken
    // when the card opens again.
    f.scanning = false;
    if from <= step::SEED {
        *f.ways.grid_mut() = grid::State::new();
        f.words.clear();
        f.typed = false;
        f.typing = false;
        f.drop_waiting();
    }
    if from <= step::PASSPHRASE {
        f.facts = None;
        f.adding = false;
        AtLock::at_lock(&mut f.pass);
    }
    if from <= step::ACCOUNT {
        f.picked = None;
        f.account = None;
        f.path_open = false;
        f.path_focus = false;
        f.made = None;
        f.code = None;
        compare::close(f);
    }
    f.keeping.forget();
    f.problem = None;
}

/// The words are taken: the Passphrase card opens.
fn take_words(f: &mut Flow, text: &str) {
    *f.ways.grid_mut() = grid::State::new();
    f.drop_waiting();
    reset_cards(f, step::PASSPHRASE, true);
    f.words = SecretText::of(text);
    f.typed = true;
    f.typing = false;
    f.problem = None;
    f.open = step::PASSPHRASE;
}

/// The words of the grid, as the text the key store reads.
fn joined(lang: faraday_bip::bip39::Language, indices: &[u16]) -> SecretText {
    let mut words = SecretText::new();
    for (k, i) in indices.iter().enumerate() {
        if k > 0 {
            words.push(' ');
        }
        words.push_str(lang.word(*i));
    }
    words
}

/// The words typed are checked on their list and for the BIP-39 checksum, then taken.
fn words(f: &mut Flow) {
    let lang = f.language();
    let idx = match f.ways.grid_mut().take_indices() {
        Ok(idx) => idx,
        Err(fault) => {
            f.problem = Some(Problem::from(fault));
            return;
        }
    };
    if let Err(e) = faraday_keys::words::from_indices(lang, idx.as_slice()) {
        f.problem = Some(Problem::Mnemonic(e));
        return;
    }
    let text = joined(lang, idx.as_slice());
    take_words(f, text.as_str());
}

/// The key the words and the passphrase make becomes the one the check holds; the Account card
/// opens. Costs what `Keys::check_read` costs.
fn read(f: &mut Flow, with: bool, cx: &Ctx<'_>) {
    if with && !f.pass.ready() {
        return;
    }
    if !f.typed && !f.shares {
        return;
    }
    let passphrase = if with {
        f.pass.job_copy()
    } else {
        SecretText::new()
    };
    tell(f, cx);
    let got = if f.shares {
        let seed = faraday_keys::operations::slip39_seed(
            cx.compute,
            f.parts.slip39(),
            passphrase.as_str().as_bytes(),
        );
        match seed {
            Ok(seed) => f.keys.check_read_seed(cx.compute, &seed),
            // The shares stay in: one more may be what they lack.
            Err(e) => {
                f.problem = Some(Problem::Shares(e));
                return;
            }
        }
    } else if f.words.is_empty() {
        f.keys.check_reread(cx.compute, passphrase.as_str())
    } else {
        f.keys
            .check_read(cx.compute, f.words.as_str(), passphrase.as_str())
    };
    match got {
        Ok(facts) => {
            // Words are taken again through the check; shares are gone once they are read.
            f.typed &= !f.shares;
            key_read(f, facts, !passphrase.is_empty(), None, cx);
        }
        // What was typed stays, for the person to correct or try again.
        Err(e) => f.problem = Some(Problem::Keys(e)),
    }
}

/// The check's store is told what stands now: a stick in the way, the self-test.
fn tell(f: &mut Flow, cx: &Ctx<'_>) {
    f.keys
        .set_stick_attached(faraday_kernel::medium::stick_in_the_way(cx.view.facts));
    f.keys
        .set_self_test_passed(matches!(cx.view.facts.selftest, SelfTest::Passed));
}

/// The check holds a key just read: what it was read from goes, and the Account card opens (or
/// Check a seed against it is answered).
fn key_read(
    f: &mut Flow,
    facts: faraday_keys::CheckFacts,
    with_pass: bool,
    mark: Option<Mark>,
    cx: &Ctx<'_>,
) {
    reset_cards(f, step::ACCOUNT, false);
    f.facts = Some(Facts {
        fingerprint: facts.fingerprint,
        with_pass,
        words: facts.words,
        loaded: None,
        mark,
    });
    f.words.clear();
    f.drop_waiting();
    f.typing = false;
    f.adding = false;
    AtLock::at_lock(&mut f.pass);
    f.problem = None;
    f.open = step::ACCOUNT;
    if f.for_check {
        answer_seed(f, cx);
    }
}

/// A row of the forms the Seed card takes: its parts are typed there.
fn form_pick(f: &mut Flow, form: Form) {
    f.drop_waiting();
    f.ways.choose_form(form);
    f.ways.put_away_other_forms();
    f.typing = true;
    f.scanning = false;
    f.problem = None;
}

/// Costs at most a checksum and a hash, and what [`parts_done`] costs for the codex32 string that
/// completes its set. The line typed goes in as one more part.
fn add_part(f: &mut Flow, cx: &Ctx<'_>) {
    if f.clash.is_some() {
        return;
    }
    if f.ways.form() == Form::Codex32 {
        let line = f.ways.field().secret().trim();
        if faraday_intake::codex32::share(line).is_err()
            && f.correction
                .offer(cx.compute, line, f.parts.codex32().first())
                == Offered::Shown
        {
            f.problem = None;
            return;
        }
        if f.string_check.on() {
            return checked(f, None, cx);
        }
    }
    let took = f.parts.take(f.ways.form(), f.ways.field().secret(), cx);
    settle(f, took, None, cx);
}

/// **Check it** (`docs/CODEX32.md` §8.3): what the line's string is, and its worksheet. The string
/// stays in the line; nothing goes among the strings in. Costs a checksum worksheet of one string
/// and a parse of each codex32 string the open vaults keep.
fn checked(f: &mut Flow, mark: Option<Mark>, cx: &Ctx<'_>) {
    let line = f.ways.field().secret();
    let sheet = faraday_keys::StringCheck::of(cx.compute, line.trim());
    let set = f.parts.codex32();
    let done = f.string_check.check(line, set, mark, sheet, cx);
    f.problem = done.err().map(Problem::Part);
}

/// What a press or a key did to the correction: a string the person confirmed goes in as one typed,
/// or is checked. What it carries is said under it; no key of the session is made here.
fn corrected(f: &mut Flow, out: Outcome, cx: &Ctx<'_>) {
    let Outcome::Take(taken) = out else {
        return;
    };
    let mark = Some(taken.mark());
    if f.string_check.on() {
        let line = ways::Msg::Field(faraday_text_field::Msg::Fill(SecretText::of(taken.text())));
        let _ = ways::update(&mut f.ways, line, cx);
        return checked(f, mark, cx);
    }
    let took = f.parts.take(Form::Codex32, taken.text(), cx);
    settle(f, took, mark, cx);
}

/// Costs what [`parts_done`] costs where the part completes a codex32 set. One more part went in or
/// did not, `mark` where a codex32 string came by a correction.
fn settle(f: &mut Flow, took: Result<Took, PartProblem>, mark: Option<Mark>, cx: &Ctx<'_>) {
    f.problem = None;
    match took {
        Ok(took) => {
            AtLock::at_lock(f.ways.field_mut());
            if let (Took::In | Took::Whole, Some(mark), Some(string)) =
                (&took, mark, f.parts.codex32().last())
            {
                f.correction.note(string, mark);
            }
            match took {
                Took::Whole => parts_done(f, cx),
                Took::Clash(clash) => f.clash = Some(clash.marked(mark)),
                Took::In | Took::Already => {}
            }
        }
        Err(why) => f.problem = Some(Problem::Part(why)),
    }
}

/// Costs a recovery of the strings and what `Keys::check_read_seed` costs. The parts typed are
/// enough (`main`'s `form_done`): Seed XOR's make the words, which go on as typed words; a codex32
/// set's strings, with those the open vaults keep where fewer than k are typed, make the key the
/// check holds, with no words and no passphrase; SLIP-39's shares wait for the passphrase.
fn parts_done(f: &mut Flow, cx: &Ctx<'_>) {
    let form = f.ways.form();
    if !f.takes_parts() || !f.parts.ready(form) {
        return;
    }
    f.problem = None;
    match form {
        Form::Xor => match f.parts.xor_words() {
            Ok(m) => {
                let words = joined(faraday_bip::bip39::Language::English, m.indices());
                take_words(f, words.as_str());
            }
            Err(why) => f.problem = Some(Problem::Part(why)),
        },
        Form::Codex32 => {
            tell(f, cx);
            let typed = f.parts.codex32();
            let seed = match cx
                .view
                .vaults
                .open()
                .codex32_seed_with_typed(cx.compute, typed)
            {
                Some(found) => found.map_err(Problem::Keys),
                None => faraday_keys::operations::codex32_seed(typed).map_err(Problem::Strings),
            };
            match seed {
                Ok(seed) => match f.keys.check_read_codex32_set(cx.compute, &seed, typed) {
                    Ok(facts) => {
                        f.typed = false;
                        let mark = f.correction.key_mark();
                        key_read(f, facts, false, mark, cx);
                    }
                    Err(e) => f.problem = Some(Problem::Keys(e)),
                },
                // The strings stay in: they make no seed as they are.
                Err(why) => f.problem = Some(why),
            }
        }
        Form::Slip39 => {
            f.shares = true;
            f.typing = false;
            f.open = step::PASSPHRASE;
        }
        Form::Words | Form::Krux | Form::Xprv | Form::HexSeed | Form::Electrum => {}
    }
}

/// Costs what [`multisig_check::seed_given`] costs. Check a seed against it's answer: the seed
/// the check holds against the setup, worked out once; then the seed is dropped, its public facts
/// kept for its rows, and the Result opens with the answer.
fn answer_seed(f: &mut Flow, cx: &Ctx<'_>) {
    let answer = f
        .setup
        .as_ref()
        .and_then(|s| multisig_check::seed_given(cx.compute, &f.keys, &s.policy));
    f.keys.check_forget();
    f.words.clear();
    f.typed = false;
    f.typing = false;
    f.checking = false;
    f.seed_answer = Some(answer.unwrap_or(multisig_check::SeedAnswer::Not(false)));
    f.open = step::RESULT;
}

/// Whether the Seed card waits for the scan just answered, which it takes once. A scan asked there
/// and answered after the card was left, by the words or the parts typed since, is dropped: it
/// would put its seed in place of the one the later cards read.
fn takes_seed_scan(f: &mut Flow) -> bool {
    f.begun && f.open == step::SEED && core::mem::take(&mut f.scanning)
}

/// What a scanner read, for the one that asked: the compare, the Setup card or the Seed card. An
/// answer nothing waits for (after a Back, a stop or a lock) is dropped.
fn scanned(f: &mut Flow, text: &SecretText, cx: &Ctx<'_>) -> FlowFx<Flow> {
    // The compare's scan: the text read is the value compared.
    if compare::waits_scan(f) {
        return compare::scanned(f, text.as_str(), cx);
    }
    // The Setup card's scan: the text read is the setup.
    if f.begun && f.open == step::SETUP && core::mem::take(&mut f.setup_scan) {
        setup_text(f, text.as_str(), multisig_check::scanned(), cx);
    } else if takes_seed_scan(f) {
        return seed_read(f, text.as_str().as_bytes(), cx);
    }
    FlowFx::<Flow>::none()
}

/// Costs a mnemonic's checksum, or what [`take_part`] costs. The code the Seed card's scanner
/// read: a codex32 string or a SLIP-39 share goes to its form; a seed (its words, a SeedQR or a
/// CompactSeedQR) is a part on the Seed XOR form, and elsewhere goes on as typed words do, to the
/// Passphrase card, which asks how it loads.
fn seed_read(f: &mut Flow, code: &[u8], cx: &Ctx<'_>) -> FlowFx<Flow> {
    let text = core::str::from_utf8(code).unwrap_or_default();
    if is_codex32(text) {
        take_part(f, Form::Codex32, text, cx);
    } else if faraday_intake::slip39_share(text).is_ok() {
        take_part(f, Form::Slip39, text, cx);
    } else if let Some(words) = faraday_intake::seed_in_code(cx.compute, code) {
        if f.takes_parts() && f.ways.form() == Form::Xor {
            take_part(f, Form::Xor, words.as_str(), cx);
        } else {
            take_words(f, words.as_str());
        }
    } else if faraday_intake::is_krux(code) {
        // A Krux code: its sheet asks the passphrase, and the seed comes back as words.
        let code = faraday_kernel::KruxFrom::Code(faraday_port::bytes::Bytes::new(code.to_vec()));
        return FlowFx::<Flow>::none().out(Out::Krux(code));
    } else {
        f.problem = Some(Problem::NotSeed);
    }
    FlowFx::<Flow>::none()
}

/// Costs what [`add_part`] costs. A share or a string a scanner read goes in as if typed on its
/// form, beside those in already (`main`'s `take_part`); one refused leaves its line empty.
fn take_part(f: &mut Flow, form: Form, text: &str, cx: &Ctx<'_>) {
    if f.shares {
        f.drop_waiting();
    }
    if !f.takes_parts() || f.ways.form() != form {
        form_pick(f, form);
    }
    let line = SecretText::of(text.trim());
    let _ = ways::update(
        &mut f.ways,
        ways::Msg::Field(faraday_text_field::Msg::Fill(line)),
        cx,
    );
    f.string_check.forget();
    // What was proposed was for the line that stood there.
    f.correction.close();
    add_part(f, cx);
    // A string checked stays in the line, and so does one whose correction is shown.
    if !f.correction.is_open() && !f.string_check.on() {
        AtLock::at_lock(f.ways.field_mut());
    }
}

/// Whether a scanned text is a codex32 string (BIP 93's `ms1` prefix, in either case) rather than
/// seed words.
fn is_codex32(text: &str) -> bool {
    text.trim()
        .get(..3)
        .is_some_and(|p| p.eq_ignore_ascii_case("ms1"))
}

/// The Result at `path`: costs a derivation, an xpub and two addresses.
fn work(f: &mut Flow, path: &str, asked: ScriptType, cx: &Ctx<'_>) -> bool {
    if f.facts.is_none() {
        return false;
    }
    let keys = cx.view.session.keys();
    let seed = match f.facts.filter(|x| x.loaded.is_some()) {
        Some(x) => match keys.position(x.fingerprint) {
            Some(i) => made::Seed::Loaded(keys, i),
            None => return false,
        },
        None => made::Seed::Held(&f.keys),
    };
    match made::make(cx.compute, seed, path, asked, network(&cx.view)) {
        Ok(m) => {
            let name = match f.account {
                Some(a) => a.name(),
                None => m.script,
            };
            f.picked = Some((faraday_text::Text::of(name), m.path.clone()));
            f.made = Some(m);
            f.path_open = false;
            f.path_focus = false;
            f.problem = None;
            f.open = step::RESULT;
            true
        }
        Err(Refused::Path(e)) => {
            f.problem = Some(Problem::Path(e));
            true
        }
        // The key is gone, or the path is longer than any wallet's: the flow starts again.
        Err(Refused::Key) => false,
    }
}

/// A key loaded here is the seed, as it is loaded: its words and passphrase stay the session's, so
/// Passphrase is skipped and nothing of it is copied here (`main`'s `loaded`).
fn loaded(f: &mut Flow, id: KeyId, cx: &Ctx<'_>) {
    let keys = cx.view.session.keys();
    let Some(info) = cx
        .view
        .session
        .key(id)
        .and_then(|k| keys.position(k.fingerprint))
        .and_then(|i| keys.info(i))
    else {
        return;
    };
    let facts = Facts {
        fingerprint: info.fingerprint,
        with_pass: info.has_passphrase,
        words: info.word_count.map(usize::from),
        loaded: Some(id),
        mark: cx.view.session.key_mark(info.fingerprint),
    };
    reset_cards(f, step::SEED, true);
    f.facts = Some(facts);
    f.open = step::ACCOUNT;
}

fn pick(f: &mut Flow, a: Account, cx: &Ctx<'_>) -> bool {
    let path = a.path(coin(network(&cx.view)));
    f.account = Some(a);
    work(f, &path, ScriptType::NativeSegwit, cx)
}

fn use_path(f: &mut Flow, cx: &Ctx<'_>) -> bool {
    let (typed, script, picked) = (f.path.clone(), f.script, f.account);
    f.account = None;
    let kept = work(f, &typed, script, cx);
    if f.problem.is_some() && f.account.is_none() {
        f.account = picked;
    }
    kept
}

/// Goes to card `k` from its header: a card later than the open one is dropped from it on.
fn step_to(f: &mut Flow, k: u8) {
    if f.open == k || !f.reaches(k) {
        return;
    }
    if k == step::RESULT {
        f.open = k;
        return;
    }
    let from = if k == step::PASSPHRASE && !f.typed && !f.shares {
        step::SEED
    } else {
        k
    };
    // The Passphrase card with the words gone to the key: the key stays, to be read again.
    let reread = from == step::PASSPHRASE && f.typed && f.words.is_empty();
    reset_cards(f, from, !reread);
    f.open = from;
}

/// Check a multisig setup's way to card `k`, from a row of Your choices or Back: the Setup card
/// drops everything after it; the Result drops a seed check under way and its answer; the Seed
/// and Passphrase questions start Check a seed against it again, the seed and its answer dropped.
fn check_step_to(f: &mut Flow, k: u8) {
    if f.open == k || !f.reaches(k) {
        return;
    }
    match k {
        step::SETUP => {
            reset_cards(f, step::SETUP, true);
            f.open = step::SETUP;
        }
        step::SEED | step::PASSPHRASE => start_check(f),
        _ => {
            reset_cards(f, step::SEED, true);
            f.checking = false;
            f.seed_answer = None;
            f.open = step::RESULT;
        }
    }
}

/// Check a seed against it: the Seed question opens after the Result, nothing of a seed before
/// kept.
fn start_check(f: &mut Flow) {
    if f.setup.is_none() {
        return;
    }
    reset_cards(f, step::SEED, true);
    f.seed_answer = None;
    f.checking = true;
    f.open = step::SEED;
}

/// The session's answer to Add this wallet: added (the Result reads it from the session), held
/// back for its confirmation sheet, whose rows are worked out once here, or refused with its line.
/// An answer that is not the live one is dropped.
fn wallet_added(
    f: &mut Flow,
    ticket: Ticket,
    done: Result<faraday_kernel::WalletId, Box<faraday_kernel::session::AddRefusal>>,
    cx: &Ctx<'_>,
) -> FlowFx<Flow> {
    use faraday_kernel::session::AddRefusal;
    if !f.begun || !f.adding_wallet.take(ticket) {
        return FlowFx::<Flow>::none();
    }
    match done.map_err(|b| *b) {
        Ok(id) => {
            f.problem = None;
            return added(f, id, cx);
        }
        Err(AddRefusal::Unconfirmed(confirm)) => {
            f.problem = None;
            let given = f.setup.as_ref().and_then(|s| s.given.clone());
            f.sheet =
                Some(faraday_present::confirm::WalletConfirm::of(cx, confirm).with_given(given));
        }
        Err(AddRefusal::Refused(why)) => f.problem = Some(Problem::Keys(why)),
    }
    FlowFx::<Flow>::none()
}

/// The session's answer to the sheet's hold: added, or refused with its line.
fn wallet_confirmed(
    f: &mut Flow,
    ticket: Ticket,
    done: Result<faraday_kernel::WalletId, faraday_keys::Refusal>,
    cx: &Ctx<'_>,
) -> FlowFx<Flow> {
    if !f.begun || !f.adding_wallet.take(ticket) {
        return FlowFx::<Flow>::none();
    }
    match done {
        Ok(id) => {
            f.problem = None;
            added(f, id, cx)
        }
        Err(why) => {
            f.problem = Some(Problem::Keys(why));
            FlowFx::<Flow>::none()
        }
    }
}

/// The code of what the Result shows (`main`'s `show_code`): the xpub as spelled, or the first
/// receive address, in one code at medium error correction up to version 25.
fn code(f: &mut Flow, which: u8, cx: &Ctx<'_>) {
    let Some(m) = &f.made else {
        return;
    };
    let text = if which == 0 {
        match (&m.spelled, f.plain) {
            (Some(sp), false) => sp,
            _ => &m.plain,
        }
    } else {
        match &m.receive {
            Some(r) => r,
            None => return,
        }
    };
    f.code = faraday_codec::qr::encode_bounded(
        cx.compute,
        faraday_codec::qr::Payload::Bytes(text.as_str().as_bytes()),
        faraday_codec::qr::Ecc::Medium,
        25,
    )
    .ok()
    .map(|c| (which, c));
}

fn open_card(f: &mut Flow, k: u8) {
    f.open = if k == step::PASSPHRASE && !f.typed && !f.shares {
        step::SEED
    } else {
        k
    };
}

/// The words typed on the Seed card: the word grid opens, as the words way opens it. The Setup
/// card types no words: a scan of it that ends so ends with nothing taken.
fn type_words(f: &mut Flow) -> FlowFx<Flow> {
    if let Some(c) = f.compare.as_mut().filter(|c| c.scan) {
        c.scan = false;
    } else if f.begun && f.open == step::SETUP {
        f.setup_scan = false;
    } else if f.begun {
        f.drop_waiting();
        f.ways.choose_form(Form::Words);
        f.ways.put_away_other_forms();
        f.typing = true;
        f.scanning = false;
        f.problem = None;
    }
    FlowFx::<Flow>::none()
}

fn press(f: &mut Flow, press: Press, cx: &Ctx<'_>) -> FlowFx<Flow> {
    if !f.begun {
        return FlowFx::<Flow>::none();
    }
    let mut restart = false;
    // While a compare is out the check is in the session: nothing that drops or keeps the Result
    // goes, nor another compare, scan or file.
    if compare::out(f)
        && matches!(
            press,
            Press::Pick(_)
                | Press::UsePath
                | Press::Another
                | Press::AnotherSeed
                | Press::Keep
                | Press::Compare
                | Press::CompareGo
                | Press::CompareScan
                | Press::CompareFiles
                | Press::CompareFile(_)
        )
    {
        return FlowFx::<Flow>::none();
    }
    match press {
        Press::Ways(p) => match p {
            ways::Press::Grid(g) => {
                let _ = ways::update(&mut f.ways, ways::Msg::Press(ways::Press::Grid(g)), cx);
            }
            // The words: the word grid opens.
            ways::Press::Form(code) if code == Form::Words.code() => {
                let _ = type_words(f);
            }
            // The Setup card's Scan reads a wallet's setup: its answer is taken once.
            ways::Press::Scan if f.open == step::SETUP => {
                f.setup_scan = true;
                f.problem = None;
                return FlowFx::<Flow>::none().out(Out::Scan(ScanFor::MultisigSetup));
            }
            // A SeedQR is read by the scanner: its answer is taken once.
            ways::Press::Scan => {
                f.scanning = true;
                f.problem = None;
                return FlowFx::<Flow>::none().out(Out::Scan(ScanFor::Key));
            }
            // A form typed one part at a time, where the Seed card takes it.
            ways::Press::Form(code) if f.open == step::SEED => {
                if let Some(form) =
                    Form::from_code(code).filter(|x| *x == Form::Krux || ways::Parts::takes(*x))
                {
                    form_pick(f, form);
                }
            }
            ways::Press::OtherForms | ways::Press::Field(_) => {
                let _ = ways::update(&mut f.ways, ways::Msg::Press(p), cx);
            }
            ways::Press::Form(_)
            | ways::Press::SeedQr
            | ways::Press::AddAKey
            | ways::Press::Aezeed => {}
        },
        Press::KruxScan => {
            if f.reads_krux() {
                return FlowFx::<Flow>::none().out(Out::Krux(faraday_kernel::KruxFrom::Scan));
            }
        }
        Press::KruxFile(id) => {
            if f.reads_krux() {
                let file = faraday_kernel::KruxFrom::File(id);
                return FlowFx::<Flow>::none().out(Out::Krux(file));
            }
        }
        Press::Candidate(n) => {
            if f.types_words() && f.open == step::SEED {
                // What was refused is not said of the words as they are now.
                f.problem = None;
                let _ = grid::update(f.ways.grid_mut(), grid::Msg::Pick(n), cx);
            }
        }
        Press::WordsAt(to) => {
            if f.types_words() && f.open == step::SEED {
                let _ = grid::update(f.ways.grid_mut(), grid::Msg::Place(to), cx);
            }
        }
        Press::Loaded(id) => loaded(f, id, cx),
        Press::Words => words(f),
        Press::Part if f.takes_parts() => add_part(f, cx),
        // Over a correction Continue is the keyboard's Enter: a step on in it.
        Press::Parts if f.correction.is_open() => {
            let out = f.correction.key(Key::Enter);
            corrected(f, out, cx);
        }
        Press::Parts => parts_done(f, cx),
        Press::KeepString => f.clash = None,
        Press::Correct(p) if f.takes_strings() => {
            f.problem = None;
            let out = f.correction.press(p);
            f.ways.take_unreadable(f.correction.on());
            corrected(f, out, cx);
        }
        Press::Check(p) if f.takes_strings() => {
            f.string_check.press(p);
            if p == ways::check::Press::Toggle {
                // The string checked is dropped on leaving, and so is one typed to add on going
                // to check.
                f.correction.close();
                AtLock::at_lock(f.ways.field_mut());
                f.problem = None;
            }
        }
        Press::Correct(_) | Press::Check(_) | Press::Retype => {}
        Press::ReplaceString => {
            if let Some(clash) = f.clash.as_ref()
                && let Some(mark) = clash.mark()
            {
                f.correction.note(clash.string(), mark);
            }
            if let Some(clash) = f.clash.take()
                && f.parts.put_in_place(clash, cx)
            {
                parts_done(f, cx);
            }
        }
        Press::Part => {}
        Press::NoPass => read(f, false, cx),
        Press::AddPass => f.adding = true,
        Press::Pass(p) => {
            let _ = pass::update(&mut f.pass, pass::Msg::Press(p), cx);
            f.path_focus = false;
        }
        // The field owns it: only in Practice, and only into what is empty.
        Press::UseFaraday => {
            if f.adding {
                let _ = pass::update(&mut f.pass, pass::Msg::UseFaraday, cx);
            }
        }
        Press::UsePass => {
            if f.pass.waits() {
                return FlowFx::<Flow>::none();
            }
            read(f, true, cx);
        }
        Press::Pick(a) => restart = !pick(f, a, cx),
        Press::Other => {
            f.path_open = true;
            f.path_focus = true;
            f.problem = None;
        }
        Press::PathField => f.path_focus = true,
        // The grid is focused by its own caret; the press has nothing more to do.
        Press::WordsField => {}
        Press::Key(field, t) => return typed(f, field, t, cx),
        Press::Script(i) => {
            if let Some(&t) = ScriptType::ALL.get(usize::from(i)) {
                f.script = t;
            }
        }
        Press::UsePath => restart = !use_path(f, cx),
        Press::Spelling(plain) => {
            f.plain = plain;
            f.code = None;
        }
        Press::Qr(which) => code(f, which, cx),
        Press::Another => {
            reset_cards(f, step::ACCOUNT, false);
            open_card(f, step::ACCOUNT);
        }
        Press::AnotherSeed => {
            reset_cards(f, step::SEED, true);
            open_card(f, step::SEED);
        }
        // The check leaves the flow's store in whole and goes to the session; the card stays as it
        // is until the answer comes.
        Press::Keep => {
            if f.made.is_none() || f.keeping.live() {
                return FlowFx::<Flow>::none();
            }
            let Some(taken) = f.keys.check_take() else {
                return FlowFx::<Flow>::none();
            };
            let ticket = f.keeping.begin();
            let mark = f.mark();
            let keep = KeepCheck { taken, mark };
            return FlowFx::<Flow>::none().change(keep, ticket, |ticket, done| {
                FlowMsg::Own(Own::Kept { ticket, done })
            });
        }
        Press::Compare => compare::toggle(f),
        Press::CompareGo => return compare::send(f, cx),
        Press::CompareScan => return compare::scan(f),
        Press::CompareFiles => compare::files(f),
        Press::CompareFile(id) => return compare::take_file(f, id, cx),
        Press::CompareField(p) => compare::placed(f, p, cx),
        Press::Done => {
            f.end();
            return FlowFx::<Flow>::none().out(Out::Leave(Ending::Finished));
        }
        Press::CheckSeed => start_check(f),
        Press::AnotherSetup => {
            if f.for_check {
                reset_cards(f, step::SETUP, true);
                f.open = step::SETUP;
            }
        }
        Press::Add => return add_wallet(f, cx),
        Press::OpenWallet => {
            if let Some(id) = f.loaded(&cx.view).map(|w| w.id) {
                f.end();
                return FlowFx::<Flow>::none().out(Out::OpenWallet(id));
            }
        }
        Press::Confirm => {
            let Some(sheet) = f.sheet.take() else {
                return FlowFx::<Flow>::none();
            };
            let ticket = f.adding_wallet.begin();
            return FlowFx::<Flow>::none().change(
                faraday_kernel::session::ConfirmWallet(sheet.into_confirm()),
                ticket,
                |ticket, done| FlowMsg::Own(Own::WalletConfirmed { ticket, done }),
            );
        }
        Press::Decline => f.sheet = None,
        Press::SetupFile(id) if f.for_check && f.open == step::SETUP => {
            return crate::setup_pick::take_file(f, id, cx);
        }
        Press::SetupWallet(id) if f.for_check && f.open == step::SETUP => {
            crate::setup_pick::take_wallet(f, id, cx);
        }
        Press::SetupFiles if f.for_check => return FlowFx::<Flow>::none().out(Out::Files),
        Press::SetupStick if f.for_check => return FlowFx::<Flow>::none().out(Out::Stick),
        Press::SetupFile(_) | Press::SetupWallet(_) | Press::SetupFiles | Press::SetupStick => {}
        Press::Tick(i) => return tick(f, usize::from(i), cx),
        Press::FirstCode => {
            let first = f.setup.as_ref().and_then(|s| s.worked.first.clone());
            if f.open == step::RESULT
                && let Some(first) = first
            {
                return FlowFx::<Flow>::none()
                    .out(Out::Code(faraday_kernel::CodeOf::Address, first));
            }
        }
        // Practice's Use a sample: the sample setups come into the Inbox and stand in the pick.
        Press::Sample if f.for_check && f.open == step::SETUP => {
            return FlowFx::<Flow>::none()
                .out(Out::Sample(faraday_kernel::SampleAsk::MultisigSetup));
        }
        // Practice's sample seed on the Seed card, its words taken as typed (`main`'s
        // `put_sample_words`).
        Press::Sample if f.open == step::SEED => {
            if let Some(words) = f.sample_words(&cx.view) {
                take_words(f, words);
            }
        }
        Press::Sample => compare::put_sample(f, cx),
    }
    if restart {
        restart_flow(f, cx);
    }
    FlowFx::<Flow>::none()
}

/// The person's tick of key `i` of the setup on the Result, where it is theirs to tick: a key
/// nothing else vouches for (not loaded here, and no loaded fingerprint's). Another press unticks.
fn tick(f: &mut Flow, i: usize, cx: &Ctx<'_>) -> FlowFx<Flow> {
    let fx = FlowFx::<Flow>::none();
    if f.open != step::RESULT {
        return fx;
    }
    let loaded = f.loaded(&cx.view).map(|w| (w.id, w.policy.keys().to_vec()));
    let Some(setup) = f.setup.as_mut() else {
        return fx;
    };
    let theirs = setup
        .worked
        .rows
        .keys()
        .get(i)
        .is_some_and(|k| k.mark == faraday_present::confirm::KeyMark::Other);
    if !theirs {
        return fx;
    }
    // A setup that is a loaded wallet shows and sets that wallet's own ticks (F286 point 5): the
    // Wallets feature toggles the wallet's key that is this one, as a press on its card does.
    if let Some((wallet, keys)) = loaded {
        let key = setup
            .policy
            .keys()
            .get(i)
            .and_then(|k| keys.iter().position(|mine| mine == k))
            .and_then(|j| u8::try_from(j).ok());
        return match key {
            Some(key) => fx.out(Out::TickKey { wallet, key }),
            None => fx,
        };
    }
    if let Some(t) = setup.ticks.get_mut(i) {
        *t = !*t;
    }
    fx
}

/// How many keys of the setup nothing vouches for: not loaded here and not ticked.
fn unchecked(setup: &Setup) -> usize {
    setup
        .worked
        .rows
        .unchecked()
        .into_iter()
        .filter(|i| !setup.ticks.get(*i).copied().unwrap_or(false))
        .count()
}

/// The wallet `id` is in the session: said once, with how many of its keys are not checked, and
/// the keys the person ticked go to the wallets' key checks.
fn added(f: &Flow, id: faraday_kernel::WalletId, cx: &Ctx<'_>) -> FlowFx<Flow> {
    let fx = FlowFx::<Flow>::none();
    let (Some(setup), Some(wallet)) = (f.setup.as_ref(), cx.view.session.wallet(id)) else {
        return fx;
    };
    let fx = fx.note(Said::WalletAdded(wallet.name.clone(), unchecked(setup)));
    if setup.ticks.iter().any(|t| *t) {
        fx.out(Out::Ticked {
            wallet: id,
            from: Box::new(setup.policy.clone()),
            ticks: setup.ticks.clone(),
        })
    } else {
        fx
    }
}

/// Add this wallet: the setup's wallet goes to the session, which holds a wallet of several keys
/// back for its confirmation sheet; nothing is added until the sheet's hold.
fn add_wallet(f: &mut Flow, cx: &Ctx<'_>) -> FlowFx<Flow> {
    use faraday_kernel::session::{AddWallet, WalletSource};
    let Some(setup) = f.setup.as_ref() else {
        return FlowFx::<Flow>::none();
    };
    if f.adding_wallet.live() || f.sheet.is_some() || f.loaded(&cx.view).is_some() {
        return FlowFx::<Flow>::none();
    }
    let add = AddWallet {
        policy: setup.policy.clone(),
        name: Some(crate::setup_pick::name_of_file(setup.source.as_str())),
        source: WalletSource::Named(setup.source.clone()),
    };
    let ticket = f.adding_wallet.begin();
    FlowFx::<Flow>::none().change(add, ticket, |ticket, done| {
        FlowMsg::Own(Own::WalletAdded {
            ticket,
            done: done.map_err(Box::new),
        })
    })
}

/// The session's answer to Keep this key: kept, the flow ends as `main`'s Keep ended it; refused,
/// the refusal is drawn and the check is held again. An answer that is not the live one (after a
/// Back, a Cancel or a lock) is dropped, and the check it carries is wiped as it drops.
fn kept(f: &mut Flow, ticket: Ticket, done: Result<KeyId, NotKept>, cx: &Ctx<'_>) -> FlowFx<Flow> {
    if !f.begun || !f.keeping.take(ticket) {
        return FlowFx::<Flow>::none();
    }
    match done {
        Ok(id) => {
            let said = cx.view.session.key(id).map(|k| k.fingerprint);
            f.end();
            let fx = FlowFx::<Flow>::none();
            let fx = match said {
                Some(fp) => fx.note(Said::Added(fp)),
                None => fx,
            };
            fx.out(Out::Leave(Ending::Finished))
        }
        Err(NotKept { why, check }) => {
            if let Some(taken) = check {
                f.keys.check_return(taken);
            }
            f.problem = Some(Problem::Keys(why));
            FlowFx::<Flow>::none()
        }
    }
}

/// A key typed goes to the field it was typed in, while the open card shows that field: the word
/// grid, the passphrase pair or the path.
fn typed(f: &mut Flow, field: Field, typed: Typed, cx: &Ctx<'_>) -> FlowFx<Flow> {
    let key = typed.key;
    if !f.begun {
        return FlowFx::<Flow>::none();
    }
    match field {
        Field::Words if f.open == step::SEED && f.types_words() => {
            f.problem = None;
            let _ = grid::update(f.ways.grid_mut(), grid::Msg::Key(key, false), cx);
        }
        // What the correction shows stands in the line's place and takes its keys.
        Field::Line if f.open == step::SEED && f.takes_strings() && f.correction.is_open() => {
            let out = f.correction.key(key);
            corrected(f, out, cx);
        }
        Field::Line if f.open == step::SEED && f.takes_parts() => {
            match ways::line_key(&mut f.ways, key, cx) {
                LineKey::Part => add_part(f, cx),
                LineKey::Make if f.clash.is_none() && !f.string_check.on() => parts_done(f, cx),
                LineKey::Typed => {
                    f.problem = None;
                    f.string_check.forget();
                }
                LineKey::Make | LineKey::Nothing => {}
            }
        }
        Field::Pass if f.open == step::PASSPHRASE && f.adding => {
            let _ = pass::update(&mut f.pass, pass::Msg::Key(key, typed.by.into()), cx);
            match f.pass.last() {
                pass::Last::Enter => return press(f, Press::UsePass, cx),
                pass::Last::Typed => f.problem = None,
                pass::Last::Refused(_)
                | pass::Last::Nothing
                | pass::Last::Escape
                | pass::Last::Moved
                | pass::Last::Ignored => {}
            }
        }
        Field::Path if f.open == step::ACCOUNT && f.path_open && f.path_focus => match key {
            Key::Enter => return press(f, Press::UsePath, cx),
            Key::Escape => f.path_focus = false,
            Key::Backspace => {
                f.path.pop();
                f.problem = None;
            }
            Key::Char(ch) => {
                // A path as a wallet app writes it starts `m/`: the `m` is taken first alone.
                let takes = path::takes(ch) || (ch == 'm' && f.path.is_empty());
                if takes && f.path.len() < path::FIELD_CHARS {
                    f.path.push(ch);
                }
                f.problem = None;
            }
            _ => {}
        },
        Field::Compare if f.open == step::RESULT => return compare::typed(f, key, cx),
        _ => {}
    }
    FlowFx::<Flow>::none()
}

/// Costs what [`multisig_check::check_text`] and [`multisig_check::Worked::of`] cost. The setup
/// `text` read on the Setup card: a setup of several keys has its Result worked out once and the
/// Result opens; any other is refused with its line, and nothing of it is kept. `source` names
/// where it came from.
pub(crate) fn setup_text(f: &mut Flow, text: &str, source: Text, cx: &Ctx<'_>) {
    match multisig_check::check_text(cx.compute, text, network(&cx.view)) {
        Ok(read) => {
            reset_cards(f, step::SETUP, true);
            let worked = multisig_check::Worked::of(cx, &read, network(&cx.view));
            let given = if read.given {
                read.checksum.clone()
            } else {
                None
            };
            let ticks = vec![false; read.policy.keys().len()];
            f.setup = Some(Setup {
                policy: read.policy,
                worked,
                source,
                given,
                ticks,
            });
            f.open = step::RESULT;
        }
        Err(line) => {
            reset_cards(f, step::SETUP, true);
            f.problem = Some(Problem::Setup(line));
        }
    }
}
