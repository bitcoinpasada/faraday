use faraday_kernel::{AtLock, Flow, KeyId, Public};

use crate::start::{STARTS, Start};
use crate::steps::Step;
use crate::why::Why;

/// What the person has moved past, besides what the making itself says.
#[derive(Public, Copy, Default, PartialEq, Eq)]
pub(crate) struct Passed {
    pub(crate) length: bool,
    pub(crate) source: bool,
    pub(crate) words: bool,
}

/// The flow's own state: the making, and the cards around it.
#[derive(AtLock)]
pub struct KeyGen {
    /// The entries, the words made, the passphrase pair and the quiz: every secret of the flow.
    #[lock(typed)]
    pub(crate) making: faraday_key_making::State,
    /// The Start card's choice; none until a choice is made (F103).
    #[lock(public)]
    pub(crate) start: Option<Start>,
    #[lock(public)]
    pub(crate) others_open: bool,
    #[lock(public)]
    pub(crate) at: Step,
    #[lock(public)]
    pub(crate) passed: Passed,
    /// The session's answer to the key added is awaited.
    #[lock(public)]
    pub(crate) adding: bool,
    /// The key added, by its handle.
    #[lock(public)]
    pub(crate) key: Option<KeyId>,
    /// The session refused the key; the card says why.
    #[lock(public)]
    pub(crate) failed: Option<Why>,
    /// The device check was asked whether the words may show, and has not answered.
    #[lock(public)]
    pub(crate) revealing: bool,
    /// The ways of adding a key already held are offered: New key opened on its own offers only
    /// the ways of making one.
    #[lock(public)]
    pub(crate) held_offered: bool,
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<KeyGen>;

impl KeyGen {
    /// A flow on the Start card. `asks_passphrase`: the key made is for a wallet's slot and asks
    /// a passphrase; New key on its own does not.
    pub(crate) fn new(asks_passphrase: bool) -> KeyGen {
        KeyGen {
            making: faraday_key_making::State::new(
                asks_passphrase,
                if asks_passphrase {
                    faraday_pass_field::Where::MakeSlot
                } else {
                    faraday_pass_field::Where::NewKey
                },
            ),
            start: None,
            others_open: false,
            at: Step::Start,
            passed: Passed::default(),
            adding: false,
            key: None,
            failed: None,
            revealing: false,
            held_offered: false,
        }
    }

    /// The step open.
    pub fn at_step(&self) -> Step {
        self.at
    }

    /// The Start card's choices this flow offers: making words and making codex32 shares (its
    /// cards are `codex-shares`', which the parent opens on `Out::Codex32`); SLIP-39 making is
    /// open work, and the ways of adding a key already held only where `held_offered`.
    pub fn starts(&self) -> Vec<Start> {
        STARTS
            .iter()
            .copied()
            .filter(|s| match s {
                Start::Make(f) => {
                    matches!(f, faraday_forms::Form::Words | faraday_forms::Form::Codex32)
                }
                Start::Type(_) | Start::Scan => self.held_offered,
            })
            .collect()
    }

    /// The Start card's choice.
    pub fn start(&self) -> Option<Start> {
        self.start
    }

    /// Other forms are open on the Start card.
    pub fn others_open(&self) -> bool {
        self.others_open
    }

    /// The making.
    pub fn making(&self) -> &faraday_key_making::State {
        &self.making
    }

    /// The key added, by its handle.
    pub fn key(&self) -> Option<KeyId> {
        self.key
    }

    /// The session's answer to the key added is awaited.
    pub fn adding(&self) -> bool {
        self.adding
    }

    /// The key is added.
    pub fn locked(&self) -> bool {
        self.making.locked()
    }
}
