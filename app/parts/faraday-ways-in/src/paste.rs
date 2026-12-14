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
fn taken(state: &State, text: &str) -> Option<String> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    let words = state.aezeed()
        || matches!(
            state.form().typing(),
            Typing::ShareWords | Typing::PartWords
        );
    if words {
        let line = tokens.join(" ").to_ascii_lowercase();
        return line
            .chars()
            .all(|c| c.is_ascii_alphabetic() || c == ' ')
            .then_some(line);
    }
    let line = tokens.concat();
    let fits = match state.form().typing() {
        Typing::Codex32 => line.chars().all(|c| c.is_ascii_alphanumeric()),
        _ => !line.chars().any(char::is_control),
    };
    fits.then_some(line)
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
    let fill = field::Msg::Fill(SecretText::of(&line));
    let _ = field::update(&mut state.field, fill, cx);
    state.field.last() == field::Last::Nothing
}
