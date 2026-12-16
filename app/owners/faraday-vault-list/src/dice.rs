//! The dice entry's place on Create (`main`'s `vault/dice.rs`). The entry itself, its pad, its
//! word list, its rolls and the roller, is the randomness feature's (`faraday-randomness`'s
//! `DiceEntry`, which holds the rolls as a secret and hands back the words as `Out::Used`); the
//! vault composite hosts it and fills its blocks into the card (`Model::with_dice`). Create holds
//! only which passphrase the entry was opened for and whether it has the keys.

use faraday_dice::Pad;
use faraday_kernel::StepFlow;
use faraday_present::{FlowPress, PressOf};

use crate::form::{Focus, Step};
use crate::{CreatePress, NewVault};

/// Which passphrase the dice entry is open for.
#[derive(Default)]
pub struct Dice {
    open: Option<usize>,
}

impl Dice {
    /// Opens the entry for passphrase `i`.
    pub(crate) fn start(&mut self, i: usize) {
        self.open = Some(i);
    }

    /// Whether the entry is open.
    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Closes the entry.
    pub(crate) fn close(&mut self) {
        self.open = None;
    }
}

/// The dice entry as the card on show has it, for the composite that draws it and sends it keys.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rolling {
    /// The passphrase it is open for.
    pub passphrase: usize,
    /// Typing goes to it, not to the name or a passphrase's box.
    pub focused: bool,
    /// What the unlock cost adds to the words' bits.
    pub cost_bits: f32,
}

impl Rolling {
    /// The press that puts the keys on the rolls.
    #[must_use]
    pub fn on_rolls(&self) -> PressOf<NewVault> {
        FlowPress::Own(CreatePress::Dice(self.passphrase))
    }

    /// A press of the entry, as Create's own.
    #[must_use]
    pub fn press(pad: Pad) -> PressOf<NewVault> {
        FlowPress::Own(CreatePress::Pad(pad))
    }
}

impl NewVault {
    /// Whether the dice entry is open, shown or behind another step.
    #[must_use]
    pub fn dice_open(&self) -> bool {
        self.create.dice.is_open()
    }

    /// The dice entry, while its card is the one on show and no vault is being made.
    #[must_use]
    pub fn rolling(&self) -> Option<Rolling> {
        let passphrase = self.create.dice.open?;
        let form = self.form()?;
        if self.busy() || StepFlow::at(self) != Step::Phrases {
            return None;
        }
        Some(Rolling {
            passphrase,
            focused: self.create.focus == Some(Focus::Dice),
            cost_bits: self.cost_bits(form),
        })
    }
}
