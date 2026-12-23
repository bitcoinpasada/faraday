//! **Check a string** (`docs/CODEX32.md` §8.3), a state of the form codex32 strings are typed in
//! (`main`'s `Codex32Form::checking`): the line then takes one string to check rather than to add.
//! What it is, whether its checksum holds and its worksheet are kept until the next key typed;
//! nothing goes among the strings in and no key is made of it. The form that types the strings
//! holds it; `faraday_present::check_string` draws it.

use faraday_bip::codex32::{Codex32, Error};
use faraday_kernel::session::Mark;
use faraday_kernel::{AtLock, Ctx, Holds, Public, plain_at_lock};
use faraday_keys::StringCheck;

use crate::PartProblem;

/// The presses it takes.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Press {
    /// **Check a string**, or back to adding strings.
    Toggle,
    /// **Show the worksheet**, or its final row alone.
    Sheet,
}

/// What the string checked is, by its header: never its data.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Is {
    /// Its checksum holds.
    Holds {
        /// Its share index, lower case; `s` for the secret.
        index: u8,
        /// Its set's identifier.
        identifier: [u8; 4],
        /// How many strings of the set make the key.
        threshold: u8,
    },
    /// Its checksum fails; the share index typed, lower case, names it.
    Fails {
        /// The index typed.
        index: Option<u8>,
    },
}

/// What **Check it** found.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Found {
    /// What the string is.
    pub is: Is,
    /// Whether it is of the set typed in, where strings are in and its checksum holds.
    pub of_the_set: Option<bool>,
    /// How many more strings of its set the open vaults keep.
    pub in_vaults: usize,
    /// What it carries, where a correction gave it (§8.4).
    pub mark: Option<Mark>,
}

plain_at_lock!(Found);

/// The string checked last.
enum Checked {
    /// None since the line changed.
    None,
    /// What was found of it.
    Of {
        found: Found,
        /// Its worksheet, in the verification form.
        sheet: Option<Box<StringCheck>>,
        /// Every row of the worksheet is shown, not its final row alone.
        whole: bool,
    },
}

/// The worksheet is every character of the string typed.
impl AtLock for Checked {
    /// The string typed goes with a stick, and so does what was found of it.
    fn stick_arrived(&mut self) {
        *self = Checked::None;
    }

    fn holds(&self) -> Holds {
        Holds::secret(matches!(self, Checked::Of { sheet: Some(_), .. }))
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = Checked::None;
    }
}

/// Check a string on one form: off when the form opens.
#[derive(AtLock)]
pub struct Checking {
    #[lock(session)]
    on: bool,
    #[lock(typed)]
    checked: Checked,
}

impl Default for Checking {
    fn default() -> Self {
        Checking::new()
    }
}

impl Checking {
    /// The form adds strings.
    #[must_use]
    pub fn new() -> Checking {
        Checking {
            on: false,
            checked: Checked::None,
        }
    }

    /// The line checks a string rather than adding it.
    #[must_use]
    pub fn on(&self) -> bool {
        self.on
    }

    /// What the last string checked is.
    #[must_use]
    pub fn found(&self) -> Option<&Found> {
        match &self.checked {
            Checked::Of { found, .. } => Some(found),
            Checked::None => None,
        }
    }

    /// The worksheet of the last string checked, and whether every row of it is shown.
    #[must_use]
    pub fn sheet(&self) -> Option<(&StringCheck, bool)> {
        match &self.checked {
            Checked::Of { sheet, whole, .. } => sheet.as_deref().map(|s| (s, *whole)),
            Checked::None => None,
        }
    }

    /// The person's press. The form clears its line where the state changed: the string checked is
    /// dropped on leaving, and one typed to add on going to check.
    pub fn press(&mut self, press: Press) {
        match press {
            Press::Toggle => {
                self.on = !self.on;
                self.forget();
            }
            Press::Sheet => {
                if let Checked::Of { sheet, whole, .. } = &mut self.checked {
                    *whole = !*whole && sheet.is_some();
                }
            }
        }
    }

    /// What was found goes, its worksheet with it: the line has changed.
    pub fn forget(&mut self) {
        self.checked = Checked::None;
    }

    /// Back to adding strings: the form is left.
    pub fn leave(&mut self) {
        self.on = false;
        self.forget();
    }

    /// Costs a parse of each codex32 string the open vaults keep. `line` checked against the strings
    /// in, `set`, `mark` where a correction gave it; `sheet` is its worksheet, which the form works
    /// out.
    ///
    /// # Errors
    /// The line is no codex32 string, whatever its checksum.
    pub fn check(
        &mut self,
        line: &str,
        set: &[Codex32],
        mark: Option<Mark>,
        sheet: Option<StringCheck>,
        cx: &Ctx<'_>,
    ) -> Result<(), PartProblem> {
        self.forget();
        // Read as typed: BIP 93 refuses mixed case.
        let given = line.trim();
        let index = given.as_bytes().get(8).map(u8::to_ascii_lowercase);
        let found = match faraday_intake::codex32::share(given) {
            Ok(string) => Found {
                is: Is::Holds {
                    index: string.share_index(),
                    identifier: string.identifier(),
                    threshold: string.threshold(),
                },
                of_the_set: set.first().map(|first| same_set(first, &string)),
                in_vaults: cx
                    .view
                    .vaults
                    .open()
                    .codex32_count(core::slice::from_ref(&string)),
                mark,
            },
            Err(Error::BadChecksum) => Found {
                is: Is::Fails { index },
                of_the_set: None,
                in_vaults: 0,
                mark: None,
            },
            Err(error) => return Err(PartProblem::NotCodex32 { error, index }),
        };
        self.checked = Checked::Of {
            found,
            sheet: sheet.map(Box::new),
            whole: false,
        };
        Ok(())
    }
}

/// Two strings of one set: the same identifier, threshold and length.
fn same_set(a: &Codex32, b: &Codex32) -> bool {
    a.identifier() == b.identifier()
        && a.threshold() == b.threshold()
        && a.payload().len() == b.payload().len()
}
