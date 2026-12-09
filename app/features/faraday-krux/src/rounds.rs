//! The Rounds field of the Make card: a public count typed in the text-field part, with a lock
//! rule of its own (A11, named in `lint-layers`' `HAND_WRITTEN_AT_LOCK`).

use faraday_kernel::{AtLock, Ctx, Holds};
use faraday_keys::kef::DEFAULT_COUNT;
use faraday_text_field::{Rules, State as TextField};

/// The most characters the rounds field takes: 500,000 is six, and a seventh is never valid.
const ROUNDS_CHARS: usize = 7;

/// The rounds as the field shows them, the one count Make seals with. The count is public
/// digits, never a typed secret: it holds nothing typed, so the process stays clean and a stick
/// that arrives is offered its visit, and a lock puts back the default count.
pub(crate) struct Rounds(TextField);

impl Rounds {
    /// The field showing the default count, 100000.
    pub(crate) fn new() -> Rounds {
        Rounds(TextField::filled(
            Rules::public().digits().capped(ROUNDS_CHARS),
            &DEFAULT_COUNT.to_string(),
        ))
    }

    /// The field, for drawing.
    pub(crate) fn field(&self) -> &TextField {
        &self.0
    }

    /// The field takes a message.
    pub(crate) fn update(&mut self, msg: faraday_text_field::Msg, cx: &Ctx<'_>) {
        let _ = faraday_text_field::update(&mut self.0, msg, cx);
    }

    /// The count the field says: whole digits only, else 0, which the count's refusal names.
    pub(crate) fn count(&self) -> u32 {
        let t = self.0.secret().as_str();
        if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) {
            t.parse().unwrap_or(0)
        } else {
            0
        }
    }
}

/// The field part marks its own text typed; the count is not secret, so `holds` says session
/// while the count is not the default (a lock loses it) and never typed, and the lock wipes the part
/// and puts back the default count. No field mark can say this of a part that marks itself typed.
impl AtLock for Rounds {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            session: self.count() != DEFAULT_COUNT,
            ..Holds::NONE
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.0.at_lock();
        *self = Rounds::new();
    }
}
