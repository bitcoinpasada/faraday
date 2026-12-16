//! What Home keeps, and the facts its lookups read: the system's, with what Home keeps. `update`
//! and `present` both read them here (spec 01 §5: a `present` module never names `update`).

use faraday_kernel::{AtLock, View};
use faraday_port::Text;

use crate::checks::Facts;

#[derive(AtLock)]
/// What Home keeps: nothing here is a secret, and nothing is kept in a file (§5.1): the
/// checklist is read live from the facts each time Home is drawn.
pub struct State {
    /// BitLocker is on on the system drive, as last read.
    #[lock(public)]
    pub(crate) bitlocker_on: bool,
    /// The items of concern let through until the app is closed, by id.
    #[lock(public)]
    pub(crate) let_through: Vec<Text>,
    /// The person said they have the other encryption product's rescue disk or password.
    #[lock(public)]
    pub(crate) rescue_confirmed: bool,
    /// The restart from the stick was tried and did not happen.
    #[lock(public)]
    pub(crate) stick_restart_failed: bool,
    /// The attached stick's boot partition against the release, as Make judges it.
    #[lock(public)]
    pub(crate) boot: Option<crate::checks::BootLine>,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            bitlocker_on: false,
            let_through: Vec::new(),
            rescue_confirmed: false,
            stick_restart_failed: false,
            boot: None,
        }
    }

    /// The facts Home's lookups read: the system's, with what Home keeps; none before this
    /// computer is read.
    pub(crate) fn facts<'a>(&'a self, view: &'a View<'_>) -> Option<Facts<'a>> {
        let system = &view.facts.system;
        let computer = system.computer.as_ref()?;
        Some(Facts {
            computer,
            disks: &system.disks,
            concerns: &system.concerns,
            let_through: &self.let_through,
            bitlocker_on: self.bitlocker_on,
            other_open: system.other_encryption.is_some() && !self.rescue_confirmed,
            stick_restart_failed: self.stick_restart_failed,
        })
    }
}
