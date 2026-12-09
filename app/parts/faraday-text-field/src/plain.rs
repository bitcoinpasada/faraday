//! A field whose text is no secret (a file's name).

use core::ops::{Deref, DerefMut};

use faraday_kernel::{AtLock, Holds};

use crate::rules::Rules;
use crate::state::State;

/// A plain field whose text is no secret: it reads and takes keys as the part's [`State`], but a
/// lock loses what is in it as something the session holds, never as a typed secret, so what was
/// typed in it does not shut the stick's page (a stick's file's new name is typed while the stick
/// is in).
pub struct Plain(State);

impl Plain {
    /// A field that starts as `text`, under `rules`.
    #[must_use]
    pub fn filled(rules: Rules, text: &str) -> Plain {
        Plain(State::filled(rules, text))
    }
}

impl Deref for Plain {
    type Target = State;

    fn deref(&self) -> &State {
        &self.0
    }
}

impl DerefMut for Plain {
    fn deref_mut(&mut self) -> &mut State {
        &mut self.0
    }
}

impl AtLock for Plain {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            session: !self.0.is_empty(),
            ..Holds::NONE
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.0.at_lock();
    }
}
