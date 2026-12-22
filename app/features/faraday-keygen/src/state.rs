use faraday_kernel::reveal::Reveal;
use faraday_kernel::{AtLock, Flow, KeyId, Public};

use crate::start::Start;
use crate::steps::{MADE, SHARES, Step};
use crate::why::Why;

/// What the person has moved past, besides what the making itself says.
#[derive(Public, Copy, Default, PartialEq, Eq)]
pub(crate) struct Passed {
    pub(crate) length: bool,
    pub(crate) source: bool,
    pub(crate) check: bool,
    pub(crate) words: bool,
}

/// What Your choices reads on the result card of what went with the making: counts alone.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) struct Ended {
    /// The entries in and the entries needed.
    pub(crate) entered: (usize, usize),
    /// How many cautions the entries had.
    pub(crate) cautions: u8,
    /// The shares the key was dealt as.
    pub(crate) shares: Option<u8>,
    /// The quiz was skipped.
    pub(crate) skipped: bool,
}

/// What the flow's reveal opens: the words made (Key and Words).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shows {
    /// The words made.
    Words,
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
    /// The result card is open: the entries, the words, the shares and the quiz are gone, and
    /// no card before it opens again.
    #[lock(public)]
    pub(crate) ended: Option<Ended>,
    /// The sample Practice added in place of the key made, once it is added.
    #[lock(public)]
    pub(crate) handed: Option<faraday_kernel::Handout>,
    /// The session refused the key; the card says why.
    #[lock(public)]
    pub(crate) failed: Option<Why>,
    /// The words' reveal: on screen only once the device check answered
    /// its own ask.
    #[lock(shown)]
    pub(crate) reveal: Reveal<Shows>,
    /// The ways of adding a key already held are offered: New key opened on its own offers only
    /// the ways of making one; opened for a wallet's slot it offers them too.
    #[lock(public)]
    pub(crate) held_offered: bool,
    /// The key is made for Make a new wallet's single key backed up as codex32 shares: Start is
    /// answered Make codex32 shares, the one way of making it offered, beside the ways of adding
    /// a key already held.
    #[lock(public)]
    pub(crate) codex32_slot: bool,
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
            ended: None,
            handed: None,
            failed: None,
            reveal: Reveal::new(0),
            held_offered: false,
            codex32_slot: false,
        }
    }

    /// The step open.
    pub fn at_step(&self) -> Step {
        self.at
    }

    /// The Start card's choices this flow offers: making words and making codex32 shares (its
    /// cards are `codex-shares`', which the parent opens on `Out::Codex32`); making SLIP-39
    /// shares on a flow of its own, never for a wallet's slot; and the ways of adding a key already held only where `held_offered`.
    pub fn starts(&self) -> Vec<Start> {
        use faraday_forms::Form;
        let mut starts = Vec::with_capacity(2 * Form::ALL.len() + 1);
        // A slot whose Backup card chose codex32 shares makes its key that one way, and takes
        // every key you have (F240, `main`'s `starts_with`).
        starts.extend(
            Form::ALL
                .into_iter()
                .filter(|f| match f {
                    Form::Codex32 => true,
                    Form::Words | Form::Slip39 => !self.codex32_slot,
                    _ => false,
                })
                .map(Start::Make),
        );
        if self.held_offered {
            starts.push(Start::Scan);
            starts.extend(Form::ALL.into_iter().map(Start::Type));
        }
        starts.sort_by_key(|s| s.rank());
        starts
    }

    /// The cards of the key being made, in order.
    pub(crate) fn order(&self) -> &'static [Step] {
        if self.making.shares() { &SHARES } else { &MADE }
    }

    /// The step that adds the key, past which Back does not go once it is added: Lock in's, or
    /// the quiz's for SLIP-39 shares.
    pub(crate) fn adds_at(&self) -> Step {
        if self.making.shares() {
            Step::Quiz
        } else {
            Step::Key
        }
    }

    /// The key is made for Make a new wallet's single key backed up as codex32 shares.
    pub fn codex32_slot(&self) -> bool {
        self.codex32_slot
    }

    /// Whether the step's press draws the system's randomness: the Enter step of SLIP-39
    /// shares, whose Next deals the set (`docs/OWN-RANDOMNESS.md` §8.1 row 2).
    #[must_use]
    pub fn draws_at_press(&self) -> bool {
        self.making.shares() && self.at == Step::Enter && !self.making.locked()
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

    /// Whether the words are on screen: made, and either made from entries on the screen or the
    /// device check answered this flow's own ask.
    pub fn words_shown(&self) -> bool {
        self.making.made() && (!self.making.words_behind_eye() || self.reveal.is_open(Shows::Words))
    }

    /// The word at `place`, lent to the drawing only while the words show and no stick is in.
    pub(crate) fn word(
        &self,
        place: usize,
        view: &faraday_kernel::View<'_>,
    ) -> Option<&'static str> {
        let free = view.facts.no_stick()?;
        if self.words_shown() {
            self.making.word(place, free)
        } else {
            None
        }
    }
}
