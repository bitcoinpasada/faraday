//! A paste into the typed way: the clipboard's text, put in the text field as the person's own
//! typing would be, or refused whole.

use faraday_forms::Typing;
use faraday_kernel::{Ctx, View};
use faraday_text::secret::SecretText;
use faraday_text_field as field;

use crate::state::State;

/// Whether a paste is taken at all: where the host has a clipboard, in Practice and on the test
/// networks, never on Mainnet (the device has none).
#[must_use]
pub fn may_paste(view: &View<'_>) -> bool {
    view.facts.abilities.clipboard
        && (view.mode.practice || view.mode.network != faraday_bip::keys::Network::Mainnet)
}

/// What the field takes of a pasted `text`, where it takes it: a share's or an aezeed's words as
/// lower case letters and single spaces, a codex32 string as its letters and digits, a key or a
/// seed as one line (a copy broken over lines joins up). `None` where a character is one the
/// field would refuse typed, or the text is empty.
fn taken(state: &State, text: &str) -> Option<SecretText> {
    let words = state.aezeed()
        || matches!(
            state.form().typing(),
            Typing::ShareWords | Typing::PartWords
        );
    let codex32 = matches!(state.form().typing(), Typing::Codex32);
    let mut line = SecretText::new();
    for (i, token) in text.split_whitespace().enumerate() {
        if words && i > 0 {
            line.push(' ');
        }
        for c in token.chars() {
            let fits = if words {
                c.is_ascii_alphabetic()
            } else if codex32 {
                c.is_ascii_alphanumeric()
            } else {
                !c.is_control()
            };
            if !fits {
                return None;
            }
            line.push(if words { c.to_ascii_lowercase() } else { c });
        }
    }
    (!line.as_str().is_empty()).then_some(line)
}

/// The clipboard's `text` put in the text field in place of what it held, the caret at its end,
/// as a paste replaces a selection of the whole. Returns whether it was taken: the form is typed
/// in the field, the text is what its keys would give, it fits the field and no stick is in (a
/// secret field takes nothing then).
pub fn paste(state: &mut State, text: &SecretText, cx: &Ctx<'_>) -> bool {
    if !state.types_in_field() {
        return false;
    }
    let Some(line) = taken(state, text.as_str()) else {
        return false;
    };
    let fill = field::Msg::Fill(line);
    let _ = field::update(&mut state.field, fill, cx);
    state.field.last() == field::Last::Nothing
}
