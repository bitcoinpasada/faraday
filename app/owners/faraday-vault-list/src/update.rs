//! Create a vault's messages (`main`'s `vault/mod.rs:2604-2674`, `vault/act_create.rs`,
//! `vault/stretch.rs:240-640`).

use faraday_crypto::Zeroizing;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{Consent, Draw, FileKind, PutOutbox, RemoveFile, TakeFile};
use faraday_kernel::{Carried, Ctx, Effects, Feature, Job, Notice, Public, View};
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
use crate::form::{Card, CreateForm, Focus, KeyChoice, Step, card};
use crate::msg::Stage;
use crate::name::{free_vault_name, label_of, vault_stem};
use crate::problem::Problem;
use crate::state::{Making, stick};
use crate::{MAKE, Msg, Out, Press, State, VaultList};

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

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Press(press) => press_on(state, press, cx),
            Msg::Key(key) => typed(state, key, cx),
            Msg::Used(i, words, bits) => used(state, i, &words, bits, cx),
            Msg::Memory(free) => {
                state.free_mib = free;
                Effects::none()
            }
            Msg::Checked(free) => checked(state, free, cx),
            Msg::Drew(drew) => drew_for(state, drew, cx),
            Msg::Made(stretched) => made(state, *stretched, cx),
            Msg::Put(stage, put) => put_in(state, stage, put.ok()),
            Msg::KeyRead(ticket, got) => key_read(state, ticket, got, cx),
            Msg::KeyAgain(got) => key_again(state, got),
            Msg::Removed => Effects::none(),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            // No page of the feature is shown: the form is given up, a make in flight or not
            // (`leave_create`); the make then finds no form and is dropped.
            Notice::Left => {
                state.reading = None;
                state.create.drop_form();
                state.pending.clear();
            }
            Notice::Hide => faraday_kernel::AtLock::hide(&mut state.create),
            // A make under way when a lock began is over, whether it waits for its randomness or
            // runs (`main`'s `job_locked`): the answers given back after the stop find no make.
            Notice::LockStopped => {
                state.making = None;
                state.pending.clear();
            }
            Notice::Shared(_) | Notice::Facts(_) => {}
        }
        Effects::none()
    }

    fn refuses(state: &State, msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        match (msg, &state.making) {
            (Msg::Press(Press::Create), Some(making)) => Some(Refusal::Making(
                making.cost.memory_kib / 1024,
                making.cost.passes,
            )),
            _ => None,
        }
    }
}

fn press_on(state: &mut State, press: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let may_load = !stick(&cx.view);
    match press {
        Press::Leave => {
            if !state.busy() {
                state.create.drop_form();
                return Effects::none().out(Out::Left);
            }
        }
        _ if state.busy() => {}
        Press::Open(file) => {
            let name = cx
                .view
                .session
                .outbox()
                .iter()
                .chain(cx.view.session.inbox())
                .find(|f| f.id == file)
                .map(|f| f.name.clone());
            if let Some(name) = name {
                return Effects::none().out(Out::Open(file, name));
            }
        }
        Press::Create => {
            // Every way in opens a blank form on the first passphrase, the eye closed.
            state.create.drop_form();
            state.create.form = Some(CreateForm::starting());
            state.create.focus = Some(Focus::Phrase(0, false));
            state.failed = None;
            return Effects::none().ask(Memory, false, |_, free| Msg::Memory(free));
        }
        Press::Card(c) => {
            if let Some(form) = state.create.form.as_mut() {
                let focus = card(form, state.free_mib, c, may_load, state.create.focus);
                if let Some(focus) = focus {
                    state.create.focus = focus;
                }
                if matches!(c, Card::Step(_) | Card::Next(_)) {
                    // The eye on a passphrase closes when a step is left (F104).
                    for field in &mut form.phrases {
                        faraday_kernel::AtLock::hide(field);
                    }
                }
            }
        }
        Press::Pass(i, p) => {
            if let Some(form) = state.create.form.as_mut()
                && let Some(field) = form.phrases.get_mut(i)
            {
                if let pass::Press::Box(which) = &p {
                    state.create.focus =
                        may_load.then_some(Focus::Phrase(i, *which == pass::Which::Again));
                }
                let _ = pass::update(field, pass::Msg::Press(p), cx);
            }
        }
        Press::KeyMake => set_key(state, KeyChoice::Make),
        Press::KeyFile(file, name) => {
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
        Press::KeyNone => set_key(state, KeyChoice::None),
        Press::Dice(i) => {
            // The dice are refused unless keys may be loaded (`may_load_keys`).
            if may_load && state.create.form.is_some() {
                state.create.dice.start(i);
                state.create.focus = Some(Focus::Dice);
            }
        }
        Press::DiceClose => {
            state.create.dice.close();
            if matches!(state.create.focus, Some(Focus::Dice | Focus::Rolls)) {
                state.create.focus = None;
            }
        }
        // A vault with a key file drawn for it is made only by the hold that saves the key file
        // without encryption: Create's plain press asks for none.
        Press::Go => {
            if !state
                .create
                .form
                .as_ref()
                .is_some_and(|f| matches!(f.key, KeyChoice::Make))
            {
                return go(state);
            }
        }
        Press::GoHold => {
            if state
                .create
                .form
                .as_ref()
                .is_some_and(|f| matches!(f.key, KeyChoice::Make))
                && !state.busy()
            {
                state.held_go = true;
                return go(state);
            }
            state.held_go = false;
        }
    }
    Effects::none()
}

fn set_key(state: &mut State, key: KeyChoice) {
    state.held_go = false;
    if let Some(form) = state.create.form.as_mut() {
        form.key = key;
        form.error = None;
    }
}

/// Use on the dice entry: fills an existing passphrase field with a non-empty phrase; Practice
/// puts its public passphrase in place of the rolled words, which are dropped, at 0 bits.
fn used(
    state: &mut State,
    i: usize,
    words: &SecretText,
    bits: f32,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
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

/// A key typed: on the name, or on a passphrase's box, which takes it by its own rule. Enter on
/// the second box of the last passphrase starts Create (`vault/mod.rs:2844-2850`).
fn typed(state: &mut State, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.busy() {
        return Effects::none();
    }
    let Some(form) = state.create.form.as_mut() else {
        return Effects::none();
    };
    match state.create.focus {
        Some(Focus::Name) => match key {
            Key::Char(c) if !c.is_control() => form.name.push(c),
            Key::Backspace => {
                form.name.pop();
            }
            Key::Tab | Key::Enter => {
                state.create.focus = Some(Focus::Phrase(0, false));
            }
            _ => {}
        },
        Some(Focus::Phrase(i, second)) => {
            let last = i + 1 == form.phrases.len();
            if key == Key::Enter && second && last {
                return go(state);
            }
            if key == Key::Tab {
                state.create.focus = Some(if second {
                    if last {
                        Focus::Phrase(i, true)
                    } else {
                        Focus::Phrase(i + 1, false)
                    }
                } else {
                    Focus::Phrase(i, true)
                });
                return Effects::none();
            }
            if let Some(field) = form.phrases.get_mut(i) {
                let which = if second {
                    pass::Which::Again
                } else {
                    pass::Which::First
                };
                let _ = pass::update(field, pass::Msg::Press(pass::Press::Box(which)), cx);
                let _ = pass::update(field, pass::Msg::Key(key, pass::By::Hardware), cx);
            }
        }
        // The dice entry's pad and rolls take their keys in the randomness feature.
        Some(Focus::Dice | Focus::Rolls) | None => {}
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

/// What refuses Create before a chosen key file is read: a stick, a step not done, a passphrase.
fn before_key(form: &CreateForm, stick: bool) -> Option<(Option<Step>, Problem)> {
    if stick {
        return Some((None, Problem::RemoveFirst));
    }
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
fn go(state: &mut State) -> Effects<Msg, Out> {
    let Some(form) = state.create.form.as_ref() else {
        return Effects::none();
    };
    // One gate for the press, the hold and Enter on the last box: a drawn key file is made only
    // after its completed hold.
    if state.busy() || (matches!(form.key, KeyChoice::Make) && !state.held_go) {
        return Effects::none();
    }
    Effects::none().ask(Memory, false, |_, free| Msg::Checked(free))
}

/// The answer to the press: what refuses it, or the chosen key file asked of Files once the
/// refusals before it pass, or the passphrase taken for the job and the draw of the randomness a
/// make needs (`vault_create_check`, `vault/mod.rs:2604-2650`).
fn checked(state: &mut State, free: Option<u32>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.busy() {
        return Effects::none();
    }
    // `main` reads the chosen key file where `create_refusal` stands on it: after the passphrases,
    // before the memory.
    let file = state.create.form.as_ref().and_then(|form| match &form.key {
        KeyChoice::File(file, _) if before_key(form, stick(&cx.view)).is_none() => Some(*file),
        _ => None,
    });
    if let Some(file) = file {
        state.free_mib = free;
        state.ticket = state.ticket.wrapping_add(1);
        state.reading = Some(state.ticket);
        return Effects::none().change(TakeFile(file), state.ticket, |ticket, got| {
            Msg::KeyRead(ticket, got)
        });
    }
    draw_after(state, free, cx)
}

fn draw_after(state: &mut State, free: Option<u32>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match begin_make(state, free, cx) {
        Some(n) => {
            Effects::none().change(Draw { what: "vault", n }, false, |_, drew| Msg::Drew(drew))
        }
        None => Effects::none(),
    }
}

/// The chosen key file's bytes: refused as `main` refuses it (gone, empty, a vault, damaged),
/// naming it, with nothing made; else its key is held for the job and for the vault's one unlock,
/// and the refusals after it run.
fn key_read(
    state: &mut State,
    ticket: u32,
    got: Result<Bytes, faraday_keys::Refusal>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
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
pub(crate) fn begin_make(state: &mut State, free: Option<u32>, cx: &Ctx<'_>) -> Option<usize> {
    state.free_mib = free;
    if state.making.is_some() {
        return None;
    }
    let form = state.create.form.as_mut()?;
    if let Some((open, problem)) = create_refusal(form, stick(&cx.view), free) {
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
    let held = key && core::mem::take(&mut state.held_go);
    let file = match &form.key {
        KeyChoice::File(file, _) => Some(*file),
        KeyChoice::None | KeyChoice::Make => None,
    };
    // The passphrase checked is the passphrase used: copied here, and the form takes no key or
    // fill while the vault is made.
    state.pending.phrase = Some(form.first_copy());
    state.making = Some(Making {
        id: [0; 16],
        typed: form.name.clone(),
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
    state: &mut State,
    drew: Result<Bytes, faraday_kernel::session::NoRandomness>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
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
    state: &mut State,
    drew: Result<Bytes, faraday_kernel::session::NoRandomness>,
    job_key: Option<faraday_keys::UnlockParts>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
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

fn run(job: StretchJob, compute: &Compute) -> Msg {
    Msg::Made(Box::new(job.run(compute)))
}

/// The time of the vault's first seal, when the clock says.
fn now(view: &View<'_>) -> Option<u64> {
    view.clock.checked()
}

/// The stretch run's answer: the vault's file, kept with its key file or not at all.
fn made(
    state: &mut State,
    stretched: faraday_keys::job::Stretched,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(making) = state.making.take() else {
        return Effects::none();
    };
    let Some(form) = state.create.form.as_mut() else {
        return Effects::none();
    };
    // A stick put in while the vault was made: the press's own refusal.
    if stick(&cx.view) {
        form.error = Some(Problem::RemoveFirst);
        return Effects::none();
    }
    // A key file Create made is kept with the vault or not at all: its KeePass document must
    // reach the Outbox, else no vault is kept.
    let document = if making.key && !making.held {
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
                    // A key file is a secret let out, held for first (F129): `making.held`.
                    let secret = Consent::held(cx.compute, &[doc.expose().as_slice()]);
                    Effects::none().change(
                        PutOutbox {
                            name: keyx,
                            bytes: doc,
                            secret,
                        },
                        Stage::KeyFile,
                        Msg::Put,
                    )
                }
                None => put_vault(state),
            }
        }
    }
}

/// The name the key file drawn for a vault typed as `typed` is put under: a free `.keyx` against
/// the Outbox and Files, next to the vault's own free name.
pub(crate) fn key_file_name(typed: &str, view: &View<'_>) -> Text {
    let taken = |n: &str| {
        view.session
            .outbox()
            .iter()
            .chain(view.session.inbox())
            .any(|f| f.name.as_str().eq_ignore_ascii_case(n))
    };
    let name = free_vault_name(
        &vault_stem(typed),
        view.session
            .outbox()
            .iter()
            .chain(view.session.inbox())
            .map(|f| f.name.as_str()),
    );
    faraday_vault::file::free_keyx(&name, taken)
}

fn put_vault(state: &mut State) -> Effects<Msg, Out> {
    let (Some(name), Some(file)) = (state.waiting.name.clone(), state.waiting.file.take()) else {
        return Effects::none();
    };
    Effects::none().change(
        PutOutbox {
            name,
            bytes: file,
            secret: Consent::none(),
        },
        Stage::Vault,
        Msg::Put,
    )
}

fn put_in(
    state: &mut State,
    stage: Stage,
    put: Option<faraday_kernel::FileId>,
) -> Effects<Msg, Out> {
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
                return Effects::none().change(TakeFile(key), false, |_, got| Msg::KeyAgain(got));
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
fn key_again(state: &mut State, got: Result<Bytes, faraday_keys::Refusal>) -> Effects<Msg, Out> {
    let (Some(mut made), Some(key)) = (state.waiting.made.take(), state.waiting.chosen) else {
        return Effects::none();
    };
    state.waiting.clear();
    made.parts = got
        .ok()
        .and_then(|b| faraday_keys::UnlockParts::read(Some(b.expose())).ok());
    Effects::none()
        .out(Out::Made(Box::new(made)))
        .change(RemoveFile(key), false, |_, _| Msg::Removed)
}
