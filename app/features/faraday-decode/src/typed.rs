//! Type it's field (`main`'s `decode::Typed`): a transaction typed or pasted as hex or base64.
//! The text may be a mistyped secret, so a lock wipes it. The field is the text-field part's:
//! a caret anywhere in the text, a character mended in the middle and Enter as Next, in its state;
//! the page draws a window of the text round the caret.

use faraday_crypto::work::Compute;
use faraday_kernel::{AtLock, Ctx, Public};
use faraday_text::secret::SecretText;
use faraday_text_field::{Last, Msg, Refused, Rules, State};

use crate::tx::{self, Read};

/// The most the field holds, bytes: what the clipboard gives. A larger text is opened as a file.
pub const TYPED_MAX: usize = 1 << 20;

/// The most characters the field draws on each side of the caret: the text is long enough to be a
/// PSBT, and what the kit's field draws is only a line of it.
pub const WINDOW: usize = 256;

/// Why the last paste or Next read nothing, shown under the field.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Why {
    /// The clipboard had nothing.
    PastedNothing,
    /// The text is over [`TYPED_MAX`]: the text stays as it was.
    TooLarge,
    /// The text is no PSBT or transaction.
    NotATransaction,
}

#[derive(AtLock)]
pub(crate) struct Typed {
    #[lock(typed)]
    field: State,
    /// The characters round the caret, worked out when the field changes and kept for drawing;
    /// the text itself is never handed to the kit's field (up to 1 MiB each frame).
    #[lock(typed)]
    window: SecretText,
    #[lock(public)]
    refused: Option<Why>,
}

impl Typed {
    pub(crate) fn new() -> Typed {
        Typed {
            field: State::new(Rules::any().capped(TYPED_MAX)),
            window: SecretText::new(),
            refused: None,
        }
    }

    pub(crate) fn text(&self) -> &str {
        self.field.secret().as_str()
    }

    /// What the page draws of the text: the characters round the caret.
    pub(crate) fn window(&self) -> &str {
        self.window.as_str()
    }

    pub(crate) fn refused(&self) -> Option<Why> {
        self.refused
    }

    /// What a key, a press or the lines the last frame drew did to the field (`Last`), after the
    /// part has taken it. Typing a character takes the reason away; so does any other change.
    pub(crate) fn after_field(&mut self) -> Last {
        let last = self.field.last();
        match last {
            Last::Typed => self.refused = None,
            Last::Refused(Refused::TooLong) => self.refused = Some(Why::TooLarge),
            Last::Nothing
            | Last::Moved
            | Last::Refused(_)
            | Last::Enter
            | Last::Escape
            | Last::Ignored => {}
        }
        last
    }

    /// A message to the field's part, and the window worked out again from what it did.
    pub(crate) fn apply(&mut self, msg: Msg, cx: &Ctx<'_>) {
        let _ = faraday_text_field::update(&mut self.field, msg, cx);
        self.window_again();
    }

    /// The window: the whole text when it is short, else [`WINDOW`] characters each side of the
    /// caret.
    fn window_again(&mut self) {
        let text = self.field.secret().as_str();
        let n = text.chars().count();
        if n <= 2 * WINDOW {
            self.window.set(text);
            return;
        }
        let caret = self.field.edit().caret_in(n);
        let (lo, hi) = (caret.saturating_sub(WINDOW), (caret + WINDOW).min(n));
        let mut at = text.char_indices().map(|(i, _)| i).chain([text.len()]);
        let from = at.nth(lo).unwrap_or(text.len());
        let to = at.nth(hi - lo - 1).unwrap_or(text.len());
        self.window.set(&text[from..to]);
    }

    pub(crate) fn last(&self) -> Last {
        self.field.last()
    }

    pub(crate) fn refuse(&mut self, why: Option<Why>) {
        self.refused = why;
    }

    /// Costs a PSBT parse. What the text reads as; only a PSBT or a transaction is taken, and
    /// otherwise the field says why. The text stays either way.
    pub(crate) fn next(&mut self, c: &Compute) -> Option<Read> {
        self.refused = None;
        let read = tx::read(c, self.text().as_bytes(), true);
        if read.is_none() {
            self.refused = Some(Why::NotATransaction);
        }
        read
    }
}
