//! What a field takes: its characters and its size.

use faraday_forms::Form;
use faraday_kernel::Public;

/// Which characters a field takes.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Chars {
    /// Any character but a control character.
    Any,
    /// A word typed in Latin letters: ASCII letters, which go in as lower case, and the space.
    Latin,
    /// A number: the ASCII digits 0 to 9 and nothing else.
    Digits,
}

/// Why a key was refused.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Refused {
    /// A Latin word field takes ASCII letters and space only.
    Letters,
    /// A number field takes the digits 0 to 9 only.
    Digits,
    /// The text would be longer than the field takes; it is kept as it was.
    TooLong,
}

/// A field's rules.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Rules {
    /// Which characters the field takes.
    pub chars: Chars,
    /// The most bytes the field takes; `None` for no cap.
    pub most: Option<usize>,
    /// The field is of several lines: Up and Down move the caret a line.
    pub lines: bool,
    /// What is typed in it is secret (seed words, a share): with a stick in, the field takes no
    /// key and no press (SECURITY-MODEL, "A stick plugged in while a vault is open"); the field
    /// holds that gate, not its owner.
    pub secret: bool,
}

impl Rules {
    /// Any non-control character, no cap, one line.
    pub const fn any() -> Rules {
        Rules {
            chars: Chars::Any,
            most: None,
            lines: false,
            secret: false,
        }
    }

    /// Latin word letters and space.
    pub const fn latin() -> Rules {
        Rules {
            chars: Chars::Latin,
            ..Rules::any()
        }
    }

    /// The digits 0 to 9.
    pub const fn digits() -> Rules {
        Rules {
            chars: Chars::Digits,
            ..Rules::any()
        }
    }

    /// With a cap of `most` bytes.
    #[must_use]
    pub const fn capped(self, most: usize) -> Rules {
        Rules {
            most: Some(most),
            ..self
        }
    }

    /// Secret: no key or press is taken while a stick is in.
    #[must_use]
    pub const fn secret(self) -> Rules {
        Rules {
            secret: true,
            ..self
        }
    }

    /// Of several lines.
    #[must_use]
    pub const fn multiline(self) -> Rules {
        Rules {
            lines: true,
            ..self
        }
    }

    /// What `c` becomes in the field, or why it is refused. A control character is no key of a
    /// field: it is refused with no reason, as `main` did.
    pub(crate) fn takes(&self, c: char) -> Result<Option<char>, Refused> {
        if c.is_control() {
            return Ok(None);
        }
        match self.chars {
            Chars::Any => Ok(Some(c)),
            Chars::Latin if c.is_ascii_alphabetic() => Ok(Some(c.to_ascii_lowercase())),
            Chars::Latin if c == ' ' => Ok(Some(' ')),
            Chars::Latin => Err(Refused::Letters),
            Chars::Digits if c.is_ascii_digit() => Ok(Some(c)),
            Chars::Digits => Err(Refused::Digits),
        }
    }
}

/// Whether a key in `form` is typed at all: the Krux form is read, never typed.
pub fn typed(form: Form) -> bool {
    form != Form::Krux
}
