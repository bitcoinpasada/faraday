use faraday_crypto::Zeroizing;
use faraday_kernel::{AtLock, FileId, Flow, HoldDone, Holds, Public};
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::file::Error;

use crate::form::Create;

/// What the list holds: Make a new vault, run by the step-flow runner. The list itself is worked
/// out from the session's files.
pub type State = Flow<NewVault>;

/// Make a new vault, a step flow (FLOW-CONTAINER §8). The form holds typed passphrases and the
/// dice rolls, so a lock wipes it; so it does a made file waiting for the Outbox, and the key file
/// drawn for it.
#[derive(AtLock)]
pub struct NewVault {
    #[lock(kept)]
    pub(crate) create: Create,
    #[lock(kept)]
    pub(crate) waiting: Waiting,
    /// The passphrase a vault being made is written under, taken at the press.
    #[lock(kept)]
    pub(crate) pending: Pending,
    /// What this computer says it has free, MiB: `None` while it has not said.
    #[lock(public)]
    pub(crate) free_mib: Option<u32>,
    /// The vault being made: its typed name, and whether a key file is drawn for it.
    #[lock(public)]
    pub(crate) making: Option<Making>,
    /// The hold of Create with a drawn key file was completed (`Ctx::hold`) and its attempt has
    /// not run: the attempt takes it, made or refused, and nothing else does.
    #[lock(session)]
    pub(crate) held_go: Option<HoldDone>,
    /// The hold the make under way took: the key file's one Outbox put takes it. Gone at a
    /// discard, at the put and with the state at a lock.
    #[lock(session)]
    pub(crate) held_make: Option<HoldDone>,
    /// The press of Create waits for the chosen key file's bytes: the ticket of its ask, so that
    /// an answer of an earlier press is dropped (A25).
    #[lock(public)]
    pub(crate) reading: Option<u32>,
    /// The last ticket given.
    #[lock(public)]
    pub(crate) ticket: u32,
    /// Why the last make failed, for the form's line.
    #[lock(public)]
    pub(crate) failed: Option<Error>,
    /// The item that waits for the vault, opened from its page: its public title, where it has
    /// one. The card's chip says "Then:" and goes back to it.
    #[lock(public)]
    pub(crate) then: Option<Option<Text>>,
}

impl NewVault {
    pub(crate) fn new() -> NewVault {
        NewVault {
            create: Create::none(),
            waiting: Waiting::default(),
            pending: Pending::default(),
            free_mib: None,
            making: None,
            held_go: None,
            held_make: None,
            reading: None,
            ticket: 0,
            failed: None,
            then: None,
        }
    }

    /// Whether Create is open.
    pub fn creating(&self) -> bool {
        self.create.form.is_some()
    }

    /// The form, while Create is open.
    pub fn form(&self) -> Option<&crate::form::CreateForm> {
        self.create.form.as_ref()
    }

    /// Whether a vault is being made or its key file is being read: the form takes nothing.
    pub fn busy(&self) -> bool {
        self.making.is_some() || self.reading.is_some()
    }
}

/// A vault being made: public facts of the press.
#[derive(Public)]
pub(crate) struct Making {
    /// The vault's id, drawn with its seal's randomness: the summary's identifier.
    pub(crate) id: [u8; 16],
    /// The name typed.
    pub(crate) typed: Text,
    /// A key file is drawn for it.
    pub(crate) key: bool,
    /// The hold for the key file drawn for it was completed.
    pub(crate) held: bool,
    /// The key file chosen from Files for it: it leaves Files with the vault.
    pub(crate) file: Option<FileId>,
    /// The cost it is made at, fixed at the press.
    pub(crate) cost: faraday_vault::Cost,
}

/// The passphrase of the vault being made, copied at the press and moved into the job when the
/// randomness arrives; a lock, a Cancel or any failure wipes it.
#[derive(Default)]
pub(crate) struct Pending {
    pub(crate) phrase: Option<SecretText>,
    /// The chosen key file's key, for the job that writes the vault under it.
    pub(crate) job_key: Option<faraday_keys::UnlockParts>,
}

impl Pending {
    pub(crate) fn clear(&mut self) {
        self.phrase = None;
        self.job_key = None;
    }
}

impl AtLock for Pending {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self.phrase.is_some() || self.job_key.is_some(),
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

/// A made vault's file, waiting to go to the Outbox after its key file did.
#[derive(Default)]
pub(crate) struct Waiting {
    pub(crate) name: Option<Text>,
    pub(crate) file: Option<Bytes>,
    /// What the vault area is told with the vault: its id, the file's SHA-256 and the key file's
    /// key of a vault made with one, for its one unlock (F301).
    pub(crate) id: [u8; 16],
    pub(crate) sha: [u8; 32],
    pub(crate) parts: Option<faraday_keys::UnlockParts>,
    /// The key file chosen from Files, which leaves Files once the vault is kept.
    pub(crate) chosen: Option<FileId>,
    /// The made vault, kept while the chosen key file is read again from Files for its one unlock
    /// (as `main` read it after the make): it holds no key until that answer.
    pub(crate) made: Option<crate::Made>,
}

impl Waiting {
    pub(crate) fn set(&mut self, name: Text, file: Zeroizing<Vec<u8>>) {
        self.name = Some(name);
        self.file = Some(Bytes::new(file.to_vec()));
    }

    pub(crate) fn clear(&mut self) {
        self.name = None;
        self.file = None;
        self.parts = None;
        self.chosen = None;
        self.made = None;
    }
}

impl AtLock for Waiting {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self.file.is_some() || self.parts.is_some(),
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
