//! Make a new vault's messages (`main`'s `vault/mod.rs:2604-2674`, `vault/act_create.rs`,
//! `vault/stretch.rs:240-640`), and the list's: the list opens a vault file or begins the flow.

use faraday_crypto::Zeroizing;
use faraday_crypto::work::Compute;
use faraday_dice::Pad;
use faraday_kernel::session::{
    Admit, Consent, Draw, FileKind, PublicFile, PutOutbox, RemoveFile, TakeFile,
};
use faraday_kernel::{
    Carried, Ctx, Effects, Feature, FileId, FlowFx, FlowMsg, Job, Notice, Public, Route, View,
    route,
};
use faraday_keys::job::StretchJob;
use faraday_keys::vault::SEAL_RANDOM_LEN;
use faraday_keys::{Part, Reveal};
use faraday_pass_field as pass;
use faraday_port::ask::Memory;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::Cost;
use faraday_vault::file::STEPS_KIB;

use crate::cost::{LIGHT_MIB, need_mib, new_file_len};
use crate::form::{Card, CreateForm, Focus, KeyChoice, KeySheet, Step, card, next_step};
use crate::msg::Stage;
use crate::name::{free_vault_name, label_of, vault_stem};
use crate::problem::Problem;
use crate::state::{Making, NewVault};
use crate::{CreatePress, MAKE, Msg, Out, Own, Press, State, VaultList};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// A vault is being made, one the page was left from included: a New vault press says so
    /// once (A9), with the memory and passes it is made at.
    Making(u32, u32),
}

impl Feature for VaultList {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (<NewVault as Feature>::start(carried, cx).0, Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        let flow = |state: &mut State, m: FlowMsg<Step, Own>| {
            route::<NewVault>(state, m, cx).lift(Msg::Flow, Route::Up)
        };
        match msg {
            Msg::Press(Press::Create) => flow(state, FlowMsg::Own(Own::Begin(None))),
            Msg::CreateThen(title) => flow(state, FlowMsg::Own(Own::Begin(Some(title)))),
            Msg::CreateNamed(name) => flow(state, FlowMsg::Own(Own::BeginNamed(name))),
            Msg::Press(Press::Open(file)) => {
                if state.inner().busy() {
                    return Effects::none();
                }
                let name = cx
                    .view
                    .session
                    .outbox()
                    .iter()
                    .chain(cx.view.session.inbox())
                    .find(|f| f.id == file)
                    .map(|f| f.name.clone());
                match name {
                    Some(name) => Effects::none().out(Out::Open(file, name)),
                    None => Effects::none(),
                }
            }
            Msg::Press(Press::Flow(p)) => flow(state, p.into()),
            Msg::Press(Press::Session(_) | Press::Lock(_)) => Effects::none(),
            Msg::Press(Press::SaveKey(key, fp)) => Effects::none().out(Out::SaveKey(key, fp)),
            Msg::Press(Press::SaveWallet(wallet)) => Effects::none().out(Out::SaveWallet(wallet)),
            Msg::Key(key) => flow(state, FlowMsg::Own(Own::Key(key))),
            Msg::Flow(m) => flow(state, m),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        <NewVault as Feature>::notice(state, notice, cx).lift(Msg::Flow, Route::Up)
    }

    fn refuses(state: &State, msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        match (msg, &state.inner().making) {
            (
                Msg::Press(Press::Create) | Msg::CreateThen(_) | Msg::CreateNamed(_),
                Some(making),
            ) => Some(Refusal::Making(
                making.cost.memory_kib / 1024,
                making.cost.passes,
            )),
            _ => None,
        }
    }
}

/// One of Make a new vault's own messages (the runner's `StepFlow::own`).
pub(crate) fn own(state: &mut NewVault, m: Own, cx: &Ctx<'_>) -> FlowFx<NewVault> {
    match m {
        // A make under way keeps its form: the press that opens a new one is refused (A9).
        Own::Begin(_) | Own::BeginNamed(_) if state.busy() => Effects::none(),
        Own::BeginNamed(name) => {
            let fx = own(state, Own::Begin(None), cx);
            if let Some(form) = state.create.form.as_mut() {
                form.name =
                    faraday_text_field::State::filled(faraday_text_field::Rules::public(), &name);
            }
            fx
        }
        Own::Begin(then) => {
            // Every way in opens a blank form on the first passphrase, the eye closed.
            state.create.drop_form();
            state.create.form = Some(CreateForm::starting());
            state.create.focus = Some(Focus::Phrase(0, false));
            state.failed = None;
            state.then = then;
            Effects::none().ask(Memory, false, |_, free| FlowMsg::Own(Own::Memory(free)))
        }
        Own::Press(press) => press_on(state, press, cx),
        Own::Pad(pad) => pad_pressed(state, pad),
        Own::Key(key) => typed(state, key, pass::By::Hardware, cx),
        Own::Used(i, words, bits) => used(state, i, &words, bits, cx),
        Own::Memory(free) => {
            state.free_mib = free;
            Effects::none()
        }
        Own::Checked(free) => checked(state, free, cx),
        Own::Drew(drew) => drew_for(state, drew, cx),
        Own::Made(stretched) => made(state, *stretched, cx),
        Own::Put(stage, put) => put_in(state, stage, put.ok()),
        Own::KeyRead(ticket, got) => key_read(state, ticket, got, cx),
        Own::KeyAgain(got) => key_again(state, got),
        Own::Removed => Effects::none(),
    }
}

/// A notice: at a lock that stopped, a make under way is over, whether it waits for its
/// randomness or runs (`main`'s `job_locked`): the answers given back after the stop find no
/// make. The page left is the runner's `left`.
pub(crate) fn notice(state: &mut NewVault, notice: &Notice<'_>) {
    match notice {
        Notice::LockStopped => {
            state.making = None;
            state.pending.clear();
        }
        // A page left keeps the form, its passphrase fields and a make in flight until a lock
        // (A13); the key file's read asked for is let go, so Create is pressed again.
        Notice::Left => {
            state.reading = None;
            state.held_go = None;
            state.create.key_sheet = None;
        }
        // A dialog put away is its Cancel.
        Notice::Hide => state.create.key_sheet = None,
        Notice::Shared(_) | Notice::Facts(_) => {}
    }
}

/// The person ended the flow: the form is given up, a make in flight or not (`leave_create`);
/// the make then finds no form and is dropped.
pub(crate) fn discard(state: &mut NewVault) {
    state.reading = None;
    state.held_go = None;
    state.held_make = None;
    state.then = None;
    state.create.drop_form();
    state.pending.clear();
}

fn press_on(state: &mut NewVault, press: CreatePress, cx: &Ctx<'_>) -> FlowFx<NewVault> {
    if state.busy() {
        return Effects::none();
    }
    match press {
        // The chip goes back to the item's page: the flow is left, and the item's wait ends.
        CreatePress::Then => {
            discard(state);
            return Effects::none().out(Out::Left);
        }
        CreatePress::Card(c) => {
            let free = state.free_mib;
            if let Some(form) = state.create.form.as_mut() {
                if let Some(focus) = card(form, free, c) {
                    state.create.focus = focus;
                }
                // A choice that decides its step moves on by itself (F103): a size, or a preset
                // cost; Custom's memory keeps the step for its Continue.
                let moved = match c {
                    Card::SizeRow(_) => Some(Step::Preset),
                    Card::Preset(k) if k != crate::CUSTOM => Some(Step::Cost),
                    _ => None,
                };
                if let Some(step) = moved
                    && let Some(focus) = next_step(form, step)
                {
                    state.create.focus = focus;
                }
            }
        }
        CreatePress::Name(p) => {
            if let Some(form) = state.create.form.as_mut() {
                state.create.focus = Some(Focus::Name);
                let _ = faraday_text_field::update(
                    &mut form.name,
                    faraday_text_field::Msg::Press(p),
                    cx,
                );
            }
        }
        CreatePress::NameKey(t) | CreatePress::PassKey(t) => {
            return typed(state, t.key, t.by.into(), cx);
        }
        CreatePress::Pass(i, p) => {
            if let Some(form) = state.create.form.as_mut()
                && let Some(field) = form.phrases.get_mut(i)
            {
                if let pass::Press::Box(which) = &p {
                    state.create.focus = Some(Focus::Phrase(i, *which == pass::Which::Again));
                }
                let _ = pass::update(field, pass::Msg::Press(p), cx);
            }
        }
        CreatePress::KeyAsk => {
            if state.create.form.is_some() {
                state.create.key_sheet = Some(KeySheet::Ways);
            }
        }
        CreatePress::KeyChoose => {
            if state.create.key_sheet.is_some() {
                state.create.key_sheet = Some(KeySheet::Pick);
            }
        }
        CreatePress::KeyCancel => state.create.key_sheet = None,
        CreatePress::KeyMake => {
            state.create.key_sheet = None;
            set_key(state, KeyChoice::Make);
        }
        CreatePress::KeyFile(file, name) => {
            // A key file is a file of Files that is not a vault, as `main` listed it: an Outbox
            // file, a vault or a handle the session does not hold is refused.
            let listed = cx
                .view
                .session
                .inbox()
                .iter()
                .any(|f| f.id == file && f.kind != FileKind::Vault);
            if !listed {
                return Effects::none();
            }
            state.create.key_sheet = None;
            let same = state
                .create
                .form
                .as_ref()
                .is_some_and(|f| matches!(f.key, KeyChoice::File(chosen, _) if chosen == file));
            let used = (!same).then(|| name.clone());
            set_key(
                state,
                if same {
                    KeyChoice::None
                } else {
                    KeyChoice::File(file, name)
                },
            );
            if let Some(name) = used {
                return Effects::none().out(Out::KeyFileUsed(name));
            }
        }
        CreatePress::KeyNone => set_key(state, KeyChoice::None),
        CreatePress::Dice(i) => {
            if state.create.form.is_some() {
                state.create.dice.start(i);
                state.create.focus = Some(Focus::Dice);
                return Effects::none().out(Out::Dice(i));
            }
        }
        CreatePress::Pad(pad) => return pad_pressed(state, pad),
        // A vault with a key file drawn for it is made only by the hold that saves the key file
        // without encryption: the container's Continue is not drawn for it.
        CreatePress::GoHold => {
            if state
                .create
                .form
                .as_ref()
                .is_some_and(|f| matches!(f.key, KeyChoice::Make))
            {
                // Only the press of a hold held to its end lends one.
                state.held_go = cx.hold();
                return go(state);
            }
            state.held_go = None;
        }
    }
    Effects::none()
}

fn set_key(state: &mut NewVault, key: KeyChoice) {
    state.held_go = None;
    if let Some(form) = state.create.form.as_mut() {
        form.key = key;
        form.error = None;
    }
}

/// A press on the dice entry: the entry's own, which the composite hosts. Cancel closes it here
/// too, and a press on the roller takes the keys (`main`'s `dice_entry::press`).
fn pad_pressed(state: &mut NewVault, pad: Pad) -> FlowFx<NewVault> {
    if state.busy() || !state.create.dice.is_open() {
        return Effects::none();
    }
    match pad {
        Pad::Close => dice_shut(state),
        Pad::Roller(_) => state.create.focus = Some(Focus::Dice),
        Pad::Face(_) | Pad::Key(_) | Pad::List(_) | Pad::Use | Pad::Word(..) => {}
    }
    Effects::none().out(Out::Pad(pad))
}

/// The dice entry is put away: the keys leave it.
fn dice_shut(state: &mut NewVault) {
    state.create.dice.close();
    if state.create.focus == Some(Focus::Dice) {
        state.create.focus = None;
    }
}

/// Use on the dice entry: fills an existing passphrase field with a non-empty phrase; Practice
/// puts its public passphrase in place of the rolled words, which are dropped, at 0 bits.
fn used(
    state: &mut NewVault,
    i: usize,
    words: &SecretText,
    bits: f32,
    cx: &Ctx<'_>,
) -> FlowFx<NewVault> {
    // Use puts the entry away, with words or with none.
    dice_shut(state);
    // The passphrase was taken at the press: the form takes no fill while a vault is made.
    if state.busy() {
        return Effects::none();
    }
    let public = cx.view.mode.practice;
    if let Some(form) = state.create.form.as_mut()
        && let Some(field) = form.phrases.get_mut(i)
        && !words.as_str().is_empty()
    {
        let phrase = if public {
            crate::PUBLIC_PASSPHRASE
        } else {
            words.as_str()
        };
        let _ = pass::update(field, pass::Msg::Fill(SecretText::of(phrase)), cx);
        form.fill_from_dice(i, words.as_str(), bits, public);
    }
    Effects::none()
}

/// Typing goes on to passphrase `i`'s first box, or its second (`again`): the form's focus and the
/// passphrase part's own, as a press on the box puts them, so the box is drawn focused.
fn go_to_box(state: &mut NewVault, i: usize, again: bool, cx: &Ctx<'_>) {
    state.create.focus = Some(Focus::Phrase(i, again));
    if let Some(field) = state
        .create
        .form
        .as_mut()
        .and_then(|form| form.phrases.get_mut(i))
    {
        let which = if again {
            pass::Which::Again
        } else {
            pass::Which::First
        };
        let _ = pass::update(field, pass::Msg::Press(pass::Press::Box(which)), cx);
    }
}

/// A key typed: on the name, or on a passphrase's box, which takes it by its own rule. Enter on
/// the second box of the last passphrase presses Create vault (`vault/mod.rs:2844-2850`).
fn typed(state: &mut NewVault, key: Key, by: pass::By, cx: &Ctx<'_>) -> FlowFx<NewVault> {
    if state.busy() {
        return Effects::none();
    }
    // Add a key file's dialog up takes every key: Escape is its Cancel.
    if state.create.key_sheet.is_some() {
        if key == Key::Escape {
            state.create.key_sheet = None;
        }
        return Effects::none();
    }
    let Some(form) = state.create.form.as_mut() else {
        return Effects::none();
    };
    match state.create.focus {
        Some(Focus::Name) => match key {
            Key::Tab | Key::Enter => go_to_box(state, 0, false, cx),
            key => {
                let _ = faraday_text_field::update(
                    &mut form.name,
                    faraday_text_field::Msg::Key(key),
                    cx,
                );
            }
        },
        Some(Focus::Phrase(i, second)) => {
            let last = i + 1 == form.phrases.len();
            if key == Key::Enter && second && last {
                // Enter is Create vault: the runner's Continue, whose refusal fills the foot.
                return Effects::none().then(FlowMsg::Forward);
            }
            if matches!(key, Key::Tab | Key::Enter) {
                let (i, again) = match (second, last) {
                    (true, false) => (i + 1, false),
                    _ => (i, true),
                };
                go_to_box(state, i, again, cx);
                return Effects::none();
            }
            if let Some(field) = form.phrases.get_mut(i) {
                let which = if second {
                    pass::Which::Again
                } else {
                    pass::Which::First
                };
                let _ = pass::update(field, pass::Msg::Press(pass::Press::Box(which)), cx);
                let _ = pass::update(field, pass::Msg::Key(key, by), cx);
            }
        }
        // The composite sends the dice entry its keys (`NewVault::rolling`).
        Some(Focus::Dice) | None => {}
    }
    Effects::none()
}

/// Why Create does not go on as it stands, with the step it opens, if any: the order of `main`'s
/// `create_refusal` (`vault/mod.rs:2622-2650`) and `create_memory_refusal`
/// (`vault/area.rs:3160-3175`), with the chosen key file's read between them (`check`).
pub(crate) fn create_refusal(
    form: &CreateForm,
    stick: bool,
    free: Option<u32>,
) -> Option<(Option<Step>, Problem)> {
    before_key(form, stick).or_else(|| after_key(form, free))
}

/// A stick came in while the vault is being made: no press begins a make with one in
/// ([`waits_for_the_stick`]), so this is for the answers a make waits for.
fn stick_came(cx: &Ctx<'_>) -> bool {
    cx.view.facts.stick_in()
}

/// Whether `msg` needs every stick out, so waits under the Pull sheet with one in: the dice entry
/// of a passphrase, and the press or hold that makes the vault. A hold is of its one press: after
/// the sheet it is held again.
#[must_use]
pub fn waits_for_the_stick(state: &State, msg: &Msg) -> bool {
    match msg {
        // The entry is not drawn with a stick in; a press on it already on its way waits too.
        Msg::Flow(FlowMsg::Own(Own::Press(CreatePress::Dice(_)) | Own::Pad(_))) => true,
        // What Create refuses for itself (a passphrase not typed) it says first.
        Msg::Flow(
            FlowMsg::Forward
            | FlowMsg::ForwardAgain
            | FlowMsg::Own(Own::Press(CreatePress::GoHold)),
        ) => {
            let flow = state.inner();
            faraday_kernel::StepFlow::at(flow) == Step::Phrases
                && flow.creating()
                && flow.refusal().is_none()
        }
        _ => false,
    }
}

/// What refuses Create before a chosen key file is read: a stick, a step not done, a passphrase.
pub(crate) fn before_key(form: &CreateForm, stick: bool) -> Option<(Option<Step>, Problem)> {
    if stick {
        return Some((None, Problem::RemoveFirst));
    }
    unfinished(form)
}

/// A step not done, or a passphrase not typed twice alike.
pub(crate) fn unfinished(form: &CreateForm) -> Option<(Option<Step>, Problem)> {
    if let Some(n) = form
        .steps()
        .iter()
        .position(|&i| !form.done[i.index()] && i != Step::Phrases)
    {
        return Some((Some(form.steps()[n]), Problem::FinishStep(n + 1)));
    }
    if form.phrases.iter().any(pass::State::is_empty) {
        return Some((Some(Step::Phrases), Problem::EveryPassphrase));
    }
    if form.phrases.iter().any(|f| !f.ready()) {
        return Some((Some(Step::Phrases), Problem::EachPassphrase));
    }
    None
}

/// What refuses Create once a chosen key file is read: the memory this computer has free.
fn after_key(form: &CreateForm, free: Option<u32>) -> Option<(Option<Step>, Problem)> {
    let here = crate::cost::here_limit(free, new_file_len());
    let (_, mem, _) = form.cost(here);
    match free {
        Some(free) if need_mib(mem, new_file_len()) > free => Some((None, Problem::ChooseACost)),
        None if mem > LIGHT_MIB => Some((None, Problem::MemoryUnknown)),
        _ => None,
    }
}

/// The press of Create: what this computer has free now is asked, and the refusals run on it.
pub(crate) fn go(state: &mut NewVault) -> FlowFx<NewVault> {
    let Some(form) = state.create.form.as_ref() else {
        return Effects::none();
    };
    // One gate for the press, the hold and Enter on the last box: a drawn key file is made only
    // after its completed hold.
    if state.busy() || (matches!(form.key, KeyChoice::Make) && state.held_go.is_none()) {
        return Effects::none();
    }
    Effects::none().ask(Memory, false, |_, free| FlowMsg::Own(Own::Checked(free)))
}

/// The answer to the press: what refuses it, or the chosen key file asked of Files once the
/// refusals before it pass, or the passphrase taken for the job and the draw of the randomness a
/// make needs (`vault_create_check`, `vault/mod.rs:2604-2650`).
fn checked(state: &mut NewVault, free: Option<u32>, cx: &Ctx<'_>) -> FlowFx<NewVault> {
    if state.busy() {
        return Effects::none();
    }
    // `main` reads the chosen key file where `create_refusal` stands on it: after the passphrases,
    // before the memory.
    let file = state.create.form.as_ref().and_then(|form| match &form.key {
        KeyChoice::File(file, _) if before_key(form, stick_came(cx)).is_none() => Some(*file),
        _ => None,
    });
    if let Some(file) = file {
        state.free_mib = free;
        state.ticket = state.ticket.wrapping_add(1);
        state.reading = Some(state.ticket);
        return Effects::none().change(TakeFile(file), state.ticket, |ticket, got| {
            FlowMsg::Own(Own::KeyRead(ticket, got))
        });
    }
    draw_after(state, free, cx)
}

fn draw_after(state: &mut NewVault, free: Option<u32>, cx: &Ctx<'_>) -> FlowFx<NewVault> {
    match begin_make(state, free, cx) {
        Some(n) => Effects::none().change(Draw { what: "vault", n }, false, |_, drew| {
            FlowMsg::Own(Own::Drew(drew))
        }),
        None => Effects::none(),
    }
}

/// The chosen key file's bytes: refused as `main` refuses it (gone, empty, a vault, damaged),
/// naming it, with nothing made; else its key is held for the job and for the vault's one unlock,
/// and the refusals after it run.
fn key_read(
    state: &mut NewVault,
    ticket: u32,
    got: Result<Bytes, faraday_keys::Refusal>,
    cx: &Ctx<'_>,
) -> FlowFx<NewVault> {
    // An answer of an earlier press, or of a page left meanwhile, is dropped with its bytes.
    if state.reading != Some(ticket) {
        return Effects::none();
    }
    state.reading = None;
    let Some(form) = state.create.form.as_mut() else {
        return Effects::none();
    };
    let Ok(bytes) = got else {
        form.error = Some(Problem::KeyGone);
        return Effects::none();
    };
    // The vault's one unlock reads the file again from Files once the vault is made, as `main`
    // did: only the job's key is held meanwhile.
    match faraday_keys::UnlockParts::read(Some(bytes.expose())) {
        Ok(job) => state.pending.job_key = Some(job),
        Err(e) => {
            form.error = Some(Problem::KeyFile(e));
            return Effects::none();
        }
    }
    let effects = draw_after(state, state.free_mib, cx);
    if state.making.is_none() {
        state.pending.clear();
    }
    effects
}

/// The refusals, then the make's state and the size of the draw it waits for.
pub(crate) fn begin_make(state: &mut NewVault, free: Option<u32>, cx: &Ctx<'_>) -> Option<usize> {
    state.free_mib = free;
    // The completed hold is this attempt's alone: a refusal below ends it, and the next attempt,
    // Enter on the last box included, needs a hold of its own.
    let held_go = state.held_go.take();
    if state.making.is_some() {
        return None;
    }
    let form = state.create.form.as_mut()?;
    // No completed hold, no draw and no put (05 R21a): an answer of an earlier attempt finds none.
    if matches!(form.key, KeyChoice::Make) && held_go.is_none() {
        return None;
    }
    if let Some((open, problem)) = create_refusal(form, stick_came(cx), free) {
        form.open = open.or(form.open);
        form.error = Some(problem);
        return None;
    }
    // A chosen key file is read before the make goes on: `key_read` holds its key.
    if matches!(form.key, KeyChoice::File(..)) && state.pending.job_key.is_none() {
        return None;
    }
    form.error = None;
    form.done[Step::Phrases.index()] = true;
    // A vault is never made before the session's randomness has arrived.
    if !cx.view.session.seeded() {
        form.error = Some(Problem::NoRandomness);
        return None;
    }
    let here = crate::cost::here_limit(free, new_file_len());
    let (_, mem, passes) = form.cost(here);
    let Some(memory_kib) = written_kib(mem) else {
        form.error = Some(Problem::CostNotWritten);
        return None;
    };
    let key = matches!(form.key, KeyChoice::Make);
    state.held_make = if key { held_go } else { None };
    let held = state.held_make.is_some();
    let file = match &form.key {
        KeyChoice::File(file, _) => Some(*file),
        KeyChoice::None | KeyChoice::Make => None,
    };
    // The passphrase checked is the passphrase used: copied here, and the form takes no key or
    // fill while the vault is made.
    state.pending.phrase = Some(form.first_copy());
    state.making = Some(Making {
        id: [0; 16],
        typed: Text::of(form.name_text()),
        key,
        held,
        file,
        cost: Cost {
            memory_kib,
            passes,
            lanes: faraday_vault::file::LANES,
        },
    });
    // The vault's id, the seal's randomness, and the key file's 32 bytes when one is drawn.
    let n = 16 + SEAL_RANDOM_LEN + if key { 32 } else { 0 };
    Some(n)
}

/// The file's step a form's memory in MiB is exactly, KiB: any other is refused, never written
/// as another.
fn written_kib(mem: u32) -> Option<u32> {
    STEPS_KIB
        .iter()
        .copied()
        .find(|k| u64::from(*k) == u64::from(mem) * 1024)
}

fn drew_for(
    state: &mut NewVault,
    drew: Result<Bytes, faraday_kernel::session::NoRandomness>,
    cx: &Ctx<'_>,
) -> FlowFx<NewVault> {
    // The chosen key file's key is moved out of state here, whatever happens next.
    let job_key = state.pending.job_key.take();
    let effects = drew_with(state, drew, job_key, cx);
    // A make that did not start keeps no key for the unlock of a vault never made.
    if state.making.is_none() {
        state.pending.clear();
    }
    effects
}

fn drew_with(
    state: &mut NewVault,
    drew: Result<Bytes, faraday_kernel::session::NoRandomness>,
    job_key: Option<faraday_keys::UnlockParts>,
    cx: &Ctx<'_>,
) -> FlowFx<NewVault> {
    let Some(making) = state.making.clone() else {
        state.pending.clear();
        return Effects::none();
    };
    // Whatever happens next, the passphrase is moved out of state here.
    let phrase = state.pending.phrase.take();
    // The page was left while the draw waited: nothing is made.
    let Some(form) = state.create.form.as_mut() else {
        state.making = None;
        return Effects::none();
    };
    let Some(phrase) = phrase else {
        state.making = None;
        form.error = Some(Problem::NotMade);
        return Effects::none();
    };
    let Ok(bytes) = drew else {
        state.making = None;
        form.error = Some(Problem::NoRandomness);
        return Effects::none();
    };
    let bytes = bytes.expose();
    let mut id = [0u8; 16];
    let mut seal = Zeroizing::new([0u8; SEAL_RANDOM_LEN]);
    if bytes.len() < 16 + SEAL_RANDOM_LEN + if making.key { 32 } else { 0 } {
        state.making = None;
        form.error = Some(Problem::NoRandomness);
        return Effects::none();
    }
    id.copy_from_slice(&bytes[..16]);
    if let Some(m) = state.making.as_mut() {
        m.id = id;
    }
    seal.copy_from_slice(&bytes[16..16 + SEAL_RANDOM_LEN]);
    // The vault's name is the database's name: 64 bytes at most; empty is left to the job, which
    // words it (A30).
    let label = Text::of(label_of(&making.typed).unwrap_or(""));
    let job = StretchJob::make(id, label, making.cost, phrase, seal, now(&cx.view));
    let job = if making.key {
        let mut key = Zeroizing::new([0u8; 32]);
        key.copy_from_slice(&bytes[16 + SEAL_RANDOM_LEN..16 + SEAL_RANDOM_LEN + 32]);
        job.making_key_file(&key)
    } else if making.file.is_some() {
        // A key file chosen from Files: the vault is written under its key.
        let Some(parts) = job_key else {
            state.making = None;
            form.error = Some(Problem::NotMade);
            return Effects::none();
        };
        job.keyed(parts)
    } else {
        job
    };
    Effects::none().job(Job::new(MAKE, job, run).heavy())
}

fn run(job: StretchJob, compute: &Compute) -> FlowMsg<Step, Own> {
    FlowMsg::Own(Own::Made(Box::new(job.run(compute))))
}

/// The time of the vault's first seal, when the clock says.
fn now(view: &View<'_>) -> Option<u64> {
    view.clock.checked()
}

/// The stretch run's answer: the vault's file, kept with its key file or not at all.
fn made(
    state: &mut NewVault,
    stretched: faraday_keys::job::Stretched,
    cx: &Ctx<'_>,
) -> FlowFx<NewVault> {
    let Some(making) = state.making.take() else {
        return Effects::none();
    };
    // The hold the make took, for the key file drawn for it (F129).
    let hold = state.held_make.take();
    let Some(form) = state.create.form.as_mut() else {
        return Effects::none();
    };
    // A stick put in while the vault was made: the press's own refusal.
    if stick_came(cx) {
        form.error = Some(Problem::RemoveFirst);
        return Effects::none();
    }
    // A key file Create made is kept with the vault or not at all: its KeePass document must
    // reach the Outbox, else no vault is kept.
    let document = if making.key && (!making.held || hold.is_none()) {
        // No completed hold: no key file leaves and no vault is kept.
        form.error = Some(Problem::KeyNotKept);
        return Effects::none();
    } else if making.key {
        match stretched.key_file_document(Reveal::OutboxFile(Part::KeyFile)) {
            Some(held) => Some(Bytes::new(held.to_vec())),
            None if stretched.error().is_some() => None,
            None => {
                form.error = Some(Problem::KeyNotKept);
                return Effects::none();
            }
        }
    } else {
        None
    };
    match stretched.into_made() {
        Err(e) => {
            state.failed = Some(e);
            form.error = Some(Problem::NotMade);
            Effects::none()
        }
        Ok(file) => {
            let names = cx
                .view
                .session
                .outbox()
                .iter()
                .chain(cx.view.session.inbox())
                .map(|f| f.name.as_str());
            let name = free_vault_name(&vault_stem(&making.typed), names);
            // What the vault area is told with the vault: its id, the file's SHA-256 and, for a
            // key file drawn for it, the key, read once and moved.
            state.waiting.id = making.id;
            state.waiting.sha = faraday_crypto::sha256(&file);
            // A chosen key file's key is read again from Files after the vault is kept.
            state.waiting.parts = match making.file {
                Some(_) => None,
                None => document
                    .as_ref()
                    .and_then(|d| faraday_keys::UnlockParts::read(Some(d.expose())).ok()),
            };
            state.waiting.chosen = making.file;
            state.waiting.set(name.clone(), Zeroizing::new(file));
            match document {
                Some(doc) => {
                    // A free `.keyx` name against the Outbox and Files, so that a key file
                    // pending from a Make is never replaced (`faraday_vault::file::free_keyx`).
                    let keyx = faraday_vault::file::free_keyx(&name, |n| {
                        cx.view
                            .session
                            .outbox()
                            .iter()
                            .chain(cx.view.session.inbox())
                            .any(|f| f.name.as_str().eq_ignore_ascii_case(n))
                    });
                    // A key file is a secret let out, held for first (F129): the make's hold.
                    // Checked above: a key file drawn for the vault came with the make's hold.
                    let Some(held) = hold else {
                        return Effects::none();
                    };
                    let consent = Consent::held(cx.compute, &held, doc.expose().as_slice());
                    Effects::none().change(
                        PutOutbox {
                            name: keyx,
                            bytes: doc,
                            admit: Admit::Held(consent),
                        },
                        Stage::KeyFile,
                        put_answer,
                    )
                }
                None => put_vault(state),
            }
        }
    }
}

fn put_vault(state: &mut NewVault) -> FlowFx<NewVault> {
    let (Some(name), Some(file)) = (state.waiting.name.clone(), state.waiting.file.take()) else {
        return Effects::none();
    };
    Effects::none().change(
        PutOutbox {
            name,
            bytes: file,
            admit: Admit::Public(PublicFile::Sealed),
        },
        Stage::Vault,
        put_answer,
    )
}

fn put_in(
    state: &mut NewVault,
    stage: Stage,
    put: Option<faraday_kernel::FileId>,
) -> FlowFx<NewVault> {
    match (stage, put) {
        (Stage::KeyFile, Some(_)) => put_vault(state),
        (Stage::KeyFile, None) => {
            state.waiting.clear();
            if let Some(form) = state.create.form.as_mut() {
                form.error = Some(Problem::KeyNotKept);
            }
            Effects::none()
        }
        (Stage::Vault, Some(file)) => {
            let name = state.waiting.name.take().unwrap_or_default();
            let made = crate::Made {
                name,
                file,
                id: state.waiting.id,
                sha: state.waiting.sha,
                parts: state.waiting.parts.take(),
            };
            // A new vault ends locked and is unlocked once with its passphrase (F301).
            state.create.drop_form();
            // A key file chosen is the vault's now: read again for that unlock, then it leaves
            // Files with the vault.
            if let Some(key) = state.waiting.chosen {
                state.waiting.made = Some(made);
                return Effects::none().change(TakeFile(key), false, |_, got| {
                    FlowMsg::Own(Own::KeyAgain(got))
                });
            }
            state.waiting.clear();
            Effects::none().out(Out::Made(Box::new(made)))
        }
        (Stage::Vault, None) => {
            // The key file stays in the Outbox, as `main` left it: it never removed one, and a
            // retry names its files past it (`free_vault_name`).
            state.waiting.clear();
            if let Some(form) = state.create.form.as_mut() {
                form.error = Some(Problem::NotMade);
            }
            Effects::none()
        }
    }
}

/// The chosen key file read again for the made vault's one unlock: its key goes to Unlock with
/// the vault, and the file leaves Files. A file no longer there leaves the vault to be unlocked
/// by whoever has the key (`main` read it with `.ok()` too).
fn key_again(state: &mut NewVault, got: Result<Bytes, faraday_keys::Refusal>) -> FlowFx<NewVault> {
    let (Some(mut made), Some(key)) = (state.waiting.made.take(), state.waiting.chosen) else {
        return Effects::none();
    };
    state.waiting.clear();
    made.parts = got
        .ok()
        .and_then(|b| faraday_keys::UnlockParts::read(Some(b.expose())).ok());
    Effects::none()
        .out(Out::Made(Box::new(made)))
        .change(RemoveFile(key), false, |_, _| FlowMsg::Own(Own::Removed))
}

/// An Outbox put's answer, as the flow's own message.
fn put_answer(stage: Stage, put: Result<FileId, faraday_keys::Refusal>) -> FlowMsg<Step, Own> {
    FlowMsg::Own(Own::Put(stage, put))
}
