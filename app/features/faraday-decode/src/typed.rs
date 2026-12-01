//! Type it's field (`main`'s `decode::Typed`): a transaction typed or pasted as hex or base64.
//! The text may be a mistyped secret, so a lock wipes it. The field is the text-field part's:
//! a caret anywhere in the text, a character mended in the middle, the end of the text in view
//! as it is typed, and Enter as Next.

use faraday_crypto::work::Compute;
use faraday_kernel::{AtLock, Public};
use faraday_text_field::{Last, Refused, Rules, State};

use crate::tx::{self, Read};

/// The most the field holds, bytes: what the clipboard gives. A larger text is opened as a file.
pub const TYPED_MAX: usize = 1 << 20;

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
    #[lock(public)]
    refused: Option<Why>,
}

impl Typed {
    pub(crate) fn new() -> Typed {
        Typed {
            field: State::new(Rules::any().capped(TYPED_MAX)),
            refused: None,
        }
    }

    pub(crate) fn text(&self) -> &str {
        self.field.secret().as_str()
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

    pub(crate) fn field_mut(&mut self) -> &mut State {
        &mut self.field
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
