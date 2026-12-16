//! The keys of the word list's sheet: while it is the top sheet every key is its own.

use faraday_kernel::FrameSheet;
use faraday_port::event::{Input, Key};

use crate::frame::word_list_keys;

/// Invariant: While the word list is the top sheet, every key but Tab and Shift-Tab and the mouse's forward button reach the sheet, so none reaches the page under it; with no sheet up the sheet takes none, and Tab stays with the focus ring.
/// Regression: Keys other than the typed ones, Escape and Back fell through the sheet's hook to the handlers after it, and the sheet's comment said they were taken.
/// Owner: app
#[test]
fn the_word_list_takes_every_key_but_the_focus_ring_s() {
    let up = [FrameSheet::WordList];
    for input in [
        Input::Key(Key::Char('a')),
        Input::Key(Key::Backspace),
        Input::Key(Key::Enter),
        Input::Key(Key::Delete),
        Input::Key(Key::Left),
        Input::Key(Key::Home),
        Input::Key(Key::Escape),
        Input::Back,
        Input::Forward,
    ] {
        assert!(word_list_keys(&up, &input).is_some(), "{input:?}");
        assert!(
            word_list_keys(&[], &input).is_none(),
            "{input:?} with no sheet"
        );
    }
    for key in [Key::Tab, Key::BackTab] {
        assert!(word_list_keys(&up, &Input::Key(key)).is_none(), "{key:?}");
    }
}
