use faraday_crypto::Zeroizing;
use faraday_kernel::{AtLock, Holds, View};
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_vault::file::Error;

use crate::form::Create;

/// What the list and Create hold. The form holds typed passphrases and the dice rolls, so a lock
/// wipes it; so it does a made file waiting for the Outbox, and the key file drawn for it.
#[derive(AtLock)]
pub struct State {
    #[lock(kept)]
    pub(crate) create: Create,
    #[lock(kept)]
    pub(crate) waiting: Waiting,
    /// What this computer says it has free, MiB: `None` while it has not said.
    #[lock(public)]
    pub(crate) free_mib: Option<u32>,
    /// The vault being made: its typed name, and whether a key file is drawn for it.
    #[lock(public)]
    pub(crate) making: Option<Making>,
    /// Why the last make failed, for the form's line.
    #[lock(public)]
    pub(crate) failed: Option<Error>,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            create: Create::none(),
            waiting: Waiting::default(),
            free_mib: None,
            making: None,
            failed: None,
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

    /// Whether a vault is being made.
    pub fn busy(&self) -> bool {
        self.making.is_some()
    }
}

/// A vault being made: public facts of the press.
#[derive(Clone, Debug)]
pub(crate) struct Making {
    /// The name typed.
    pub(crate) typed: Text,
    /// A key file is drawn for it.
    pub(crate) key: bool,
}

/// A made vault's file, waiting to go to the Outbox after its key file did.
#[derive(Default)]
pub(crate) struct Waiting {
    pub(crate) name: Option<Text>,
    pub(crate) file: Option<Bytes>,
}

impl Waiting {
    pub(crate) fn set(&mut self, name: Text, file: Zeroizing<Vec<u8>>) {
        self.name = Some(name);
        self.file = Some(Bytes::new(file.to_vec()));
    }

    pub(crate) fn clear(&mut self) {
        self.name = None;
        self.file = None;
    }
}

impl AtLock for Waiting {
    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self.file.is_some(),
            session: false,
            asks_first: None,
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.clear();
    }
}

/// A stick is in the way of a passphrase and of a vault (`may_load_keys`).
pub(crate) fn stick(view: &View<'_>) -> bool {
    view.facts.sticks.attached || !view.facts.sticks.listed.is_empty()
}
