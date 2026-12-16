//! The line of a key form typed as text (`main`'s key handlers of its entry form): letters complete
//! a word that is whole, Tab completes the one a word can only be, and Enter takes the line.

use faraday_bip::bip39::Language;
use faraday_forms::Form;
use faraday_kernel::Ctx;
use faraday_port::event::Key;
use faraday_text::secret::SecretText;
use faraday_text_field as field;
use faraday_word_grid as grid;

use crate::{Msg, State, update};

/// Whether the forms whose words are completed are the form: a share's or a part's words, the
/// words of a list typed one at a time.
fn completes(form: Form) -> bool {
    matches!(form, Form::Xor | Form::Slip39)
}

/// The word just typed into the line, the way Tab completes it: the one word of the list this
/// form's words come from that its letters can still become, if only one.
fn tab_word(state: &State) -> Option<faraday_text::Text> {
    match state.form() {
        Form::Xor => grid::completion(Language::English, state.field().secret()),
        Form::Slip39 => grid::slip39_completion(state.field().secret()),
        Form::Words | Form::Codex32 | Form::Krux | Form::Xprv | Form::HexSeed | Form::Electrum => {
            None
        }
    }
}

/// The caret is at the end of the line and nothing is selected: where a word is typed.
fn at_the_end(state: &State) -> bool {
    let e = state.field().edit();
    e.caret.is_none() && e.anchor.is_none()
}

/// Whether Tab is the line's own: the form completes words, the caret is at the end and the word
/// typed can become one word only.
#[must_use]
pub fn tab_ready(state: &State) -> bool {
    completes(state.form()) && at_the_end(state) && tab_word(state).is_some()
}

/// Completes the word just typed into the line.
fn complete_word(state: &mut State, cx: &Ctx<'_>) {
    if !at_the_end(state) {
        return;
    }
    if let Some(word) = tab_word(state) {
        let line = state.field().secret();
        let cut = line.rfind(' ').map(|i| i + 1).unwrap_or(0);
        let mut done = SecretText::of(&line[..cut]);
        done.push_str(&word);
        done.push(' ');
        let _ = update(state, Msg::Field(field::Msg::Fill(done)), cx);
    }
}

/// What a key in the line asks of the screen that holds it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineKey {
    /// Enter over a part: it goes in.
    Part,
    /// Enter over one line that is the key, or over an empty line: the key is made.
    Make,
    /// The line changed.
    Typed,
    /// Nothing: the key moved the caret, or was not the line's.
    Nothing,
}

/// A key typed into a form other than words: a key or a seed on one line (kept as it is, with its
/// case, `docs/KEY-FORMS.md` §6), a SLIP-39 share, a codex32 string or a Seed XOR part.
pub fn line_key(state: &mut State, key: Key, cx: &Ctx<'_>) -> LineKey {
    let form = state.form();
    let one_line = matches!(form, Form::Xprv | Form::HexSeed);
    let line = state.field().secret();
    match key {
        Key::Enter if one_line || line.trim().is_empty() => return LineKey::Make,
        Key::Enter => return LineKey::Part,
        Key::Tab if completes(form) => {
            complete_word(state, cx);
            return LineKey::Nothing;
        }
        // A word is followed by one space.
        Key::Char(' ')
            if completes(form) && at_the_end(state) && (line.is_empty() || line.ends_with(' ')) =>
        {
            return LineKey::Nothing;
        }
        _ => {}
    }
    let _ = update(state, Msg::Field(field::Msg::Key(key)), cx);
    if state.field().last() != field::Last::Typed {
        return LineKey::Nothing;
    }
    if completes(form) && matches!(key, Key::Char(_)) && at_the_end(state) {
        let word = state.field().secret().rsplit(' ').next().unwrap_or("");
        if !word.is_empty() && tab_word(state).as_deref() == Some(word) {
            complete_word(state, cx);
        }
    }
    LineKey::Typed
}
