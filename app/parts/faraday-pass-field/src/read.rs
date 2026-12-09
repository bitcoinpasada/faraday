//! The read view the owner's `present` maps to a kit model.

use faraday_kernel::View;
use faraday_text_field::Edit;

use crate::kind::Kind;
use crate::state::{Last, State, Which};

/// One field of the part, as its owner's `present` reads it.
pub struct Read<'s> {
    state: &'s State,
    which: Which,
    typing: bool,
    practice: bool,
    stick: bool,
}

impl State {
    /// The view of field `which`; `offered` is false while the owner takes no typing (busy, a
    /// sheet over it). With a stick in the field takes no typing whatever the owner offers: the
    /// field holds that gate, not its owner (SECURITY-MODEL, "A stick plugged in while a vault is
    /// open"). Practice and the stick are `view`'s.
    pub fn read(&self, which: Which, offered: bool, view: &View<'_>) -> Read<'_> {
        let stick = view.facts.stick_in();
        Read {
            state: self,
            which,
            typing: offered && !stick,
            practice: view.mode.practice,
            stick,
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

    /// The text, only while the eye is open, or while it is the sample **Use faraday** put in
    /// (public, so drawn plain).
    pub fn revealed(&self) -> Option<&'s str> {
        (self.state.shown() || self.state.sampled).then(|| self.text())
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
    /// It stands while the field is untouched this visit (`docs/MODES.md` §6.1): once the person
    /// has pressed in the field or a key has reached it, it is gone, even where the field is
    /// emptied again, until the field is cleared as its step is left; its own press fills the
    /// field, which hides it.
    pub fn chip(&self) -> bool {
        self.practice
            && !matches!(self.state.kind(), Kind::Kdbx | Kind::Item)
            && self.text().is_empty()
            && !self.state.other_typed(self.which)
            && self.state.last == Last::Nothing
            && !self.state.pressed
    }
}

#[cfg(test)]
mod chip_tests {
    use faraday_app_test::{TestView, seen};
    use faraday_port::event::Key;
    use faraday_text::secret::SecretText;

    use crate::{By, Kind, Msg, Press, State, Where, Which, update};

    fn send(state: &mut State, msg: Msg) {
        let view = TestView::demo();
        let _ = seen(update(state, msg, &view.ctx()));
    }

    fn chip(state: &State) -> bool {
        let view = TestView::demo();
        state.read(Which::First, true, &view.ctx().view).chip()
    }

    /// Invariant: In Practice a passphrase field's chip stands while the field is empty and untouched; a press in the field, or a key gone in, hides it for the visit, even with the field emptied again; clearing the field as its step is left brings it back, and the chip's own fill hides it.
    /// Regression: The chip still stands after the person pressed in the field to type, or comes back as soon as the typed text is deleted, so it stands over a field the person is typing in.
    /// Owner: app
    #[test]
    fn a_typed_field_hides_its_chip_for_the_visit() {
        let mut s = State::new(Kind::Bip39, Where::AddKey);
        assert!(chip(&s));
        send(&mut s, Msg::Press(Press::At(Which::First, 0)));
        assert!(!chip(&s));
        send(&mut s, Msg::Clear);
        assert!(chip(&s));
        send(&mut s, Msg::Key(Key::Char('a'), By::Hardware));
        assert!(!chip(&s));
        send(&mut s, Msg::Key(Key::Backspace, By::Hardware));
        assert!(s.is_empty());
        assert!(!chip(&s));
        send(&mut s, Msg::Clear);
        assert!(chip(&s));
        send(&mut s, Msg::Fill(SecretText::of("faraday")));
        assert!(!chip(&s));
    }
}
