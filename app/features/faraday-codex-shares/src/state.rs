//! What the codex32 shares feature holds: the worksheet flow, fresh at every begin and wiped at
//! every lock. The correction is the form's, not the flow's (`correct.rs`).

use faraday_kernel::reveal::{Answer, Reveal};
use faraday_kernel::{AtLock, Gate, Holds, NoStick};

use crate::make::Make;
use crate::types::{Begin, Card};

/// What the worksheet is put away for, once the person says its entries may go.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum Leaves {
    /// Its Cancel: New key's flow is over.
    Cancel,
    /// Back from its first card, to New key's Start, or New key asked for another way, which the
    /// parent opens.
    Back,
}

/// The feature's state: the flow, never `Clone` or `Debug`.
pub struct State {
    make: Make,
    /// The Eye's ask of the device check: masked values show again only on its answer.
    reveal: Reveal<()>,
    /// Whether the worksheet is up: begun by the parent, not yet done, left or locked.
    open: bool,
    /// How many times the worksheet was begun: each begin opens at the top of its page.
    round: u32,
    /// The ask before entries are lost is up, and what they would go for.
    asks: Option<Leaves>,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            make: Make::new(Begin::default()),
            reveal: Reveal::new(0),
            open: false,
            round: 0,
            asks: None,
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

    /// Whether the worksheet holds entries its key is not loaded from yet, which putting it away
    /// would lose (`main`'s `keygen_holds_entries`).
    #[must_use]
    pub fn holds_entries(&self) -> bool {
        self.open && self.make.entered_any() && !self.make.locked()
    }

    /// Whether the ask before the entries are lost is up.
    #[must_use]
    pub fn asking(&self) -> bool {
        self.asks.is_some()
    }

    /// The ask is of a Cancel that goes back to Make a new wallet, whose slot the worksheet is for.
    pub(crate) fn cancels_to_wallet(&self) -> bool {
        self.asks == Some(Leaves::Cancel) && self.make.for_wallet()
    }

    /// The ask is put away unanswered, the entries kept.
    pub fn keep(&mut self) {
        self.asks = None;
    }

    /// Puts the worksheet away for `leaves`: at once where nothing is entered, else the ask comes
    /// up. Whether it went.
    pub(crate) fn leave(&mut self, leaves: Leaves) -> bool {
        if self.holds_entries() {
            self.asks = Some(leaves);
            return false;
        }
        self.reset();
        true
    }

    /// The person's Discard: what the worksheet held goes. What it was put away for, none where
    /// nothing was asked.
    pub(crate) fn sure(&mut self) -> Option<Leaves> {
        let leaves = self.asks.take()?;
        self.reset();
        Some(leaves)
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

    /// Whether the worksheet is up on its identifier, whose box takes its keys by its own route.
    #[must_use]
    pub fn identifying(&self) -> bool {
        self.open && !self.asking() && self.make.identifying()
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

    /// The worksheet to change: a roll, a typed character, a draw, a press. Only with the proof
    /// that no stick is in, so nothing is entered or made with one (SECURITY-MODEL).
    pub(crate) fn make_mut(&mut self, _: NoStick<'_>) -> &mut Make {
        &mut self.make
    }

    /// The session loaded the set's key: the flow locks.
    pub(crate) fn lock_made(&mut self) {
        self.make.set_locked();
    }

    /// The session refused the set's key.
    pub(crate) fn refused(&mut self, refusal: faraday_keys::Refusal) {
        self.make.refused(refusal);
    }

    /// The Eye pressed: shown values are masked, and masked ones ask the device check, whose
    /// gate goes out as the feature's reveal ask. Only with the proof that no stick is in.
    pub(crate) fn eye(&mut self, _: NoStick<'_>) -> Option<Gate> {
        if !self.make.eye_offered() {
            return None;
        }
        if self.make.masked() {
            return self.reveal.press(());
        }
        self.reveal.hide();
        self.make.mask_values();
        None
    }

    /// The device check's answer: the values show again where it answers the Eye's ask.
    pub(crate) fn revealed(&mut self, answer: Answer) {
        if self.reveal.answer(answer).is_some() {
            self.make.unmask();
        }
    }

    /// A fresh flow begun as `begin` says; what was held is dropped, and wipes.
    pub(crate) fn begin(&mut self, begin: Begin) {
        self.reveal.forget();
        self.asks = None;
        self.make = Make::new(begin);
        self.open = true;
        self.round = self.round.wrapping_add(1);
    }

    /// The flow replaced by `make`.
    pub(crate) fn put(&mut self, make: Make) {
        self.reveal.forget();
        self.asks = None;
        self.make = make;
        self.open = true;
        self.round = self.round.wrapping_add(1);
    }
}

impl AtLock for State {
    // No passphrase field.
    // A stick arrived: the values are masked, the code put away and the Eye's ask dropped, so
    // no answer that comes later shows them (SECURITY-MODEL).
    fn stick_arrived(&mut self) {
        self.reveal.forget();
        self.make.mask();
        self.make.hide_qr();
    }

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
        self.reveal.hide();
        self.make.mask();
        self.make.hide_qr();
    }

    fn at_lock(&mut self) {
        self.reset();
    }
}
