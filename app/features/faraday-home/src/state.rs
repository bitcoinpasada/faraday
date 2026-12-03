use faraday_kernel::AtLock;

use crate::Going;

/// What Home keeps: the flows shown above its lead. Nothing here is a secret, so a lock leaves
/// it (the next build starts over anyway).
#[derive(AtLock)]
pub struct State {
    /// The flows shown above the lead.
    #[lock(public)]
    shown: Vec<Going>,
}

impl State {
    pub(crate) fn new() -> State {
        State { shown: Vec::new() }
    }

    /// The flows shown above the lead.
    pub fn shown(&self) -> &[Going] {
        &self.shown
    }

    pub(crate) fn flow_shown(&mut self, going: Going, shown: bool) {
        self.shown.retain(|g| *g != going);
        if shown {
            self.shown.push(going);
        }
    }
}
