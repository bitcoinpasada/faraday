use faraday_kernel::{AtLock, plain_at_lock};

use crate::Page;
use crate::tx::Decoded;
use crate::typed::Typed;

/// A transaction on show, and where Back goes.
pub(crate) struct Shown {
    pub decoded: Decoded,
    pub back: Page,
    pub show_hex: bool,
}

// A transaction is public data; a lock drops it with the `Option` that holds it.
plain_at_lock!(Shown);

/// Decode's state: the field's text and the transaction on show. Both go at a lock.
#[derive(AtLock)]
pub struct State {
    /// Type it's field, open or its result on show.
    #[lock(typed)]
    typed: Option<Typed>,
    #[lock(session)]
    shown: Option<Shown>,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            typed: None,
            shown: None,
        }
    }

    pub(crate) fn typed(&self) -> Option<&Typed> {
        self.typed.as_ref()
    }

    pub(crate) fn typed_mut(&mut self) -> Option<&mut Typed> {
        self.typed.as_mut()
    }

    /// The field opens (empty, or as it was).
    pub(crate) fn open_typed(&mut self) {
        self.typed.get_or_insert_with(Typed::new);
    }

    pub(crate) fn shown(&self) -> Option<&Shown> {
        self.shown.as_ref()
    }

    pub(crate) fn show(&mut self, shown: Shown) {
        self.shown = Some(shown);
    }

    pub(crate) fn toggle_hex(&mut self) {
        if let Some(s) = self.shown.as_mut() {
            s.show_hex = !s.show_hex;
        }
    }

    /// The result goes; the field's text stays, for Back or to be mended.
    pub(crate) fn close_result(&mut self) -> Option<Page> {
        self.shown.take().map(|s| s.back)
    }

    /// None of Decode's pages is shown any more: the text and the result go.
    pub(crate) fn left(&mut self) {
        self.typed = None;
        self.shown = None;
    }
}
