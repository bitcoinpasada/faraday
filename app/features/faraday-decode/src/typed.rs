//! Type it's field (`main`'s `decode::Typed`): a transaction typed or pasted as hex or base64.
//! The text may be a mistyped secret, so a lock wipes it. The field is the text-field part's:
//! a caret anywhere in the text, a character mended in the middle and Enter as Next, in its state;
//! the page draws the field's window of the text round the caret, which the part keeps.

use faraday_crypto::work::Compute;
use faraday_kernel::{AtLock, Ctx, Public};
use faraday_organisms::FieldEdit;
use faraday_text_field::{Last, Msg, Refused, Rules, State};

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
            field: State::new(Rules::secret().capped(TYPED_MAX)),
            refused: None,
        }
    }

    pub(crate) fn text(&self) -> &str {
        self.field.secret().as_str()
    }

    /// What the page draws of the text: the field's window round the caret, and the caret and
    /// the selection in it, as the part worked them out when the field last changed.
    pub(crate) fn drawn(&self) -> (&str, FieldEdit) {
        let r = self.field.read(0);
        let e = r.window_edit();
        (
            r.window(),
            FieldEdit {
                first: r.first(),
                caret: e.caret,
                anchor: e.anchor,
            },
        )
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

    /// A message to the field's part.
    pub(crate) fn apply(&mut self, msg: Msg, cx: &Ctx<'_>) {
        let _ = faraday_text_field::update(&mut self.field, msg, cx);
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
