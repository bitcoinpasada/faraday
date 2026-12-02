use faraday_core_wallet::{Refusal as ReadRefusal, Wallet};
use faraday_kernel::{AtLock, FileId, Holds, View, Waiting, Wiped, plain_at_lock};
use faraday_pass_field as pass;
use faraday_port::Text;

use crate::Step;

/// What a read of the file came to: the wallet it states (public text only; no private key is
/// held here) or the reader's refusal.
pub struct Done(pub(crate) Result<Wallet, ReadRefusal>);

plain_at_lock!(Done);

/// The flow's own state: the file chosen from Files, the passphrase typed (held only by the
/// passphrase field), and what the read found.
#[derive(AtLock)]
pub struct CoreImport {
    #[lock(public)]
    pub(crate) at: Step,
    #[lock(typed)]
    pub(crate) pass: pass::State,
    /// The file chosen in Files: held while one is chosen, as `main` counted the chosen file.
    #[lock(typed)]
    pub(crate) chosen: Wiped<Option<FileId>>,
    /// The chosen file's name, for the wallet's source and the Your choices line.
    #[lock(session)]
    pub(crate) name: Text,
    #[lock(session)]
    pub(crate) done: Option<Done>,
    /// The chosen file was no longer in Files when its bytes were asked for.
    #[lock(session)]
    pub(crate) gone: bool,
    /// The file's bytes, then the read, on their way.
    #[lock(session)]
    pub(crate) reading: Waiting,
    /// A wallet on its way to the session.
    #[lock(session)]
    pub(crate) adding: Waiting,
}

/// A stick is in the way of secrets: one is listed, or the kernel shows storage attached
/// (`main`'s `refuses_secret`).
pub(crate) fn stick(view: &View<'_>) -> bool {
    let sticks = &view.facts.sticks;
    sticks.attached || !sticks.listed.is_empty()
}

/// The flow's state: the kernel's part and the flow's own.
pub type State = faraday_kernel::Flow<CoreImport>;

impl CoreImport {
    pub(crate) fn new() -> CoreImport {
        CoreImport {
            at: Step::File,
            pass: pass::State::new(pass::Kind::CoreWallet, pass::Where::CoreWallet),
            chosen: Wiped::new(None, |f| Holds::secret(f.is_some()), |f| *f = None),
            name: Text::new(),
            done: None,
            gone: false,
            reading: Waiting::default(),
            adding: Waiting::default(),
        }
    }

    /// Forgets everything chosen, typed and read, and what is on its way: its answers are stale.
    /// The tickets' count goes on.
    pub(crate) fn tidy(&mut self) {
        self.at = Step::File;
        self.pass = pass::State::new(pass::Kind::CoreWallet, pass::Where::CoreWallet);
        *self.chosen = None;
        self.name = Text::new();
        self.done = None;
        self.gone = false;
        self.reading.forget();
        self.adding.forget();
    }

    /// Whether a wallet file is chosen.
    #[must_use]
    pub fn file_chosen(&self) -> bool {
        self.chosen.is_some()
    }

    /// The wallet the read found, where it read.
    pub(crate) fn wallet(&self) -> Option<&Wallet> {
        self.done.as_ref().and_then(|d| d.0.as_ref().ok())
    }

    /// The reader's refusal, where it refused.
    pub(crate) fn refusal(&self) -> Option<&ReadRefusal> {
        self.done.as_ref().and_then(|d| d.0.as_ref().err())
    }
}
