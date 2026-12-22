//! The part's messages and the one place a key changes the words.

use faraday_kernel::{Ctx, Effects, Message, Never, Public};
use faraday_port::event::Key;
use faraday_text::secret::SecretText;

use crate::LANGUAGES;
use crate::state::State;
use crate::words::{self, WordKey};

/// What a press on this part sends; its owner's `Press` holds it.
#[derive(Public, PartialEq)]
pub enum Press {
    /// A word count chip.
    Count(u8),
    /// A list, by its place in the table.
    Language(u8),
    /// The list of lists opens or closes.
    Languages,
    /// Backspace of the on-screen keyboard.
    Back,
    /// Shift of the on-screen keyboard.
    Shift,
}

/// The messages of the word grid.
#[derive(Message)]
pub enum Msg {
    /// A press on the part.
    Press(Press),
    /// A key of the on-screen keyboard: the character is a seed word's, so the variant is
    /// withheld from the log (spec rule V6).
    #[withheld]
    Letter(char),
    /// A candidate of the strip chosen: a word of the seed, so the variant is withheld.
    #[withheld]
    Pick(u8),
    /// A key of the computer's keyboard; `numbers` lets a word be typed as its four-digit number.
    /// The character is a secret, so the variant is withheld from the log.
    #[withheld]
    Key(Key, bool),
    /// Words as text put in: a sample, or words read from a file. Withheld.
    #[withheld]
    Fill(SecretText),
    /// Words of the list at this place of the table put in, by their indices: pasted words, each
    /// already on the list. Withheld.
    #[withheld]
    Put(u8, Vec<u16>),
    /// A press on a cell of the grid, which puts the caret where it landed (TEXT-CURSOR), given as
    /// the cells' `Places` index: the characters of a Latin list's text before the caret, or on a
    /// list's own keyboard the cell and the key of it ([`crate::STRIDE`] to a cell, the last its
    /// end), which opens a word taken again.
    /// Withheld: where in the words is a secret's shape.
    #[withheld]
    Place(usize),
    /// Clears the words and the count.
    Clear,
    /// Starts over: the words gone, English, no count, and where every list goes on the word
    /// keyboard.
    Reset(bool),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// Handles one message and gives the effects.
pub fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Never> {
    match msg {
        // The words are a secret: with a stick in no word, letter or erase goes in, and nothing
        // is filled or put (SECURITY-MODEL, "A stick plugged in while a vault is open"). The grid
        // holds that gate, not its owner; a clear, a reset and the count still go.
        Msg::Letter(_)
        | Msg::Pick(_)
        | Msg::Key(..)
        | Msg::Fill(_)
        | Msg::Put(..)
        | Msg::Press(Press::Back)
            if cx.view.facts.stick_in() => {}
        Msg::Press(press) => press_in(state, press),
        Msg::Letter(c) => {
            state.last = None;
            if let Some(w) = state.keys.as_mut() {
                if let Some(at) = w.caret_key(Key::Char(c), state.keyed_at, state.masked) {
                    state.keyed_at = at;
                    return Effects::none();
                }
                w.type_char(c);
                state.shift = false;
                if w.word_whole() {
                    w.take_typed();
                }
            }
        }
        Msg::Pick(n) => {
            state.last = None;
            state.keyed_at = None;
            if let Some(w) = state.keys.as_mut() {
                w.commit_candidate(usize::from(n));
            }
        }
        Msg::Key(key, numbers) => state.last = Some(key_in(state, key, numbers)),
        Msg::Fill(text) => state.fill(text.as_str()),
        Msg::Put(at, idx) => {
            if usize::from(at) < LANGUAGES.len() && (at == 0 || state.other_lists) {
                state.put_words(at, &idx);
            }
        }
        Msg::Place(to) => state.place(to),
        Msg::Clear => state.clear_words(),
        // The counts and lists offered are the owner's, kept over a start again.
        Msg::Reset(on_keys) => {
            let (counts, other_lists, masked) = (state.counts, state.other_lists, state.masked);
            *state = State::new(on_keys);
            state.masked = masked;
            state.counts = counts;
            state.other_lists = other_lists;
        }
    }
    Effects::none()
}

fn press_in(state: &mut State, press: Press) {
    state.last = None;
    match press {
        Press::Count(n) => {
            if state.counts.contains(&n) {
                state.count = n;
            }
        }
        Press::Language(i) => {
            if let Some(&lang) = LANGUAGES.get(usize::from(i))
                && (i == 0 || state.other_lists)
            {
                state.choose_language(i, lang);
            }
        }
        Press::Languages => state.languages = state.other_lists && !state.languages,
        Press::Back => {
            if let Some(w) = state.keys.as_mut() {
                match w.caret_key(Key::Backspace, state.keyed_at, state.masked) {
                    Some(at) => state.keyed_at = at,
                    None => w.backspace(),
                }
            }
        }
        Press::Shift => state.shift = !state.shift,
    }
}

/// One key of the computer's keyboard into the entry of a list with a keyboard of its own, or the
/// text of a Latin list.
fn key_in(state: &mut State, key: Key, numbers: bool) -> WordKey {
    let lang = state.language();
    if let Some(w) = state.keys.as_mut() {
        if let Some(at) = w.caret_key(key, state.keyed_at, state.masked) {
            state.keyed_at = at;
            return WordKey::Edited;
        }
        state.keyed_at = None;
        return match key {
            Key::Char(' ') | Key::Tab => {
                w.take_typed();
                WordKey::Edited
            }
            Key::Char(c) => {
                w.type_char(c);
                if w.word_whole() {
                    w.take_typed();
                }
                WordKey::Edited
            }
            Key::Backspace => {
                w.backspace();
                WordKey::Edited
            }
            Key::Enter => WordKey::Enter,
            Key::Escape => WordKey::Escape,
            _ => WordKey::Ignored,
        };
    }
    words::word_key_at(&mut state.typed, &mut state.at, lang, numbers, key)
}
