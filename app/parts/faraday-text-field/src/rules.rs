//! What a field takes: its characters and its size.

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
    /// A string of the codex32 alphabet's kind: ASCII letters, which go in as lower case, and the
    /// digits 0 to 9, no space.
    Alnum,
    /// As `Alnum`, and this character too.
    AlnumAnd(char),
}

/// Why a key was refused.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Refused {
    /// A Latin word field takes ASCII letters and space only; a letters-and-digits field takes
    /// those and no space.
    Letters,
    /// A number field takes the digits 0 to 9 only.
    Digits,
    /// The text would be longer than the field takes; it is kept as it was.
    TooLong,
}

/// A field's rules. Every field declares whether what is typed in it is secret
/// ([`Rules::public`] or [`Rules::secret`]), with no default, so a new field cannot be public by
/// omission.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Rules {
    /// Which characters the field takes.
    pub chars: Chars,
    /// The most bytes the field takes; `None` for no cap.
    pub most: Option<usize>,
    /// The field is of several lines: Up and Down move the caret a line.
    pub lines: bool,
    /// What is typed in it is secret (seed words, a share, a vault's entry): with a stick in, the
    /// field takes no key, press, fill or focus (SECURITY-MODEL, "A stick plugged in while a
    /// vault is open"); the field holds that gate, not its owner. Set only by the constructor.
    pub(crate) secret: bool,
}

impl Rules {
    /// A field whose text is no secret (a search, a name, a label, an address, a path, a
    /// message): any non-control character, no cap, one line.
    pub const fn public() -> Rules {
        Rules {
            chars: Chars::Any,
            most: None,
            lines: false,
            secret: false,
        }
    }

    /// A field whose text is secret: with a stick in it takes no key or press. Any non-control
    /// character, no cap, one line.
    pub const fn secret() -> Rules {
        Rules {
            secret: true,
            ..Rules::public()
        }
    }

    /// Whether what is typed in the field is secret, as it declared.
    pub const fn is_secret(&self) -> bool {
        self.secret
    }

    /// Latin word letters and space.
    #[must_use]
    pub const fn latin(self) -> Rules {
        Rules {
            chars: Chars::Latin,
            ..self
        }
    }

    /// The digits 0 to 9.
    #[must_use]
    pub const fn digits(self) -> Rules {
        Rules {
            chars: Chars::Digits,
            ..self
        }
    }

    /// ASCII letters and the digits 0 to 9, no space.
    #[must_use]
    pub const fn alnum(self) -> Rules {
        Rules {
            chars: Chars::Alnum,
            ..self
        }
    }

    /// ASCII letters, the digits 0 to 9 and `mark`, no space (a codex32 string's `?`, for a
    /// character that cannot be read).
    #[must_use]
    pub const fn alnum_and(self, mark: char) -> Rules {
        Rules {
            chars: Chars::AlnumAnd(mark),
            ..self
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
            Chars::AlnumAnd(mark) if c == mark => Ok(Some(c)),
            Chars::Alnum | Chars::AlnumAnd(_) if c.is_ascii_alphabetic() => {
                Ok(Some(c.to_ascii_lowercase()))
            }
            Chars::Alnum | Chars::AlnumAnd(_) if c.is_ascii_digit() => Ok(Some(c)),
            Chars::Alnum | Chars::AlnumAnd(_) => Err(Refused::Letters),
        }
    }
}
