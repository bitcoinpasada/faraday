//! Export for KeePass (`main`'s `vault/stretch.rs` `kdbx_start`, `kdbx_written`,
//! `kdbx_check_start` and `export_checked`, the prompt of `vault/screen.rs`): an entry's page
//! offers it. The entry goes into a new KeePass file sealed under a passphrase typed twice, the
//! file is put in the Outbox beside any file of its name (never over one), and the file is then
//! offered one check: the passphrase typed once more opens it, or the check is skipped.
//!
//! The passphrase is held only by `pass_field`. The stretch (two Argon2id runs at the first
//! memory step) is costly work on a job; the randomness for the file and its entries is one
//! `Draw` of the session, never collected passively. The file written is held (wiping) only
//! until the check ends: it is dropped at Skip, at Cancel and at a lock. A prompt off its entry's
//! page is kept, its eye shut, until a lock (A13): it is drawn and takes keys only there.

use faraday_crypto::Zeroizing;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{Admit, Draw, NoRandomness, PublicFile, PutOutbox};
use faraday_kernel::{AtLock, Ctx, Effects, FileId, Holds, Job, JobKind};
use faraday_keys::Refusal;
use faraday_keys::job::{KdbxJob, StretchJob, Stretched};
use faraday_keys::vault::SEAL_RANDOM_LEN;
use faraday_pass_field::{Kind, State as PassField};
use faraday_port::ask::Memory as AskMemory;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_strings::Strings;
use faraday_text::Text;
use faraday_vault::Cost;
use faraday_vault::file::{Error, LANES, STEPS_KIB};
use faraday_vault::kdbx::Error as Kdbx;
use faraday_vault::records::{field, kind};

use crate::said::Said;
use crate::{Msg, Out, State};

/// The job that seals the file.
pub const EXPORT: JobKind = JobKind("vault-contents.export");
/// The job that opens the file once more.
pub const EXPORT_CHECK: JobKind = JobKind("vault-contents.export-check");

/// The fewest characters of the passphrase a file is sealed under.
const MIN_CHARS: usize = 8;

/// The bytes one draw gives: the new vault's identifier, its seal, and the identifiers of the
/// entry and its group.
const DRAW_LEN: usize = 16 + SEAL_RANDOM_LEN + 32;

/// The cost a KeePass export is sealed at, and so the check opens it at: the first memory step;
/// passes and lanes are the format's.
const COST: Cost = Cost {
    memory_kib: STEPS_KIB[0],
    passes: 3,
    lanes: LANES,
};

/// What the file is called in the Outbox before a number is put after it.
fn file_name(s: &Strings) -> Text {
    Text::formatted(format_args!("{}.kdbx", s.kdbx_export_file))
}

/// What an entry titled `title` is called in a file out of Faraday: the title BIP-85 gives a
/// password it puts into a vault names the key it came from and its index, so out of the vault
/// the password is "Password"; any other title goes as it is.
pub(crate) fn out_title<'a>(title: &'a str, s: &'static Strings) -> &'a str {
    let mut parts = s.bip85_bip_85_index.split("{}");
    let (head, sep) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let bip85 = [s.bip85_app_base64, s.bip85_app_base85]
        .into_iter()
        .any(|app| {
            title
                .strip_prefix(head)
                .and_then(|t| t.strip_prefix(app))
                .is_some_and(|t| t.starts_with(sep))
        });
    if bip85 { s.bip85_password_out } else { title }
}

/// The first of `name`, `stem-2.ext`, `stem-3.ext`… that no file in `taken` is called (letters of
/// either case), so that a file put in the Outbox goes beside the one waiting there, which may be
/// a sealed vault, and never over it.
pub(crate) fn free_among(taken: &[&str], name: &str) -> Text {
    let is_taken = |n: &str| taken.iter().any(|t| t.eq_ignore_ascii_case(n));
    if !is_taken(name) {
        return Text::of(name);
    }
    let (stem, ext) = match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    };
    let mut n: u32 = 2;
    loop {
        let beside = format!("{stem}-{n}{ext}"); // public text: a label, a file name and the public descriptor
        if !is_taken(&beside) {
            return Text::of(&beside);
        }
        n = n.saturating_add(1);
    }
}

/// Why the prompt does not go on, as a fact: worded where it is drawn.
pub(crate) enum Why {
    /// The passphrase is under the fewest characters.
    Short,
    /// The session gave no randomness.
    NoRandomness,
    /// The vault or the entry changed while the draw waited: nothing was made.
    Changed,
    /// The check did not open the file: the wrong passphrase.
    Wrong,
    /// The vault crate refused.
    Failed(Error),
}

impl Why {
    pub(crate) fn words(&self, s: &'static Strings) -> Text {
        match self {
            Why::Short => Text::of(s.vaults_a_passphrase),
            Why::NoRandomness => Text::of(s.no_randomness),
            Why::Changed => Text::of(s.vault_save_changed),
            Why::Wrong => Text::of(s.check_made_failed),
            Why::Failed(e) => faraday_present::vault_export_error(e, s),
        }
    }
}

/// Which step the prompt is at.
pub(crate) enum Step {
    /// The passphrase typed twice, for the file.
    Seal,
    /// The file written, held until the check ends, and the passphrase typed once more.
    Check(Zeroizing<Vec<u8>>),
}

/// The prompt over the entry's page. It has no `Clone` and no `Debug`: it holds a passphrase and
/// the file written.
pub(crate) struct Prompt {
    pub(crate) vault: faraday_keys::vault::VaultId,
    pub(crate) record: usize,
    /// The entry's title: with the place, which entry it is.
    pub(crate) title: Text,
    pub(crate) step: Step,
    pub(crate) pass: PassField,
    pub(crate) error: Option<Why>,
}

/// What a draw, a job or a write is waiting for.
enum Stage {
    /// The randomness, asked at the version of the vault the prompt was answered at.
    Draw(u64),
    /// The file is being sealed.
    Make,
    /// The file is being put in the Outbox, under this name.
    Put(Text),
    /// The free memory, asked before the file is opened again.
    Free,
    /// The file is being opened again.
    Check,
}

struct Wait {
    ticket: u32,
    stage: Stage,
}

/// What a person sees while a step works.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Working {
    Sealing,
    Opening,
}

/// The export's state: the prompt up and the step under way.
#[derive(Default)]
pub(crate) struct Exports {
    pub(crate) prompt: Option<Prompt>,
    ticket: u32,
    wait: Option<Wait>,
}

impl Exports {
    /// Whether a step is waiting for an answer.
    pub(crate) fn busy(&self) -> bool {
        self.wait.is_some()
    }

    /// What is under way, for the prompt to say.
    pub(crate) fn working(&self) -> Option<Working> {
        match self.wait.as_ref()?.stage {
            Stage::Draw(_) | Stage::Make | Stage::Put(_) => Some(Working::Sealing),
            Stage::Free | Stage::Check => Some(Working::Opening),
        }
    }

    /// Whether the file written is held (for a test of the wipe).
    #[cfg(test)]
    pub(crate) fn holds_file(&self) -> bool {
        self.prompt
            .as_ref()
            .is_some_and(|p| matches!(p.step, Step::Check(_)))
    }

    fn begin(&mut self, stage: Stage) -> u32 {
        self.ticket = self.ticket.wrapping_add(1);
        self.wait = Some(Wait {
            ticket: self.ticket,
            stage,
        });
        self.ticket
    }

    fn take(&mut self, ticket: u32) -> Option<Stage> {
        self.wait.take_if(|w| w.ticket == ticket).map(|w| w.stage)
    }

    /// Everything goes, the passphrase and the file with it; an answer that comes finds no step.
    pub(crate) fn drop_all(&mut self) {
        let ticket = self.ticket;
        *self = Exports::default();
        self.ticket = ticket;
    }

    /// What waits for an answer for a prompt not on show is let go, as `main` made the job
    /// stale: the answer finds no step and nothing is written. A write already begun stays.
    fn let_go(&mut self) {
        let writing = matches!(self.wait.as_ref().map(|w| &w.stage), Some(Stage::Put(_)));
        if !writing {
            self.wait = None;
        }
    }

    /// The records of vault `id` moved, or it closed: a prompt that names one of them by its
    /// place goes, with what was typed and the file it holds.
    pub(crate) fn drop_vault(&mut self, id: faraday_keys::vault::VaultId) {
        if self.prompt.as_ref().is_some_and(|p| p.vault == id) {
            self.prompt = None;
            self.let_go();
        }
    }

    /// The eye of the passphrase closes; what was typed stays.
    pub(crate) fn hide(&mut self) {
        if let Some(p) = self.prompt.as_mut() {
            AtLock::hide(&mut p.pass);
        }
    }
}

impl AtLock for Exports {
    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self
                .prompt
                .as_ref()
                .is_some_and(|p| AtLock::holds(&p.pass).typed),
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    fn hide(&mut self) {
        Exports::hide(self);
    }

    fn stick_arrived(&mut self) {
        if let Some(p) = self.prompt.as_mut() {
            AtLock::stick_arrived(&mut p.pass);
        }
    }

    fn at_lock(&mut self) {
        self.drop_all();
    }
}

/// After every message and notice: the prompt is on show only on its entry's own page. Off it,
/// it is kept with what was typed, its eye shut, until a lock (A13), and a step waiting for an
/// answer is let go: the person presses Seal and export, or Check, again on coming back.
pub(crate) fn settle(state: &mut State) {
    if state.export.prompt.is_some() && !state.export_shown() {
        state.export.hide();
        state.export.let_go();
    }
}

/// An entry's title, empty where it has none; `None` for a record that is no entry.
pub(crate) fn title_of(r: Option<faraday_keys::vault::RecordView<'_>>) -> Option<Text> {
    r.filter(|r| r.kind() == kind::ENTRY)
        .map(|r| Text::of(r.public_text(field::TITLE).unwrap_or("")))
}

/// "Export for KeePass" on an entry's page: the prompt for the passphrase, typed twice.
pub(crate) fn open(state: &mut State, cx: &Ctx<'_>) {
    let (Some(vault), Some(record)) = (state.shown(), state.place.item) else {
        return;
    };
    // A prompt kept off another entry's page is replaced (one prompt at a time); a step under
    // way is let end first.
    if state.export.busy()
        || state.export_shown()
        || state.forms.form.is_some()
        || state.sheet_is_up()
        || state.place.covered
        || state.prompt_shown()
    {
        return;
    }
    let Some(title) = title_of(cx.view.vaults.open().records(vault).get(record)) else {
        return;
    };
    state.hide_secrets();
    state.export.prompt = Some(Prompt {
        vault,
        record,
        title,
        step: Step::Seal,
        pass: PassField::pair(Kind::Kdbx, faraday_pass_field::Where::Export),
        error: None,
    });
}

/// A press on a box or the eye of the prompt's fields.
pub(crate) fn pass(state: &mut State, press: faraday_pass_field::Press, cx: &Ctx<'_>) {
    if state.export.busy() {
        return;
    }
    if let Some(p) = state.export.prompt.as_mut() {
        let _ = faraday_pass_field::update(&mut p.pass, faraday_pass_field::Msg::Press(press), cx);
    }
}

/// A key typed while the prompt is up: Enter goes from the first of two boxes to the second and
/// elsewhere goes on, every other key is the field's.
pub(crate) fn typed(
    state: &mut State,
    key: Key,
    by: faraday_pass_field::By,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let first_of_two = state
        .export
        .prompt
        .as_ref()
        .is_some_and(|p| p.pass.is_pair() && !p.pass.on_again());
    if key == Key::Enter && !first_of_two {
        return go(state, cx);
    }
    if state.export.busy() {
        return Effects::none();
    }
    let key = if key == Key::Enter { Key::Tab } else { key };
    if let Some(p) = state.export.prompt.as_mut() {
        let _ = faraday_pass_field::update(&mut p.pass, faraday_pass_field::Msg::Key(key, by), cx);
    }
    Effects::none()
}

/// Skip at the check, Cancel at the passphrase: the prompt and what it holds go. A step under
/// way is let end.
pub(crate) fn cancel(state: &mut State) {
    if !state.export.busy() {
        state.export.prompt = None;
    }
}

/// The press of Seal and export, or of Check.
pub(crate) fn go(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.export.busy() || !crate::loading::may_load(&cx.view) {
        return Effects::none();
    }
    let Some(p) = state.export.prompt.as_mut() else {
        return Effects::none();
    };
    match &p.step {
        Step::Seal => {
            // A passphrase made here is typed twice: a press with the two differing does nothing.
            if p.pass.differ() {
                return Effects::none();
            }
            if p.pass.secret().as_str().chars().count() < MIN_CHARS {
                p.error = Some(Why::Short);
                return Effects::none();
            }
            p.error = None;
            let version = cx.view.vaults.open().version(p.vault);
            let ticket = state.export.begin(Stage::Draw(version));
            Effects::none().change(
                Draw {
                    what: "vault export",
                    n: DRAW_LEN,
                },
                ticket,
                Msg::ExportDrew,
            )
        }
        Step::Check(_) => {
            if p.pass.is_empty() {
                return Effects::none();
            }
            p.error = None;
            let ticket = state.export.begin(Stage::Free);
            Effects::none().ask(AskMemory, ticket, Msg::ExportFree)
        }
    }
}

/// What this computer has free: the file is opened again within it (`main`'s `open_job`). A stick
/// put in meanwhile stops the check, and what was typed stays for another press.
pub(crate) fn free(
    state: &mut State,
    ticket: u32,
    free: Option<u32>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(Stage::Free) = state.export.take(ticket) else {
        return Effects::none();
    };
    if !crate::loading::may_load(&cx.view) {
        return Effects::none();
    }
    let Some(p) = state.export.prompt.as_mut() else {
        return Effects::none();
    };
    let Step::Check(file) = &p.step else {
        return Effects::none();
    };
    // The file is copied into the job and the typed text moves into it: both wipe with the job;
    // the prompt keeps the file for another try.
    let file = Zeroizing::new(file.to_vec());
    let passphrase = p.pass.take();
    let job = match free {
        None => StretchJob::open(file, passphrase),
        Some(free) => {
            let (room, budget, parsed) = faraday_present::vault_open::limits(free);
            StretchJob::open_within(file, passphrase, Some(room), Some(budget), Some(parsed))
        }
    };
    let ticket = state.export.begin(Stage::Check);
    Effects::none().job(Job::new(EXPORT_CHECK, (job, ticket), check).heavy())
}

/// Costs an Argon2id run, the file's own, and a parse of its contents.
fn check((job, ticket): (StretchJob, u32), c: &Compute) -> Msg {
    Msg::ExportChecked(ticket, Box::new(job.run(c)))
}

/// The session's randomness: the job is made of it and the selected entry, as it is now.
pub(crate) fn drew(
    state: &mut State,
    ticket: u32,
    drew: Result<Bytes, NoRandomness>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(Stage::Draw(version)) = state.export.take(ticket) else {
        return Effects::none();
    };
    let Some(p) = state
        .export
        .prompt
        .as_mut()
        .filter(|p| matches!(p.step, Step::Seal))
    else {
        return Effects::none();
    };
    let bytes = match drew {
        Ok(bytes) if bytes.expose().len() >= DRAW_LEN => bytes,
        _ => {
            p.error = Some(Why::NoRandomness);
            return Effects::none();
        }
    };
    let s = &faraday_strings::EN;
    let store = cx.view.vaults.open();
    // The entry must still be the one the person asked for.
    let title = store
        .records(p.vault)
        .get(p.record)
        .filter(|r| r.kind() == kind::ENTRY && store.version(p.vault) == version)
        .map(|r| r.public_text(field::TITLE).unwrap_or(s.vaults_entry));
    let Some(title) = title else {
        p.error = Some(Why::Changed);
        return Effects::none();
    };
    let b = bytes.expose();
    let mut id = [0u8; 16];
    id.copy_from_slice(&b[..16]);
    let mut seal = Zeroizing::new([0u8; SEAL_RANDOM_LEN]);
    seal.copy_from_slice(&b[16..16 + SEAL_RANDOM_LEN]);
    let mut uuids = [0u8; 32];
    uuids.copy_from_slice(&b[16 + SEAL_RANDOM_LEN..DRAW_LEN]);
    let title = out_title(title, s);
    let outbox = cx.view.session.outbox();
    let taken: Vec<&str> = outbox.iter().map(|f| f.name.as_str()).collect();
    let name = free_among(&taken, file_name(s).as_str());
    let Some(job) = store.kdbx_job(
        (p.vault, p.record),
        title,
        (id, s.vaults_vault, cx.view.clock.checked()),
        p.pass.job_copy(),
        COST,
        seal,
        uuids,
    ) else {
        p.error = Some(Why::Changed);
        return Effects::none();
    };
    drop(bytes);
    let ticket = state.export.begin(Stage::Make);
    Effects::none().job(Job::new(EXPORT, (job, name, ticket), make).heavy())
}

/// What the sealing job gives: the file, encrypted and so public, or why there is none.
pub struct ExportMade {
    pub(crate) file: Result<Vec<u8>, Error>,
    pub(crate) name: Text,
}

/// Costs two Argon2id runs and a document write ([`KdbxJob::run`]).
fn make((job, name, ticket): (KdbxJob, Text, u32), c: &Compute) -> Msg {
    Msg::ExportMade(
        ticket,
        Box::new(ExportMade {
            file: job.run(c),
            name,
        }),
    )
}

/// The file made: put in the Outbox as it is, sealed, and offered the check; or the reason there
/// is none.
pub(crate) fn made(state: &mut State, ticket: u32, made: ExportMade) -> Effects<Msg, Out> {
    let Some(Stage::Make) = state.export.take(ticket) else {
        return Effects::none();
    };
    let ExportMade { file, name } = made;
    // The prompt it was made for is gone: nothing is put.
    if state.export.prompt.is_none() {
        return Effects::none();
    }
    match file {
        Ok(file) => {
            // The prompt becomes the check: the passphrase typed once more, the eye closed.
            if let Some(p) = state
                .export
                .prompt
                .as_mut()
                .filter(|p| matches!(p.step, Step::Seal))
            {
                p.step = Step::Check(Zeroizing::new(file.clone()));
                p.pass = PassField::new(Kind::Kdbx, faraday_pass_field::Where::Export);
                p.error = None;
            }
            let ticket = state.export.begin(Stage::Put(name.clone()));
            Effects::none().change(
                PutOutbox {
                    name,
                    bytes: Bytes::new(file),
                    admit: Admit::Public(PublicFile::Sealed),
                },
                ticket,
                Msg::ExportPut,
            )
        }
        Err(why) => {
            if let Some(p) = state.export.prompt.as_mut() {
                p.error = Some(Why::Failed(why));
            }
            Effects::none()
        }
    }
}

/// The Outbox's answer: the file waits for the stick, or it could not be put there and there is
/// nothing to check.
pub(crate) fn put(
    state: &mut State,
    ticket: u32,
    done: Result<FileId, Refusal>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(Stage::Put(name)) = state.export.take(ticket) else {
        return Effects::none();
    };
    match done {
        Ok(_) => Effects::none().note(Said::Exported {
            name,
            medium: cx.view.facts.medium,
        }),
        Err(_) => {
            state.export.prompt = None;
            Effects::none().note(Said::ExportNotPut)
        }
    }
}

/// The check's answer: the file opened, and what was read wipes as it drops, or it did not and
/// the person may try again or skip.
pub(crate) fn checked(state: &mut State, ticket: u32, stretched: Stretched) -> Effects<Msg, Out> {
    let Some(Stage::Check) = state.export.take(ticket) else {
        return Effects::none();
    };
    let error = stretched.error();
    drop(stretched);
    let Some(p) = state
        .export
        .prompt
        .as_mut()
        .filter(|p| matches!(p.step, Step::Check(_)))
    else {
        return Effects::none();
    };
    match error {
        None => {
            state.export.prompt = None;
            Effects::none().note(Said::ExportChecked)
        }
        // Only a wrong passphrase is "did not open"; a refusal for lack of memory, or any other,
        // says what it is.
        Some(Error::Kdbx(Kdbx::Passphrase)) => {
            p.error = Some(Why::Wrong);
            Effects::none()
        }
        Some(e) => {
            p.error = Some(Why::Failed(e));
            Effects::none()
        }
    }
}
