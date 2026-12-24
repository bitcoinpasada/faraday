use faraday_crypto::Zeroizing;
use faraday_kernel::{AtLock, FileId, Holds, Public};
use faraday_keys::UnlockParts;
use faraday_pass_field::{Kind, State as PassField};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::problem::Problem;

/// The vault picked to unlock.
#[derive(Public)]
pub struct Pick {
    /// The vault's file in Files.
    pub file: FileId,
    /// The file's name.
    pub name: Text,
    /// It is the vault just made: Unlock says why it asks (F301).
    pub made: bool,
    /// A flow waits for the vault (VAULT §9): Cancel stands beside Unlock.
    pub waits: bool,
}

/// The key file chosen from Files: its handle and name. Nothing of it is read until Unlock.
#[derive(Public)]
pub struct KeyFile {
    /// The vault's file in Files.
    pub file: FileId,
    /// The file's name.
    pub name: Text,
}

/// A copy opened that is older than one seen since power-on or recorded by an open vault's backup
/// plan, or of the same count with other changes (VAULT §11): the vault area holds it unread until
/// the person answers **Open this copy?**. Counts and a vault's name only, public.
#[derive(Public, PartialEq, Eq)]
pub struct Older {
    /// The count of the copy opened.
    pub mine: u64,
    /// The highest count seen of the vault since power-on.
    pub seen: u64,
    /// The vault whose backup plan records that count; `None` where the copy itself was open.
    pub from: Option<Text>,
}

/// Where an unlock stands between the press and the job's answer.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Nothing is asked.
    Idle,
    /// The press asked what this computer has free.
    Free,
    /// The vault's bytes were asked of Files.
    Vault,
    /// The key file's bytes were asked of Files.
    Key,
    /// What is free was asked again, with the copies held, for the job's limits.
    Room,
    /// The job runs.
    Job,
}

/// What Unlock holds. The passphrase, the copy the job takes, the vault's bytes, the key file's
/// key and the made vault's key are secrets or kept for one: a lock wipes each.
#[derive(AtLock)]
pub struct State {
    /// The passphrase typed. Frozen from the press to the job's end.
    #[lock(kept)]
    pub(crate) pass: PassField,
    /// The passphrase taken at the press, moved into the job.
    #[lock(kept)]
    pub(crate) pending: Pending,
    /// What the press has read so far: the vault's bytes and the chosen key file's key.
    #[lock(kept)]
    pub(crate) held: Held,
    /// The key file's key of the vault just made, kept for its one unlock (F301).
    #[lock(kept)]
    pub(crate) made_parts: MadeParts,
    #[lock(public)]
    pub(crate) pick: Option<Pick>,
    #[lock(public)]
    pub(crate) key_file: Option<KeyFile>,
    /// The names of the files chosen as a key file since the last lock, kept (not wiped by leaving the page;
    /// a lock starts the list again, as `main`'s process did) so that deleting one from a stick takes a hold. RAM only.
    #[lock(public)]
    pub(crate) key_files_used: Vec<Text>,
    #[lock(public)]
    pub(crate) stage: Stage,
    /// Answers asked for and not yet given: no press is taken while one is owed.
    #[lock(public)]
    pub(crate) owed: u8,
    /// The vault a job runs on, until its answer comes (a stale one is dropped).
    #[lock(public)]
    pub(crate) running: Option<(u32, FileId)>,
    /// The last ticket given to a job: each job's answer carries its own, so an abandoned one is
    /// never taken for a later pick's.
    #[lock(public)]
    pub(crate) ticket: u32,
    /// What this computer had free at the press, MiB.
    #[lock(public)]
    pub(crate) free_mib: Option<u32>,
    /// Whether the unlock last started used the made vault's key file's key.
    #[lock(public)]
    pub(crate) used_made: bool,
    /// The pick came by the boot import: a try that does not open tells the import.
    #[lock(public)]
    pub(crate) imported: bool,
    /// Whether the unlock last tried used a key file.
    #[lock(public)]
    pub(crate) tried: bool,
    /// Why the last press stopped.
    #[lock(public)]
    pub(crate) problem: Option<Problem>,
    /// The copy opened is held at **Open this copy?**, until the person answers.
    #[lock(public)]
    pub(crate) older: Option<Older>,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            pass: PassField::new(Kind::Vault, faraday_pass_field::Where::Unlock),
            pending: Pending::default(),
            held: Held::default(),
            made_parts: MadeParts::default(),
            pick: None,
            key_file: None,
            key_files_used: Vec::new(),
            stage: Stage::Idle,
            owed: 0,
            running: None,
            ticket: 0,
            free_mib: None,
            used_made: false,
            imported: false,
            tried: false,
            problem: None,
            older: None,
        }
    }

    /// Whether a press is under way or a job's answer is owed: nothing is typed, picked or
    /// pressed meanwhile.
    pub fn busy(&self) -> bool {
        self.stage != Stage::Idle || self.owed > 0 || self.running.is_some()
    }

    /// The names of the files chosen as a key file since the last lock.
    pub fn key_files_used(&self) -> &[Text] {
        &self.key_files_used
    }

    /// A file of Files was chosen as a key file elsewhere (Create's, an open vault's): its name
    /// joins the list.
    pub fn note_key_file(&mut self, name: Text) {
        if !self.key_files_used.contains(&name) {
            self.key_files_used.push(name);
        }
    }

    /// Whether **Open this copy?** is asked of a vault the import or a backup flow unlocks: over
    /// the page it is on, not Unlock's own.
    pub fn asks_over_a_page(&self) -> bool {
        self.imported && self.older.is_some()
    }

    /// The vault picked, if any.
    pub fn picked(&self) -> Option<&Pick> {
        self.pick.as_ref()
    }

    /// The page is left, or a pick is made: nothing of an earlier try is kept.
    pub(crate) fn drop_all(&mut self) {
        AtLock::at_lock(&mut self.pass);
        self.pending.phrase = None;
        self.held.clear();
        self.made_parts.0 = None;
        self.pick = None;
        self.key_file = None;
        self.stage = Stage::Idle;
        self.tried = false;
        self.used_made = false;
        self.imported = false;
        self.problem = None;
        self.older = None;
    }

    /// The page is left or Back is pressed: as `drop_all`, and a job still running is abandoned at
    /// once (`main`'s Back made its answer stale and ended the busy state); its answer is dropped
    /// by its ticket.
    pub(crate) fn abandon(&mut self) {
        self.drop_all();
        self.running = None;
    }

    /// An unlock ends where it stands, the page kept: what the press read is dropped.
    pub(crate) fn end_press(&mut self) {
        self.pending.phrase = None;
        self.held.clear();
        self.stage = Stage::Idle;
    }
}

/// The passphrase of the unlock, copied at the press and moved into the job.
#[derive(Default, AtLock)]
pub(crate) struct Pending {
    #[lock(typed)]
    pub(crate) phrase: Option<SecretText>,
}

/// What the press has read: the vault's bytes (encrypted, but wiped as every file's copy is) and
/// the chosen key file's key.
#[derive(Default)]
pub(crate) struct Held {
    pub(crate) vault: Option<Zeroizing<Vec<u8>>>,
    pub(crate) parts: Option<UnlockParts>,
    /// The SHA-256 of the vault file read (a public fact: the vault owner records it as a copy
    /// of the vault it opens).
    pub(crate) sha: Option<[u8; 32]>,
}

impl Held {
    pub(crate) fn clear(&mut self) {
        self.vault = None;
        self.parts = None;
        self.sha = None;
    }
}

impl AtLock for Held {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self.parts.is_some() || self.vault.is_some(),
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.clear();
    }
}

/// The key file's key of the vault just made.
#[derive(Default)]
pub struct MadeParts(pub(crate) Option<UnlockParts>);

impl AtLock for MadeParts {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self.0.is_some(),
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.0 = None;
    }
}

impl State {
    /// Whether a made vault's key is held (for a test).
    pub fn holds_made_parts(&self) -> bool {
        self.made_parts.0.is_some()
    }

    /// Whether the page holds what leaving it would lose: a try under way, the question about an
    /// older copy, or something typed.
    #[must_use]
    pub fn in_use(&self) -> bool {
        self.busy() || self.older.is_some() || self.holds_a_secret()
    }

    /// Whether a typed passphrase, its copy, or what the press read is held (for a test).
    pub fn holds_a_secret(&self) -> bool {
        AtLock::holds(&self.pass).typed
            || self.pending.phrase.is_some()
            || AtLock::holds(&self.held).typed
            || self.made_parts.0.is_some()
    }
}

/// Loading a key is allowed now: only once the self-test has passed, and never with a stick in
/// the way (`may_load_keys`, `main`'s `inputs.rs:1095`).
pub(crate) fn may_load(view: &faraday_kernel::View<'_>) -> bool {
    view.facts.may_load_keys()
}
