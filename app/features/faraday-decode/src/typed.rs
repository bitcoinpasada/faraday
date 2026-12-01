//! Type it's field (`main`'s `decode::Typed`): a transaction typed or pasted as hex or base64.
//! The text may be a mistyped secret, so a lock wipes it.

use faraday_crypto::work::Compute;
use faraday_kernel::{AtLock, Public};
use faraday_text::secret::SecretText;

use crate::tx::{self, Read};

/// The most the field holds, bytes: what the clipboard gives. A larger text is opened as a file.
pub const TYPED_MAX: usize = 1 << 20;

/// How many characters at the end of the text the field draws: a few lines of the page's width,
/// as `main`'s field showed a few lines around the caret. The rest is held and read, not drawn.
pub const WINDOW_CHARS: usize = 240;

/// Why the last paste or Next read nothing, shown under the field.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Why {
    /// The clipboard had nothing.
    PastedNothing,
    /// The clipboard text is over [`TYPED_MAX`]: the text stays as it was.
    TooLarge,
    /// The text is no PSBT or transaction.
    NotATransaction,
}

#[derive(AtLock)]
pub(crate) struct Typed {
    #[lock(typed)]
    text: SecretText,
    #[lock(public)]
    refused: Option<Why>,
    /// Where the window starts, a byte offset into `text` on a character's start: worked out
    /// when the text changes, never while drawing (`docs/SPEED.md` §3.3).
    #[lock(public)]
    window_from: usize,
}

impl Typed {
    pub(crate) fn new() -> Typed {
        Typed {
            text: SecretText::new(),
            refused: None,
            window_from: 0,
        }
    }

    /// The window the field draws: the last [`WINDOW_CHARS`] characters of the text.
    pub(crate) fn window(&self) -> &str {
        &self.text.as_str()[self.window_from..]
    }

    /// Costs a walk over at most [`WINDOW_CHARS`] characters, once per change of the text.
    fn rewindow(&mut self) {
        let s = self.text.as_str();
        self.window_from = s
            .char_indices()
            .rev()
            .nth(WINDOW_CHARS - 1)
            .map_or(0, |(i, _)| i);
    }

    #[cfg(test)]
    pub(crate) fn text(&self) -> &str {
        self.text.as_str()
    }

    pub(crate) fn refused(&self) -> Option<Why> {
        self.refused
    }

    /// A key typed: a character is taken unless it is a control character or would take the text
    /// past [`TYPED_MAX`] (then it is ignored). Returns whether it was taken.
    pub(crate) fn key(&mut self, ch: char) -> bool {
        if ch.is_control() || self.text.as_str().len() + ch.len_utf8() > TYPED_MAX {
            return false;
        }
        self.text.push(ch);
        self.refused = None;
        self.rewindow();
        true
    }

    pub(crate) fn backspace(&mut self) {
        self.text.pop();
        self.refused = None;
        self.rewindow();
    }

    pub(crate) fn clear(&mut self) {
        self.text.clear();
        self.refused = None;
        self.rewindow();
    }

    /// The clipboard's text replaces the field's. Nothing, or over [`TYPED_MAX`], leaves what was
    /// typed and says why.
    pub(crate) fn paste(&mut self, text: &str) {
        if text.is_empty() {
            self.refused = Some(Why::PastedNothing);
        } else if text.len() > TYPED_MAX {
            self.refused = Some(Why::TooLarge);
        } else {
            self.text.set(text);
            self.refused = None;
            self.rewindow();
        }
    }

    /// Costs a PSBT parse. What the text reads as; only a PSBT or a transaction is taken, and
    /// otherwise the field says why. The text stays either way.
    pub(crate) fn next(&mut self, c: &Compute) -> Option<Read> {
        self.refused = None;
        let read = tx::read(c, self.text.as_str().as_bytes(), true);
        if read.is_none() {
            self.refused = Some(Why::NotATransaction);
        }
        read
    }
}
