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
    let mut s = State::new(false);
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
