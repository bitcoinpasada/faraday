//! What the codex32 shares feature holds: the worksheet flow, fresh at every begin and wiped at
//! every lock. The correction is the form's, not the flow's (`correct.rs`).

use faraday_kernel::{AtLock, Holds};

use crate::make::Make;
use crate::types::{Begin, Card};

/// The feature's state: the flow, never `Clone` or `Debug`.
pub struct State {
    make: Make,
    /// Whether the worksheet is up: begun by the parent, not yet done, left or locked.
    open: bool,
    /// How many times the worksheet was begun: each begin opens at the top of its page.
    round: u32,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            make: Make::new(Begin::default()),
            open: false,
            round: 0,
        }
    }

    /// The worksheet put away: what it held is dropped, and wipes; the count of begins stays.
    pub(crate) fn reset(&mut self) {
        let round = self.round;
        *self = State::new();
        self.round = round;
    }

    /// The worksheet is ended: the person went Back from its first card, or it handed its flow
    /// over to Add a key's codex32 form. What it held goes (a page left keeps it, A13).
    pub fn discard(&mut self) {
        self.reset();
    }

    /// Which begin of the worksheet this is.
    #[must_use]
    pub fn round(&self) -> u32 {
        self.round
    }

    /// Whether the worksheet is up over its page.
    #[must_use]
    pub fn open(&self) -> bool {
        self.open
    }

    /// Whether the dice column stands: the worksheet is up and the key is made by dice, so the
    /// column keeps the supporting pane's place and the guide is the sheet there.
    #[must_use]
    pub fn keeps_pane(&self) -> bool {
        self.open && self.make.way() == crate::types::Way::Dice && self.make.front().is_some()
    }

    /// The card before the open one, where Back goes: none on the first card, and none once the
    /// key is loaded (the Made card is the end).
    #[must_use]
    pub fn card_before(&self) -> Option<Card> {
        let open = self.make.open()?;
        if !self.open || self.make.locked() {
            return None;
        }
        crate::screen::cards(&self.make)
            .take_while(|&c| c != open)
            .last()
    }

    /// Back goes one card back, rolls and strings kept.
    pub(crate) fn step_back(&mut self) {
        if let Some(card) = self.card_before() {
            self.make.go_back_to(card);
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
        self.open = true;
        self.round = self.round.wrapping_add(1);
    }

    /// The flow replaced by `make`.
    pub(crate) fn put(&mut self, make: Make) {
        self.make = make;
        self.open = true;
        self.round = self.round.wrapping_add(1);
    }
}

impl AtLock for State {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self.make.holds_any(),
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    /// The sheets are masked and the code put away; what was entered stays.
    fn hide(&mut self) {
        self.make.mask();
        self.make.hide_qr();
    }

    fn at_lock(&mut self) {
        self.reset();
    }
}
