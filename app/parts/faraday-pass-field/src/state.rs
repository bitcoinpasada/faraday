//! The part's state: the one holder of a typed passphrase (`main`'s `pass_field::PassField`).

use core::fmt;

use faraday_kernel::{AtLock, Holds, Public};
use faraday_text::secret::SecretText;
use faraday_text_field::Edit;

use crate::eye::Eye;
use crate::kind::{Kind, Refused};
use crate::pair;
use crate::place::Where;

/// Which of a pair's two fields.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Which {
    /// The passphrase.
    First,
    /// The one typed again.
    Again,
}

/// What the last key did to the field (`main`'s `PassKey`): the owner reads it after routing a
/// key, since a part tells its owner nothing by an out.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Last {
    /// No key yet, or a press, a fill or a clear since.
    Nothing,
    /// A character went in or came out, or the other field of a pair took the typing.
    Typed,
    /// The key was refused, and why.
    Refused(Refused),
    /// Enter: the screen decides what it means.
    Enter,
    /// Escape: the screen decides what it means.
    Escape,
    /// The caret or the selection moved; no character changed.
    Moved,
    /// Not a key of a field.
    Ignored,
}

/// One passphrase entry: the text, its repeat where it is being made, and which of the two typing
/// goes to. It holds no plain text and has no `Clone` and no `PartialEq`; its `Debug` names
/// lengths only.
pub struct State {
    pub(crate) kind: Kind,
    pub(crate) at: Where,
    pub(crate) text: SecretText,
    /// Some for a passphrase being made, typed twice.
    pub(crate) again: Option<SecretText>,
    /// Typing goes to the repeat.
    pub(crate) on_again: bool,
    pub(crate) eye: Eye,
    /// A hardware key's character makes the step wait for the eye (Add a key, a Create slot's key,
    /// the seed check).
    pub(crate) waits_for_eye: bool,
    pub(crate) last: Last,
    /// The person pressed in the field this visit (placed the caret, selected, focused it):
    /// Practice's chip is gone until the field is cleared as its step is left (MODES §6.1).
    pub(crate) pressed: bool,
    /// **Use faraday** filled the field and nothing has changed it since: the sample is public
    /// and is drawn plain (MODES §6.2).
    pub(crate) sampled: bool,
    /// The caret and the selection in the field typing goes to, in characters: positions only,
    /// never text. Back at the end, nothing selected, whenever typing moves to the other field or
    /// the text is cleared, taken or filled.
    pub(crate) edit: Edit,
}

impl State {
    /// A passphrase typed once.
    pub fn new(kind: Kind, at: Where) -> State {
        State {
            kind,
            at,
            text: SecretText::new(),
            again: None,
            on_again: false,
            eye: Eye::default(),
            waits_for_eye: false,
            last: Last::Nothing,
            pressed: false,
            sampled: false,
            edit: Edit::default(),
        }
    }

    /// A passphrase being made, typed twice.
    pub fn pair(kind: Kind, at: Where) -> State {
        State {
            again: Some(SecretText::new()),
            ..State::new(kind, at)
        }
    }

    /// A passphrase typed with hardware keys waits for the eye to be opened once.
    #[must_use]
    pub fn waiting_for_eye(mut self) -> State {
        self.waits_for_eye = true;
        self
    }

    /// The place the field lives.
    pub fn at(&self) -> Where {
        self.at
    }

    /// What the field takes.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// What the last key did.
    pub fn last(&self) -> Last {
        self.last
    }

    /// The field is a pair.
    pub fn is_pair(&self) -> bool {
        self.again.is_some()
    }

    /// Typing goes to the repeat (of a pair).
    pub fn on_again(&self) -> bool {
        self.on_again && self.again.is_some()
    }

    /// The characters are drawn, not dots.
    pub fn shown(&self) -> bool {
        self.eye.shown()
    }

    /// The step waits for the eye to be opened once: a hardware key typed here and the eye has
    /// not been opened since.
    pub fn waits(&self) -> bool {
        self.waits_for_eye && self.eye.waits()
    }

    /// A character of the passphrase came from a hardware key, where the step waits for the eye
    /// over one.
    pub(crate) fn by_hardware(&self) -> bool {
        self.waits_for_eye && self.eye.by_hardware()
    }

    /// The passphrase is empty.
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Either text holds something.
    pub fn holds_any(&self) -> bool {
        !self.text.is_empty() || self.again.as_ref().is_some_and(|a| !a.is_empty())
    }

    /// The field other than `which` holds text (a single field has no other).
    pub(crate) fn other_typed(&self, which: Which) -> bool {
        match (which, self.again.as_ref()) {
            (Which::First, Some(again)) => !again.is_empty(),
            (Which::Again, _) => !self.text.is_empty(),
            (Which::First, None) => false,
        }
    }

    /// Both texts' bytes.
    pub fn bytes(&self) -> usize {
        self.text.len() + self.again.as_ref().map_or(0, |a| a.len())
    }

    /// A pair is typed alike and not empty; a single one is not empty.
    pub fn ready(&self) -> bool {
        match &self.again {
            Some(again) => pair::ready(&self.text, again),
            None => !self.is_empty(),
        }
    }

    /// A pair differs (never for a single one).
    pub fn differ(&self) -> bool {
        self.again
            .as_ref()
            .is_some_and(|again| pair::differ(&self.text, again))
    }

    /// The repeat is begun while the two differ: the line "The two passphrases differ" shows (an
    /// empty second field is still to be typed, not a mistake).
    pub fn differs_now(&self) -> bool {
        self.again
            .as_ref()
            .is_some_and(|again| !again.is_empty() && self.differ())
    }

    /// Moves the passphrase out and leaves the field empty, its repeat with it, typing on the first
    /// and nothing known of how the next one is typed: where the screen ends with the hand-off, or
    /// keeps the field for another try. The eye stays as the person left it.
    pub fn take(&mut self) -> SecretText {
        if let Some(again) = self.again.as_mut() {
            again.clear();
        }
        self.on_again = false;
        self.eye.reset();
        self.edit = Edit::default();
        self.sampled = false;
        core::mem::take(&mut self.text)
    }

    /// One named copy for a job, where the screen keeps its field for a Back or an error; it wipes
    /// with the job.
    pub fn job_copy(&self) -> SecretText {
        SecretText::of(self.text.as_str())
    }

    /// The passphrase, for a call of `faraday-keys` that takes one.
    pub fn secret(&self) -> &SecretText {
        &self.text
    }

    /// The text typing goes to.
    pub(crate) fn target(&self) -> &SecretText {
        match (self.on_again, self.again.as_ref()) {
            (true, Some(again)) => again,
            _ => &self.text,
        }
    }

    /// Wipes both texts, puts typing back on the first and its caret at the end, and closes the
    /// eye.
    pub(crate) fn clear(&mut self) {
        self.text.clear();
        if let Some(again) = self.again.as_mut() {
            again.clear();
        }
        self.on_again = false;
        self.edit = Edit::default();
        self.eye.close();
        self.eye.reset();
        self.last = Last::Nothing;
        self.pressed = false;
        self.sampled = false;
    }
}

/// Lengths only, never the text.
impl fmt::Debug for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            // not shown: a Debug impl, for developers
            "pass_field::State({:?}, {} bytes, {} again)",
            self.kind,
            self.text.len(),
            self.again.as_ref().map_or(0, |a| a.len())
        )
    }
}

impl AtLock for State {
    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self.holds_any(),
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    /// The eye closes; what was typed stays.
    fn hide(&mut self) {
        self.eye.close();
    }

    fn at_lock(&mut self) {
        self.clear();
    }

    /// A stick arrived: the field empties, at every place alike (`docs/KEYS.md` §2).
    fn stick_arrived(&mut self) {
        self.clear();
    }
}
