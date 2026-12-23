//! Practice's **Use a sample** and **Paste words** on Add a key (`docs/MODES.md` §6, §6.1): each
//! puts what it has in as the person's own typing would, and the flow goes on from there. Both
//! stand in the host strip, handed through the aids, and neither is drawn in the field.
//!
//! Which sample comes next is a lookup against the keys held, by a cursor kept on the state
//! beside the field (`state::Sample`); nothing is derived here.

use faraday_forms::Form;
use faraday_kernel::{Ctx, Effects, SampleText, View};
use faraday_port::Failure;
use faraday_port::ask::Clipboard;
use faraday_text::secret::SecretText;
use faraday_ways_in as ways;
use faraday_word_grid as grid;

use crate::state::{Problem, State};
use crate::{Msg, Out};

/// The word counts a key has, as the grid's count chips give them.
const COUNTS: [u8; 5] = [12, 15, 18, 21, 24];

/// Whether Add a key's field is empty: no word taken or begun on the words form, no part typed
/// on a form of parts.
fn empty(state: &State) -> bool {
    match state.form() {
        Form::Words => state.ways.grid().is_empty(),
        Form::Slip39 | Form::Codex32 | Form::Xor => state.line().is_empty(),
        Form::Krux | Form::Xprv | Form::HexSeed | Form::Electrum => false,
    }
}

/// Whether Use a sample is on offer now: in Practice with samples, on a form that has some, while
/// the field is empty and has not been typed in this visit, and nothing is held for an answer.
pub(crate) fn offered(state: &State, view: &View<'_>) -> bool {
    view.mode.practice
        && view.mode.samples.is_some_and(|s| !s.texts.is_empty())
        && view.facts.may_load_keys()
        && !state.sample.typed
        && state.clash.is_none()
        && !state.adding
        && empty(state)
}

/// Whether Paste words is on offer now: the words form, empty, in Practice, where the host has a
/// clipboard.
pub(crate) fn paste_offered(state: &State, view: &View<'_>) -> bool {
    pasting(view)
        && state.form() == Form::Words
        && !state.adding
        && view.facts.may_load_keys()
        && state.ways.grid().is_empty()
}

/// Whether a paste is taken at all: in Practice and on the test networks, never on Mainnet,
/// where the host has a clipboard (the device has none).
fn pasting(view: &View<'_>) -> bool {
    ways::may_paste(view)
}

/// The words sample for the key Add a key was begun for, when it is for one key, or for any key
/// the spend's wallet is short of (`main`'s `entry_wanted_sample`).
fn wanted(state: &State, view: &View<'_>) -> Option<&'static SampleText> {
    let wants = |fp: [u8; 4]| match state.begun.wanted {
        Some(wanted) => wanted.0 == fp,
        None => {
            let fp = faraday_bip::keys::Fingerprint(fp);
            let wallet = state.begun.wallet.and_then(|w| view.session.wallet(w));
            view.session.keys().find(fp).is_none()
                && wallet
                    .is_some_and(|w| w.policy.keys().iter().any(|k| k.fingerprint() == Some(fp)))
        }
    };
    view.mode
        .samples?
        .texts
        .iter()
        .find(|t| t.form == Form::Words.code() && t.plain.is_some_and(wants))
}

/// A press of Use a sample.
pub(crate) fn put(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let view = &cx.view;
    if !offered(state, view) {
        return Effects::none();
    }
    let Some(samples) = view.mode.samples else {
        return Effects::none();
    };
    state.problem = None;
    if state.form() == Form::Words {
        // The next words sample of the word count chosen, unless the key is asked for by name.
        let at = COUNTS
            .iter()
            .position(|n| usize::from(*n) == state.ways.grid().chosen())
            .unwrap_or(0);
        let chosen = wanted(state, view)
            .map(|t| (t, state.sample.next_words[at]))
            .or_else(|| {
                let count = usize::from(COUNTS[at]);
                samples.next_text(view.session.keys(), state.sample.next_words[at], |t| {
                    t.form == Form::Words.code() && t.plain.is_some() && t.words() == count
                })
            });
        let Some((text, next)) = chosen else {
            return Effects::none();
        };
        state.sample.next_words[at] = next;
        put_words(state, text.parts.first().copied().unwrap_or(""), cx);
    } else {
        let Some(part) = next_part(state, view) else {
            return Effects::none();
        };
        crate::add::fill_line(state, part, cx);
        state.already = false;
    }
    Effects::none()
}

/// The words in the grid, as typed: the samples' words are English, whatever list was chosen.
fn put_words(state: &mut State, words: &str, cx: &Ctx<'_>) {
    if state.ways.grid().language_at() != 0 {
        let english = grid::Msg::Press(grid::Press::Language(0));
        let _ = ways::update(&mut state.ways, ways::Msg::Grid(english), cx);
    }
    let fill = grid::Msg::Fill(SecretText::of(words));
    let _ = ways::update(&mut state.ways, ways::Msg::Grid(fill), cx);
    state.on_passphrase = false;
    state.grid_pressed = true;
}

/// The part Use a sample gives on a form of parts: the next part of the set begun, else the
/// first part of the first set not loaded.
fn next_part(state: &mut State, view: &View<'_>) -> Option<&'static str> {
    let form = state.form();
    let samples = view.mode.samples?;
    let code = form.code();
    let have = state.parts.count(form);
    let begun = state
        .sample
        .begun
        .filter(|_| have > 0)
        .and_then(|i| samples.texts.get(usize::from(i)))
        .filter(|t| t.form == code && have < t.parts.len());
    if let Some(t) = begun {
        return t.parts.get(have).copied();
    }
    let (text, next) = samples.next_text(view.session.keys(), state.sample.next_set, |t| {
        t.form == code && t.plain.is_some() && !t.parts.is_empty()
    })?;
    state.sample.next_set = next;
    state.sample.begun = samples
        .texts
        .iter()
        .position(|t| core::ptr::eq(t, text))
        .and_then(|i| u8::try_from(i).ok());
    text.parts.first().copied()
}

/// A press of Paste words, or Ctrl+V on a form typed: the clipboard is asked for.
pub(crate) fn paste(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let typed = state.form() == Form::Words || ways::types_in_field(state.form());
    if !pasting(&cx.view) || !typed || state.adding {
        return Effects::none();
    }
    let ticket = state.paste.begin();
    Effects::none().ask(Clipboard, ticket, Msg::Pasted)
}

/// The clipboard's answer to a paste: a whole key's words, checked as typed words are (every
/// word on the list, a count a key has) and put in the grid, where Add key checks the rest.
pub(crate) fn pasted(
    state: &mut State,
    ticket: faraday_kernel::Ticket,
    answer: Result<SecretText, Failure>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if !state.paste.take(ticket) {
        return Effects::none();
    }
    let Ok(text) = answer else {
        return Effects::none();
    };
    if ways::types_in_field(state.form()) {
        return pasted_line(state, &text, cx);
    }
    if state.form() != Form::Words {
        return Effects::none();
    }
    let words: Vec<&str> = text.as_str().split_whitespace().collect();
    if words.is_empty() {
        return Effects::none();
    }
    let language = state.ways.grid().language();
    state.problem = None;
    if let Some(at) = words
        .iter()
        .position(|w| grid::typed_index(language, &w.to_lowercase()).is_none())
    {
        state.problem = Some(Problem::NotInList {
            at: u16::try_from(at + 1).unwrap_or(u16::MAX),
            language: state.ways.grid().language_at(),
        });
        return Effects::none();
    }
    if !COUNTS.iter().any(|n| usize::from(*n) == words.len()) {
        state.problem = Some(Problem::PastedCount(words.len()));
        return Effects::none();
    }
    let lowered = words
        .iter()
        .map(|w| w.to_lowercase())
        .collect::<Vec<_>>()
        .join(" ");
    let _ = ways::update(&mut state.ways, ways::Msg::Grid(grid::Msg::Clear), cx);
    let fill = grid::Msg::Fill(SecretText::of(&lowered));
    let _ = ways::update(&mut state.ways, ways::Msg::Grid(fill), cx);
    state.on_passphrase = false;
    state.grid_pressed = true;
    // A paste is typing: the sample aid is gone for the visit.
    state.sample.typed = true;
    Effects::none()
}

/// The clipboard's answer on a form typed in the text field: the ways-in part puts the text in
/// the field as typing would, or takes none of it.
fn pasted_line(state: &mut State, text: &SecretText, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    state.problem = None;
    if ways::paste(&mut state.ways, text, cx) {
        state.already = false;
        state.checking.forget();
        // A paste is typing: the sample aid is gone for the visit.
        state.sample.typed = true;
        if state.form() == Form::Xprv {
            crate::add::read_xprv(state, cx);
        }
    }
    Effects::none()
}
