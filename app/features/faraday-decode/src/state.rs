use faraday_kernel::{AtLock, plain_at_lock};
use faraday_text::Text;

use crate::Page;
use crate::tx::Decoded;
use crate::typed::Typed;

/// A transaction on show, and where Back goes.
pub(crate) struct Shown {
    pub decoded: Decoded,
    pub back: Page,
    pub show_hex: bool,
    /// The transaction's bytes as hex in groups of sixteen, worked out once when it is decoded
    /// (`docs/spec/03` rule A18): `present` only reads it.
    pub hex: Text,
}

impl Shown {
    /// Costs a serialization and a hex encoding of the whole transaction.
    pub(crate) fn new(decoded: Decoded, back: Page) -> Shown {
        let hex = spaced(
            faraday_crypto::hex::encode_string(&faraday_bip::bitcoin::consensus::serialize(
                &decoded.tx,
            ))
            .as_str(),
        );
        Shown {
            decoded,
            back,
            show_hex: false,
            hex,
        }
    }
}

/// Hex in groups of sixteen, so a long run wraps.
fn spaced(hex: &str) -> Text {
    let mut out = Text::with_room(hex.len() + hex.len() / 16);
    for (i, c) in hex.as_bytes().chunks(16).enumerate() {
        if i > 0 {
            out.push(' ');
        }
        out.push_str(&Text::from_utf8_lossy(c));
    }
    out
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

    pub(crate) fn shown_mut(&mut self) -> Option<&mut Shown> {
        self.shown.as_mut()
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
