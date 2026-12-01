use faraday_kernel::{AtLock, Gate, Holds, Wiped};
use faraday_keys::Held;
use faraday_keys::vault::VaultId;
use faraday_port::Text;

use crate::fault::Fault;
use crate::restore::Live;

/// A key's paperkey, made when its eye was pressed and held while shown: secret, wiped as it
/// drops. Never `Clone`, never printed.
pub(crate) struct Paperkey {
    pub(crate) vault: VaultId,
    pub(crate) record: usize,
    pub(crate) text: Held<Text>,
}

/// What a lock does to a paperkey on show: counts as a secret on its way, and goes.
fn paperkey_held(p: &Option<Paperkey>) -> Holds {
    Holds::secret(p.is_some())
}

fn paperkey_wipe(p: &mut Option<Paperkey>) {
    *p = None;
}

/// What a lock does to a restore under way: the lines typed and checked are a secret, and go.
fn restore_held(r: &Option<Live>) -> Holds {
    Holds::secret(
        r.as_ref()
            .is_some_and(|l| l.checked() > 0 || !l.typed.is_empty()),
    )
}

fn restore_wipe(r: &mut Option<Live>) {
    if let Some(live) = r.as_mut() {
        live.wipe();
    }
    *r = None;
}

/// What GPG keys hold: the key shown, its paperkey while shown, and a restore under way.
#[derive(AtLock)]
pub struct State {
    /// The paperkey of the key shown, while its eye is open.
    #[lock(kept)]
    pub(crate) paperkey: Wiped<Option<Paperkey>>,
    /// The restore under way: the lines typed and checked.
    #[lock(kept)]
    pub(crate) restore: Wiped<Option<Live>>,
    /// The key shown: its vault and place in it.
    #[lock(public)]
    pub(crate) shown: Option<(VaultId, usize)>,
    /// The gate the eye asked for, waiting for the device check.
    #[lock(public)]
    pub(crate) waiting: Option<Gate>,
    /// The gates asked for so far.
    #[lock(public)]
    pub(crate) gates: u32,
    /// The name each open vault shows, as the restore was begun.
    #[lock(public)]
    pub(crate) names: Vec<(VaultId, Text)>,
    /// The new term chosen for Renew, in years (0: never): spent by a renewal.
    #[lock(public)]
    pub(crate) term: Option<u32>,
    /// The camera was asked for a paperkey's code and has not answered.
    #[lock(public)]
    pub(crate) scanning: bool,
    /// Why the public key chosen was not taken.
    #[lock(public)]
    pub(crate) begin_fault: Option<Fault>,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            paperkey: Wiped::new(None, paperkey_held, paperkey_wipe),
            restore: Wiped::new(None, restore_held, restore_wipe),
            shown: None,
            waiting: None,
            gates: 0,
            names: Vec::new(),
            term: None,
            scanning: false,
            begin_fault: None,
        }
    }

    /// The paperkey is on show.
    pub fn shows_paperkey(&self) -> bool {
        self.paperkey.is_some()
    }

    /// A restore is under way.
    pub fn is_restoring(&self) -> bool {
        self.restore.is_some()
    }

    /// The gate the eye waits on, for the device check to answer.
    pub fn asked(&self) -> Option<Gate> {
        self.waiting
    }
}
