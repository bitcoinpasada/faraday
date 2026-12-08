//! The read view the owner's `present` maps to a kit model.

use faraday_kernel::View;
use faraday_text_field::Edit;

use crate::kind::Kind;
use crate::state::{State, Which};

/// One field of the part, as its owner's `present` reads it.
pub struct Read<'s> {
    state: &'s State,
    which: Which,
    typing: bool,
    practice: bool,
    stick: bool,
}

impl State {
    /// The view of field `which`; `typing` is false while a stick is in the way, and the field
    /// then takes no typing; Practice and the stick are `view`'s.
    pub fn read(&self, which: Which, typing: bool, view: &View<'_>) -> Read<'_> {
        Read {
            state: self,
            which,
            typing,
            practice: view.mode.practice,
            stick: view.facts.stick_in(),
        }
    }
}

impl<'s> Read<'s> {
    fn text(&self) -> &'s str {
        match self.which {
            Which::First => self.state.text.as_str(),
            Which::Again => self.state.again.as_ref().map_or("", |a| a.as_str()),
        }
    }

    /// Which field this is.
    pub fn which(&self) -> Which {
        self.which
    }

    /// The field takes typing now (no stick in the way).
    pub fn typing(&self) -> bool {
        self.typing
    }

    /// The field takes no typing because a stick is attached: it says so in place of its content.
    pub fn stick_in(&self) -> bool {
        !self.typing && self.stick
    }

    /// Typing goes to this field.
    pub fn focused(&self) -> bool {
        self.typing && (self.state.on_again() == (self.which == Which::Again))
    }

    /// Where the caret and the selection are, in characters (dots), in the field typing goes to;
    /// in any other the caret is at the end and nothing is selected.
    pub fn edit(&self) -> Edit {
        if self.focused() {
            self.state.edit
        } else {
            Edit::default()
        }
    }

    /// How many characters it holds: the dots.
    pub fn count(&self) -> usize {
        self.text().chars().count()
    }

    /// The text, only while the eye is open.
    pub fn revealed(&self) -> Option<&'s str> {
        self.state.shown().then(|| self.text())
    }

    /// The eye is open.
    pub fn shown(&self) -> bool {
        self.state.shown()
    }

    /// The passphrase waits for the eye to be opened once: the eye in primary.
    pub fn marked(&self) -> bool {
        self.state.waits()
    }

    /// Practice's `faraday` chip is offered: only in Practice, never for a KeePass prompt (its
    /// minimum is a rule the sample is under), and only while this field and the other of a pair
    /// are empty, so it never writes over what was typed. An entry's or a note's field has none.
    pub fn chip(&self) -> bool {
        self.practice
            && !matches!(self.state.kind(), Kind::Kdbx | Kind::Item)
            && self.text().is_empty()
            && !self.state.other_typed(self.which)
    }
}
