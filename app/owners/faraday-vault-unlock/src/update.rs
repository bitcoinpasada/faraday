//! Unlock's messages (`main`'s `vault/mod.rs:1212-1250`, `vault/stretch.rs:193-237, 416-520`,
//! `vault/unlock_keys.rs`).

use faraday_crypto::Zeroizing;
use faraday_crypto::work::Compute;
use faraday_kernel::feature::UnlockAnswer;
use faraday_kernel::session::{FileKind, TakeFile};
use faraday_kernel::{
    AtLock, Carried, Ctx, Effects, FactsChanged, Feature, Job, Notice, Public, View,
};
use faraday_keys::UnlockParts;
use faraday_keys::job::{Budget, Parsed, StretchJob, Stretched};
use faraday_pass_field as pass;
use faraday_port::ask::Memory;
use faraday_port::event::Key;
use faraday_vault::file::Error;

use crate::need::{APP_MIB, Need, need_mib};
use crate::problem::Problem;
use crate::state::{KeyFile, Pick, Stage, may_load};
use crate::{Import, Msg, Open, Opened, Out, Press, State, UNLOCK, VaultUnlock};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// A press is under way or a job's answer is owed: only Back is taken, as `main` took only
    /// Back, Cancel and Lock, and any other press says the vault is being unlocked.
    Busy,
}

impl Feature for VaultUnlock {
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
            Msg::Key(key) => typed(state, key, pass::By::Hardware, cx),
            Msg::Open(open) => picked(state, open),
            Msg::Import(import) => imported(state, *import),
            Msg::Checked(free) => checked(state, free, cx),
            Msg::Room(free) => room(state, free, cx),
            Msg::Vault(got) => vault_read(state, got, cx),
            Msg::KeyFile(got) => key_read(state, got, cx),
            Msg::Opened(ticket, stretched) => opened(state, ticket, *stretched, cx),
            Msg::Refused(problem) => {
                state.problem = Some(problem);
                state.stage = Stage::Idle;
                not_opened(state)
            }
            Msg::Kept => {
                // The vault is open: nothing of the key file, the passphrase or the pick stays.
                state.drop_all();
                Effects::none()
            }
            Msg::Older(older) => {
                // The key is the vault area's now: the passphrase and the file read go, and the
                // page keeps the pick to ask about it.
                AtLock::at_lock(&mut state.pass);
                state.end_press();
                state.made_parts.0 = None;
                state.key_file = None;
                state.problem = None;
                state.older = Some(older);
                Effects::none()
            }
            Msg::OlderEnded => {
                state.drop_all();
                Effects::none()
            }
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            // The page is not shown: the typed passphrase is kept until a lock, and the runtime's
            // Hide that follows takes it off the screen (A13); a press under way ends where it stands, its copy dropped, and a job in
            // flight is answered and dropped as stale (`opened`).
            Notice::Left => {
                // Leaving the question unanswered keeps the copy locked.
                if state.older.is_some() {
                    return older_keep(state);
                }
                let told = ended(state);
                if state.busy() {
                    state.end_press();
                    state.running = None;
                }
                return told;
            }
            Notice::Hide => faraday_kernel::AtLock::hide(&mut state.pass),
            // A stick arriving empties the passphrase and its copy (KEYS.md §2, "Transient
            // input"); a press under way before the job is ended, its answers dropped as stale.
            Notice::Facts(FactsChanged::Sticks) => {
                return if stick_arrived(state, cx) {
                    not_opened(state)
                } else {
                    Effects::none()
                };
            }
            // A press under way when a lock began is over, at any step, and so is a job still
            // running with no press under way (a vault just made picked over it): in `main` every
            // press was a job by then and `job_locked` ended it. The asks' answers given back
            // after the stop meet a page that waits for none, and the job's is dropped.
            Notice::LockStopped => {
                if state.stage != Stage::Idle || state.running.is_some() {
                    let told = ended(state);
                    state.running = None;
                    state.end_press();
                    return told;
                }
            }
            Notice::Shared(_) | Notice::Facts(_) => {}
        }
        Effects::none()
    }

    fn refuses(state: &State, msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        match msg {
            // A key typed while the vault unlocks goes nowhere, with no word.
            Msg::Press(Press::Back | Press::PassKey(_)) => None,
            Msg::Press(_) if state.busy() => Some(Refusal::Busy),
            _ => None,
        }
    }
}

/// Whether `msg` needs every stick out, so waits under the Pull sheet with one in: **Unlock**.
#[must_use]
pub fn waits_for_the_stick(state: &State, msg: &Msg) -> bool {
    matches!(msg, Msg::Press(Press::Unlock)) && !state.busy()
}

/// A stick in the way: what was typed and what the press copied are given up. A job already
/// running holds its own copy and is refused at its answer. True when a press before the job
/// ended with `RemoveFirst`, which the import is told.
fn stick_arrived(state: &mut State, cx: &Ctx<'_>) -> bool {
    if may_load(&cx.view) {
        return false;
    }
    state.pending.phrase = None;
    if matches!(
        state.stage,
        Stage::Free | Stage::Vault | Stage::Key | Stage::Room
    ) {
        state.end_press();
        state.problem = Some(Problem::RemoveFirst);
        return true;
    }
    false
}

/// The page is left or Back is pressed: a try of the import still out is told it ended, before
/// `abandon` clears the flag that says it was the import's.
/// **Keep locked**: the copy closes unread, and the page lets the pick go.
fn older_keep(state: &mut State) -> Effects<Msg, Out> {
    if state.older.is_none() {
        return Effects::none();
    }
    state.drop_all();
    Effects::none().out(Out::Older(false))
}

fn abandon(state: &mut State) -> Effects<Msg, Out> {
    let told = ended(state);
    state.abandon();
    told
}

/// A try of the import still out (a press under way, or a job running) ends with nothing to say
/// of the vault: its Unlock comes back.
fn ended(state: &State) -> Effects<Msg, Out> {
    let (Some(pick), true, true) = (&state.pick, state.imported, state.busy()) else {
        return Effects::none();
    };
    Effects::none().out(Out::NotOpened(pick.file, UnlockAnswer::Ended))
}

fn press_on(state: &mut State, press: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    // Nothing is pressed while a press is under way, but leaving.
    match press {
        // Back with the question up is Keep locked, and leaves.
        Press::Back if state.older.is_some() => return older_keep(state).out(Out::Left),
        Press::Back => {
            let told = abandon(state);
            return told.out(Out::Left);
        }
        Press::OlderKeep => return older_keep(state),
        Press::OlderOpen => {
            if state.older.take().is_none() {
                return Effects::none();
            }
            return Effects::none().out(Out::Older(true));
        }
        // Nothing else is pressed under the question.
        _ if state.older.is_some() => return Effects::none(),
        _ if state.busy() => return Effects::none(),
        _ => {}
    }
    match press {
        Press::Pass(p) => {
            let _ = pass::update(&mut state.pass, pass::Msg::Press(p), cx);
        }
        Press::KeyPick(file, name) => {
            // Only a file of Files that is not a vault, as it is drawn: an Outbox file or a
            // vault named in a message is refused.
            let listed = cx
                .view
                .session
                .inbox()
                .iter()
                .any(|f| f.id == file && f.kind != FileKind::Vault);
            if !listed {
                return Effects::none();
            }
            let same = state.key_file.as_ref().is_some_and(|k| k.file == file);
            if !same {
                state.note_key_file(name.clone());
            }
            state.key_file = (!same).then_some(KeyFile { file, name });
            state.problem = None;
        }
        // Practice's aid, only with a vault picked, as Add a key's is only in Practice.
        Press::UseFaraday => {
            if cx.view.mode.practice && state.pick.is_some() {
                let fill = pass::Msg::Fill(faraday_text::secret::SecretText::of(pass::SAMPLE));
                let _ = pass::update(&mut state.pass, fill, cx);
            }
        }
        Press::Unlock => return go(state),
        Press::PassKey(t) => return typed(state, t.key, t.by.into(), cx),
        Press::Back | Press::OlderOpen | Press::OlderKeep => {}
    }
    Effects::none()
}

/// A key typed: the passphrase's box takes it by its own rule; Enter starts the unlock.
fn typed(state: &mut State, key: Key, by: pass::By, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    // Under **Open this copy?** Escape is Keep locked; no key opens the copy.
    if state.older.is_some() {
        return if key == Key::Escape {
            older_keep(state)
        } else {
            Effects::none()
        };
    }
    if state.busy() || state.pick.is_none() {
        return Effects::none();
    }
    if key == Key::Enter {
        return go(state);
    }
    let _ = pass::update(
        &mut state.pass,
        pass::Msg::Press(pass::Press::Box(pass::Which::First)),
        cx,
    );
    let _ = pass::update(&mut state.pass, pass::Msg::Key(key, by), cx);
    Effects::none()
}

/// A vault is picked: the form, an earlier pick's key file and any copy are dropped; a vault just
/// made brings its key file's key.
fn picked(state: &mut State, open: Open) -> Effects<Msg, Out> {
    // A try still under way (a press, not an answer owed after Back) is not dropped for a pick
    // from the list. A vault just made is unlocked once (F301) and ends it. The job's own answer,
    // owed after either, is dropped as stale when it comes: `running` is left as it is, so it
    // is never taken for the new pick's.
    if state.stage != Stage::Idle && !open.made {
        return Effects::none();
    }
    // A try of the import the made vault ends is told so, before `drop_all` forgets it was the
    // import's.
    let told = ended(state);
    state.drop_all();
    state.made_parts.0 = open.parts;
    state.pick = Some(Pick {
        file: open.file,
        name: open.name,
        made: open.made,
        waits: open.waits,
    });
    told
}

/// The press: what this computer has free is read now, right before the refusals.
fn go(state: &mut State) -> Effects<Msg, Out> {
    if state.pick.is_none() || state.busy() {
        return Effects::none();
    }
    state.problem = None;
    state.stage = Stage::Free;
    state.owed += 1;
    Effects::none().ask(Memory, false, |_, free| Msg::Checked(free))
}

fn fail(state: &mut State, problem: Problem) -> Effects<Msg, Out> {
    state.end_press();
    state.problem = Some(problem);
    not_opened(state)
}

/// A try that came by the boot import ended with the vault locked: the import is told.
fn not_opened(state: &State) -> Effects<Msg, Out> {
    let (Some(pick), true, Some(problem)) = (&state.pick, state.imported, &state.problem) else {
        return Effects::none();
    };
    let answer = problem.answer();
    Effects::none().out(Out::NotOpened(pick.file, answer))
}

/// A vault the boot import brought: picked, its passphrase moved in whole, and Unlock pressed.
/// While an unlock is under way the passphrase is wiped and nothing starts.
fn imported(state: &mut State, import: Import) -> Effects<Msg, Out> {
    let Import {
        open,
        mut passphrase,
    } = import;
    if state.stage != Stage::Idle || state.busy() {
        AtLock::at_lock(&mut passphrase);
        // An unlock is under way: the import is told, and starts nothing of its own.
        return Effects::none().out(Out::NotOpened(open.file, UnlockAnswer::Ended));
    }
    let _ = picked(state, open);
    // The passphrase is the copy the job takes: no field of this page holds it.
    state.pending.phrase = Some(passphrase);
    state.imported = true;
    go(state)
}

/// The refusals in `main`'s order (`vault_unlock_check`): a stick or a self-test not passed, an
/// empty passphrase; the key file and the memory follow once Files has given the bytes. The
/// passphrase is copied here, and nothing is typed after the press.
fn checked(state: &mut State, free: Option<u32>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match begin(state, free, cx) {
        None => Effects::none(),
        Some(Err(problem)) => fail(state, problem),
        Some(Ok(pick)) => {
            state.owed += 1;
            Effects::none().change(TakeFile(pick.file), false, |_, got| Msg::Vault(got))
        }
    }
}

/// The first refusals and the passphrase's copy; `None` for an answer nothing waits for.
pub(crate) fn begin(
    state: &mut State,
    free: Option<u32>,
    cx: &Ctx<'_>,
) -> Option<Result<Pick, Problem>> {
    state.owed = state.owed.saturating_sub(1);
    if state.stage != Stage::Free {
        return None;
    }
    state.free_mib = free;
    let Some(pick) = state.pick.clone() else {
        return Some(Err(Problem::VaultGone));
    };
    if !may_load(&cx.view) {
        return Some(Err(Problem::RemoveFirst));
    }
    if state.imported && state.pending.phrase.is_some() {
        // The import's passphrase is the copy the job takes, already held.
        if state
            .pending
            .phrase
            .as_ref()
            .is_some_and(|p| p.as_str().is_empty())
        {
            return Some(Err(Problem::TypeThePassphrase));
        }
    } else {
        if state.pass.is_empty() {
            return Some(Err(Problem::TypeThePassphrase));
        }
        // The passphrase checked is the passphrase used.
        state.pending.phrase = Some(state.pass.job_copy());
    }
    state.stage = Stage::Vault;
    Some(Ok(pick))
}

fn vault_read(
    state: &mut State,
    got: Result<faraday_port::bytes::Bytes, faraday_keys::Refusal>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    state.owed = state.owed.saturating_sub(1);
    if state.stage != Stage::Vault {
        return Effects::none();
    }
    let Ok(bytes) = got else {
        return fail(state, Problem::VaultGone);
    };
    // The file's SHA-256 is a copy of the vault the owner will record once it opens (`main`'s
    // `vault_unlock_held` `copy_seen`).
    state.held.sha = Some(faraday_crypto::sha256_whole(cx.compute, bytes.expose()));
    state.held.vault = Some(Zeroizing::new(bytes.expose().to_vec()));
    match state.key_file.clone() {
        Some(key) => {
            state.stage = Stage::Key;
            state.owed += 1;
            Effects::none().change(TakeFile(key.file), false, |_, got| Msg::KeyFile(got))
        }
        None => start(state, cx),
    }
}

fn key_read(
    state: &mut State,
    got: Result<faraday_port::bytes::Bytes, faraday_keys::Refusal>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    state.owed = state.owed.saturating_sub(1);
    if state.stage != Stage::Key {
        return Effects::none();
    }
    let Some(key) = state.key_file.clone() else {
        return fail(state, Problem::VaultGone);
    };
    let Ok(bytes) = got else {
        return fail(state, Problem::KeyGone(key.name));
    };
    match UnlockParts::read(Some(bytes.expose())) {
        Ok(parts) => {
            state.held.parts = Some(parts);
            start(state, cx)
        }
        Err(e) => fail(state, Problem::KeyFile(e, key.name)),
    }
}

/// The memory refusal, then the job: the vault's file and the passphrase moved to the worker.
fn start(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.pick.is_none() {
        return fail(state, Problem::VaultGone);
    }
    let Some(file) = state.held.vault.as_ref() else {
        return fail(state, Problem::VaultGone);
    };
    // A stick put in meanwhile is the press's own refusal.
    if !may_load(&cx.view) {
        return fail(state, Problem::RemoveFirst);
    }
    let facts = match faraday_vault::file::inspect(file) {
        Ok(facts) => facts,
        Err(e) => return fail(state, Problem::Stopped(e, state.free_mib)),
    };
    if let Some(problem) = crate::need::refusal(
        state.free_mib,
        facts.header.cost.memory_kib / 1024,
        facts.len,
    ) {
        return fail(state, problem);
    }
    // The open's own limits use what is free once the vault and the key file are held, as
    // `main` reads it again right before `open_job`.
    state.stage = Stage::Room;
    state.owed += 1;
    Effects::none().ask(Memory, false, |_, free| Msg::Room(free))
}

/// What this computer has free with the copies held: the job's memory limits are worked out from
/// it, and the job starts.
fn room(state: &mut State, free: Option<u32>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    state.owed = state.owed.saturating_sub(1);
    if state.stage != Stage::Room {
        return Effects::none();
    }
    let Some(pick) = state.pick.clone() else {
        return fail(state, Problem::VaultGone);
    };
    let Some(file) = state.held.vault.take() else {
        return fail(state, Problem::VaultGone);
    };
    if !may_load(&cx.view) {
        return fail(state, Problem::RemoveFirst);
    }
    let Some(phrase) = state.pending.phrase.take() else {
        return fail(state, Problem::TypeThePassphrase);
    };
    // A vault just made unlocks with the key file it was made with; else the one chosen.
    let made = state.made_parts.0.take();
    state.used_made = made.is_some();
    let parts = made
        .or_else(|| state.held.parts.take())
        .unwrap_or_else(|| UnlockParts::from(faraday_vault::kdbx::Components::none()));
    state.tried = parts.has_key_file();
    // The file's SHA-256 is public and goes with the open (`Opened::sha`): the rest is dropped.
    let sha = state.held.sha;
    state.held.clear();
    state.held.sha = sha;
    let job = open_job(file, phrase, free, &cx.view.mode).keyed(parts);
    state.free_mib = free.or(state.free_mib);
    state.stage = Stage::Job;
    state.ticket = state.ticket.wrapping_add(1);
    state.running = Some((state.ticket, pick.file));
    Effects::none().job(Job::new(UNLOCK, (state.ticket, job), run).heavy())
}

fn run((ticket, job): (u32, StretchJob), compute: &Compute) -> Msg {
    Msg::Opened(ticket, Box::new(job.run(compute)))
}

/// The job that opens `file` under `passphrase`, with the memory it may take worked out from what
/// the computer has free (`docs/VAULT.md` §2): the bytes the document's structures may take, and
/// for a compressed file what its plaintext may take, each against the same function as the
/// check before it (`need_mib`). A computer that gives no figure leaves the file's own length to
/// decide (`main`'s `open_job`).
pub(crate) fn open_job(
    file: Zeroizing<Vec<u8>>,
    passphrase: faraday_text::secret::SecretText,
    free: Option<u32>,
    mode: &faraday_kernel::Mode,
) -> StretchJob {
    let network = mode.network;
    let Some(free) = free else {
        return StretchJob::open(file, passphrase).with_identities(network);
    };
    const MIB: usize = 1024 * 1024;
    // What is free beside the app: `free` was read after the copy the job holds was made.
    let room = (free as usize)
        .saturating_mul(MIB)
        .saturating_sub(APP_MIB as usize * MIB);
    let budget: Budget = Box::new(move |plain| {
        let need = need_mib(Need::Inflate { plain });
        if need > free { Err(need) } else { Ok(()) }
    });
    // What the parse check counted is also the most the open takes, however much is free.
    let parsed: Parsed = Box::new(move |document, attachments| {
        let need = need_mib(Need::Parse {
            document,
            attachments,
        });
        if need > free {
            Err(need)
        } else {
            Ok(Some(
                (need.saturating_sub(APP_MIB) as usize).saturating_mul(MIB),
            ))
        }
    });
    StretchJob::open_within(file, passphrase, Some(room), Some(budget), Some(parsed))
        .with_identities(network)
}

/// The job's answer. A stale one (the page left, the lock) is dropped and wiped as it drops; one
/// a stick put in meanwhile is refused and gives the made key back; a failed open says why and
/// keeps the key file for another try; an open that worked goes up to the vault area.
fn opened(
    state: &mut State,
    ticket: u32,
    mut stretched: Stretched,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    // Only the answer of the job the page still waits for is taken; Back already ended any other.
    if state.running.is_some_and(|(t, _)| t == ticket) {
        let ran = state.running.take().map(|(_, file)| file);
        if state.stage != Stage::Job || state.pick.as_ref().map(|p| p.file) != ran {
            return Effects::none();
        }
    } else {
        return Effects::none();
    }
    state.stage = Stage::Idle;
    // Only a try that used the made key gives it back (`main`'s `unlock_made`).
    let made = std::mem::take(&mut state.used_made);
    let back = stretched.take_back_parts();
    if !may_load(&cx.view) {
        // The key held is not used up by a try the stick refused, one that would have worked
        // included: moved out of the opened vault before it drops.
        let kept = back.or_else(|| stretched.take_opened_parts());
        if made {
            state.made_parts.0 = kept;
        }
        state.problem = Some(Problem::RemoveFirst);
        return not_opened(state);
    }
    if let Some(e) = stretched.error() {
        if made {
            state.made_parts.0 = back;
        }
        state.problem = Some(match e {
            // What was tried says what to try again.
            Error::Kdbx(faraday_vault::kdbx::Error::Passphrase) => Problem::Wrong {
                key_file: state.tried,
            },
            e => Problem::Stopped(e, state.free_mib),
        });
        return not_opened(state);
    }
    let (Some(pick), key_file) = (state.pick.clone(), state.key_file.as_ref().map(|k| k.file))
    else {
        return Effects::none();
    };
    Effects::none().out(Out::Opened(Box::new(Opened {
        stretched,
        file: pick.file,
        name: pick.name,
        key_file,
        sha: state.held.sha,
    })))
}
