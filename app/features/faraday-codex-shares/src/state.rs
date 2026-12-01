//! What the codex32 shares feature holds: the worksheet flow, fresh at every begin and wiped at
//! every lock. The correction is the form's, not the flow's (`correct.rs`).

use faraday_kernel::{AtLock, Holds};

use crate::make::Make;
use crate::types::Begin;

/// The feature's state: the flow, never `Clone` or `Debug`.
pub struct State {
    make: Make,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            make: Make::new(Begin::default()),
        }
    }

    /// The flow.
    #[must_use]
    pub fn make(&self) -> &Make {
        &self.make
    }

    pub(crate) fn make_mut(&mut self) -> &mut Make {
        &mut self.make
    }

    /// A fresh flow begun as `begin` says; what was held is dropped, and wipes.
    pub(crate) fn begin(&mut self, begin: Begin) {
        self.make = Make::new(begin);
    }

    /// The flow replaced by `make`.
    pub(crate) fn put(&mut self, make: Make) {
        self.make = make;
    }
}

impl AtLock for State {
    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self.make.holds_any(),
            session: false,
            asks_first: None,
        }
    }

    /// The sheets are masked and the code put away; what was entered stays.
    fn hide(&mut self) {
        self.make.mask();
        self.make.hide_qr();
    }

    fn at_lock(&mut self) {
        self.make = Make::new(Begin::default());
    }
}
