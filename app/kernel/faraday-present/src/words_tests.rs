//! The word grid builder: the route it declares for the list's keyboard and its live keys.

use faraday_app_test::{TestView, seen};
use faraday_organisms::content::Block;
use faraday_organisms::keyboard::{KeyboardKind, key_bit};
use faraday_organisms::{KeyKind, Offered, Pressed, WordGridModel};
use faraday_port::event::{Key, Typed};
use faraday_word_grid::{Msg, Press as GridPress, Read, State, update};

use crate::{Grid, word_grid};

#[derive(Clone, PartialEq, Debug, Pressed)]
enum Press {
    Count(u8),
    Key(Typed),
    Pick(u8),
    At(usize),
    Field,
}

fn route_of(state: &State) -> (KeyKind, Option<u64>, bool) {
    let count = |n: u8| Offered::Yes(Press::Count(n));
    let blocks = word_grid(
        &Read::of(state),
        &Grid {
            count_label: "{} words",
            heading: None,
            count: &count,
            key: Press::Key,
            pick: Press::Pick,
            place: Press::At,
            field: Offered::Yes(Press::Field),
            online: false,
            focused: true,
        },
    );
    for b in &blocks {
        if let Block::Words(WordGridModel::Cells { keys, .. }) = b {
            return (keys.kind(), keys.live_keys(), keys.places());
        }
    }
    panic!("the grid draws its cells");
}

/// Invariant: A list typed on a keyboard of its own raises that keyboard through the route, with a kana that starts no word dimmed; the BIP-39 letters are dimmed by what the typed ones can become, and a press on a cell places the caret.
/// Regression: The route named only text or BIP-39 words, so Japanese was typed on the Latin letters and no key was ever dimmed.
/// Owner: app
#[test]
fn the_route_names_the_lists_keyboard_and_its_live_keys() {
    let view = TestView::device();
    let mut s = State::new();
    let (kind, live, places) = route_of(&s);
    assert_eq!(kind, KeyKind::Words);
    assert!(places);
    assert!(live.is_some_and(|m| m & key_bit(KeyboardKind::Bip39, 'q') != 0));
    for c in "zo".chars() {
        let _ = seen(update(&mut s, Msg::Key(Key::Char(c), false), &view.ctx()));
    }
    let (_, live, _) = route_of(&s);
    let live = live.unwrap_or(0);
    assert!(live & key_bit(KeyboardKind::Bip39, 'o') != 0);
    assert_eq!(live & key_bit(KeyboardKind::Bip39, 'a'), 0);

    let _ = seen(update(
        &mut s,
        Msg::Press(GridPress::Language(6)),
        &view.ctx(),
    ));
    let (kind, live, _) = route_of(&s);
    assert_eq!(kind, KeyKind::Kana);
    let live = live.unwrap_or(0);
    let (a, n) = (
        key_bit(KeyboardKind::Kana, '\u{3042}'),
        key_bit(KeyboardKind::Kana, '\u{3093}'),
    );
    assert!(a != 0 && n != 0, "both are keys of the kana keyboard");
    assert!(live & a != 0, "the first kana of a word is live");
    assert_eq!(live & n, 0, "no word starts with ん");
}

/// The entry on the Japanese list, typed on a keyboard of its own.
fn japanese(view: &TestView) -> State {
    let mut s = State::new();
    let _ = seen(update(
        &mut s,
        Msg::Press(GridPress::Language(6)),
        &view.ctx(),
    ));
    s
}

/// The words the grid's cells draw, in order, and the cell the caret stands in.
fn cells_of(state: &State) -> (Vec<String>, Option<usize>) {
    let count = |n: u8| Offered::Yes(Press::Count(n));
    let blocks = word_grid(
        &Read::of(state),
        &Grid {
            count_label: "{} words",
            heading: None,
            count: &count,
            key: Press::Key,
            pick: Press::Pick,
            place: Press::At,
            field: Offered::Yes(Press::Field),
            online: false,
            focused: true,
        },
    );
    for b in &blocks {
        if let Block::Words(WordGridModel::Cells { cells, .. }) = b {
            let words = cells.iter().map(|c| c.word.as_str().to_string()).collect();
            return (words, cells.iter().position(|c| c.caret.is_some()));
        }
    }
    panic!("the grid draws its cells");
}

/// Invariant: On a list's own keyboard the keys typed for the next word stand in its cell with the caret; a taken word opened again stands there with its keys, and the words after it stay in their cells.
/// Regression: The next word's cell stayed empty while it was typed, and opening a taken word took every word after it off the screen (main's `keyed_cells`).
/// Owner: app
#[test]
fn a_lists_own_keyboard_draws_the_keys_typed_in_their_cell() {
    let view = TestView::device();
    let mut s = japanese(&view);
    // Two words, each taken once its last kana is typed, and the start of others.
    for c in "あいさつあいこくしんあい".chars() {
        let _ = seen(update(&mut s, Msg::Key(Key::Char(c), false), &view.ctx()));
    }
    assert_eq!(
        cells_of(&s),
        (
            ["あいさつ", "あいこくしん", "あい"]
                .map(String::from)
                .to_vec(),
            Some(2)
        )
    );
    // A press at the end of the first word's cell opens it.
    let first = faraday_word_grid::STRIDE - 1;
    let _ = seen(update(&mut s, Msg::Place(first), &view.ctx()));
    assert_eq!(
        cells_of(&s),
        (
            ["あいさつ", "あいこくしん", "あい"]
                .map(String::from)
                .to_vec(),
            Some(0)
        )
    );
}

/// Invariant: An entry made to hide its words once taken keeps a taken word's cell and draws none of its letters, on a list's own keyboard and on the computer's, a taken word opened again included; the word being typed is drawn in full.
/// Regression: A taken word's letters stayed in its cell, or came back when it was opened again (main's `Cells::masked`).
/// Owner: app
#[test]
fn an_entry_made_to_hide_draws_no_letters_of_a_taken_word() {
    let view = TestView::device();
    // Two cells, the first with something in it and none of its word, the second as typed.
    let hidden = |state: &State, begun: &str, caret: usize| {
        let (cells, at) = cells_of(state);
        assert_eq!(at, Some(caret));
        assert_eq!(cells.len(), 2, "{cells:?}");
        assert!(!cells[0].is_empty(), "the taken word keeps its cell");
        assert!(!cells[0].contains(begun), "{cells:?}");
        assert_eq!(cells[1], begun);
    };
    let mut keyed = japanese(&view).hidden_once_taken();
    for c in "あいさつあい".chars() {
        let _ = seen(update(
            &mut keyed,
            Msg::Key(Key::Char(c), false),
            &view.ctx(),
        ));
    }
    hidden(&keyed, "あい", 1);
    let _ = seen(update(&mut keyed, Msg::Place(0), &view.ctx()));
    hidden(&keyed, "あい", 0);
    let mut typed = State::new().hidden_once_taken();
    for c in "zoo z".chars() {
        let _ = seen(update(
            &mut typed,
            Msg::Key(Key::Char(c), false),
            &view.ctx(),
        ));
    }
    hidden(&typed, "z", 1);
}
