//! The text field's rules: what it takes and refuses, an edit inside the text, a press and a drag,
//! what a lock leaves of what was typed, and the marks drawn for invisible characters.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{AtLock, Message};
use faraday_port::event::Key;
use faraday_text::secret::SecretText;

use crate::visible::{BREAK_MARK, HIDDEN_MARK, first_line, visible};
use crate::{Edit, Last, Line, Msg, Press, Refused, Rules, State, update};

fn send(state: &mut State, msg: Msg) {
    let view = TestView::device();
    let _ = seen(update(state, msg, &view.ctx()));
}

fn key(state: &mut State, key: Key) -> Last {
    send(state, Msg::Key(key));
    state.last()
}

fn type_in(state: &mut State, text: &str) {
    for c in text.chars() {
        let _ = key(state, Key::Char(c));
    }
}

fn fill(state: &mut State, text: &str) {
    send(state, Msg::Fill(SecretText::of(text)));
}

fn text(state: &State) -> &str {
    state.secret().as_str()
}

/// Invariant: A control character is no key of a field: the text, the caret and the selection are as they were, and a character that only draws as a mark (a zero-width one) is typed.
/// Regression: A control character typed or pasted into a field is kept in the text and draws as nothing, so a passphrase or an address differs from what the person sees.
/// Owner: app
#[test]
fn a_control_character_is_no_key_of_a_field() {
    let mut s = State::new(Rules::public());
    type_in(&mut s, "ab");
    for c in ['\u{7}', '\r', '\n', '\u{85}', '\u{7f}'] {
        assert_eq!(key(&mut s, Key::Char(c)), Last::Ignored, "{c:?}");
    }
    assert_eq!(text(&s), "ab");
    assert_eq!(key(&mut s, Key::Char('\u{200b}')), Last::Typed);
    assert_eq!(text(&s), "ab\u{200b}");
}

/// Invariant: A field's fixed characters stay: Home, Left and a selection stop after them, Backspace there erases nothing, and a select-all press or Shift with Home selects only what follows them, so what is typed goes after them.
/// Regression: The caret goes into Vanity's fixed `bc1q` and a character typed there is refused as one an address cannot begin with, or an erase or a selection takes the fixed part.
/// Owner: app
#[test]
fn the_caret_stays_after_a_fields_fixed_characters() {
    let mut s = State::new(Rules::public());
    fill(&mut s, "bc1qx");
    let _ = key(&mut s, Key::Home);
    send(&mut s, Msg::Floor(4));
    assert_eq!(
        s.edit().caret,
        Some(4),
        "from before them, after them at once"
    );
    let _ = key(&mut s, Key::Home);
    assert_eq!(s.edit().caret, Some(4));
    let _ = key(&mut s, Key::Left);
    assert_eq!(s.edit().caret, Some(4));
    assert_eq!(key(&mut s, Key::Backspace), Last::Ignored);
    assert_eq!(key(&mut s, Key::Char('y')), Last::Typed);
    assert_eq!(text(&s), "bc1qyx");
    let _ = key(&mut s, Key::End);
    send(&mut s, Msg::Shift(true));
    let _ = key(&mut s, Key::Home);
    send(&mut s, Msg::Shift(false));
    assert_eq!(s.edit().selected(6), Some((4, 6)));
    let _ = key(&mut s, Key::Backspace);
    assert_eq!(text(&s), "bc1q");
    type_in(&mut s, "zz");
    send(&mut s, Msg::Press(Press::All(0)));
    assert_eq!(s.edit().selected(6), Some((4, 6)));
    assert_eq!(key(&mut s, Key::Char('w')), Last::Typed);
    assert_eq!(text(&s), "bc1qw");
}

/// Invariant: A press placed in a field puts the caret where it landed, so the next character goes in there; never inside the field's fixed characters, past the text's end, or (with Shift held) without selecting from where the caret was.
/// Regression: A press on a field only gives it the typing and leaves the caret where it was, so a character goes in at the end and not where the person pressed.
/// Owner: app
#[test]
fn a_press_puts_the_caret_where_it_landed() {
    let mut s = State::new(Rules::public());
    fill(&mut s, "bc1qxyz");
    send(&mut s, Msg::Floor(4));
    send(&mut s, Msg::Press(Press::At(5)));
    assert_eq!(s.edit().caret, Some(5));
    assert_eq!(key(&mut s, Key::Char('w')), Last::Typed);
    assert_eq!(text(&s), "bc1qxwyz");
    send(&mut s, Msg::Press(Press::At(1)));
    assert_eq!(s.edit().caret, Some(4));
    send(&mut s, Msg::Press(Press::At(40)));
    assert_eq!(s.edit().caret, None, "the caret at the end");
    send(&mut s, Msg::Shift(true));
    send(&mut s, Msg::Press(Press::At(6)));
    send(&mut s, Msg::Shift(false));
    assert_eq!(s.edit().selected(8), Some((6, 8)));
    // Another text put in is typed on at its end.
    fill(&mut s, "bc1qxyz");
    assert_eq!(key(&mut s, Key::Char('w')), Last::Typed);
    assert_eq!(text(&s), "bc1qxyzw");
}

/// Invariant: A double press on a field selects all of it after its fixed characters, so the next character replaces the lot; a double press over all of it puts the caret where it landed.
/// Regression: A double press only places the caret as a single press does, or selects the fixed characters too, so typing over the field erases Vanity's fixed start.
/// Owner: app
#[test]
fn a_double_press_selects_all_after_the_fixed_characters() {
    let mut s = State::new(Rules::public());
    fill(&mut s, "bc1qxyz");
    send(&mut s, Msg::Floor(4));
    send(&mut s, Msg::Press(Press::placed(5, true, false)));
    assert_eq!(s.edit().selected(7), Some((4, 7)));
    send(&mut s, Msg::Press(Press::placed(5, true, false)));
    assert_eq!((s.edit().caret, s.edit().selected(7)), (Some(5), None));
    send(&mut s, Msg::Press(Press::placed(6, true, false)));
    assert_eq!(key(&mut s, Key::Char('w')), Last::Typed);
    assert_eq!(text(&s), "bc1qw");
}

/// Invariant: A word field typed in Latin letters takes ASCII letters (as lower case) and the space, at the end and inside the text, and refuses every other character with its reason.
/// Regression: An accented letter or a digit typed inside a Latin word field is accepted, so a word that is on no list reaches the seed.
/// Owner: app
#[test]
fn a_latin_word_field_takes_ascii_letters_and_space_only() {
    let mut s = State::new(Rules::public().latin());
    type_in(&mut s, "Abandon ab");
    assert_eq!(text(&s), "abandon ab");
    for c in ['é', '7', '-', 'ß'] {
        assert_eq!(key(&mut s, Key::Char(c)), Last::Refused(Refused::Letters));
    }
    let _ = key(&mut s, Key::Home);
    assert_eq!(key(&mut s, Key::Char('é')), Last::Refused(Refused::Letters));
    assert_eq!(key(&mut s, Key::Char('Z')), Last::Typed);
    assert_eq!(text(&s), "zabandon ab");
    assert_eq!(s.edit().caret, Some(1));
}

/// Invariant: A letters-and-digits field takes ASCII letters (as lower case) and the digits 0 to 9, and refuses the space and every other character with its reason.
/// Regression: A codex32 string typed with a space or a symbol in it is accepted, so the string the person sees is not the one the key is read from.
/// Owner: app
#[test]
fn a_letters_and_digits_field_takes_no_space() {
    let mut s = State::new(Rules::secret().alnum());
    type_in(&mut s, "MS10te5t");
    assert_eq!(text(&s), "ms10te5t");
    for c in [' ', '-', 'é', '_'] {
        assert_eq!(key(&mut s, Key::Char(c)), Last::Refused(Refused::Letters));
    }
    assert_eq!(text(&s), "ms10te5t");
}

/// Invariant: A number field takes the digits 0 to 9, at the end and inside the text, and refuses every other character with its reason; a field started filled shows its text.
/// Regression: A letter, a sign or a space typed in a number field is accepted, so a count the field shows is not a number.
/// Owner: app
#[test]
fn a_number_field_takes_digits_only() {
    let mut s = State::filled(Rules::public().digits(), "100000");
    assert_eq!(text(&s), "100000");
    for c in ['a', '-', ' ', '.', '٣'] {
        assert_eq!(key(&mut s, Key::Char(c)), Last::Refused(Refused::Digits));
    }
    assert_eq!(text(&s), "100000");
    let _ = key(&mut s, Key::Home);
    assert_eq!(key(&mut s, Key::Char('2')), Last::Typed);
    assert_eq!(text(&s), "2100000");
}

/// Invariant: A capped field that would take less than was typed keeps its original text and its caret, whether the characters go in at the end or inside it; a text over the cap is not filled in.
/// Regression: An edit inside a field at its cap drops the end of the text it pushed past the cap, so what is kept is a shortened text the person never typed.
/// Owner: app
#[test]
fn a_capped_field_that_takes_less_keeps_the_original() {
    let mut s = State::new(Rules::public().capped(4));
    type_in(&mut s, "abcd");
    assert_eq!(key(&mut s, Key::Char('e')), Last::Refused(Refused::TooLong));
    let _ = key(&mut s, Key::Left);
    let _ = key(&mut s, Key::Left);
    let before = s.edit();
    assert_eq!(key(&mut s, Key::Char('x')), Last::Refused(Refused::TooLong));
    assert_eq!((text(&s), s.edit()), ("abcd", before));
    // A multi-byte character counts in bytes.
    let mut t = State::new(Rules::public().capped(4));
    type_in(&mut t, "abc");
    assert_eq!(key(&mut t, Key::Char('é')), Last::Refused(Refused::TooLong));
    fill(&mut t, "abcde");
    assert_eq!(t.last(), Last::Refused(Refused::TooLong));
    assert_eq!(text(&t), "abc");
}

/// Invariant: Left, Right, Home, End, Backspace, Delete and a typed character act at the caret and on the selection; Shift grows the selection, and a typed character replaces it.
/// Regression: Backspace inside a field deletes its last character, or a selection is kept when a character is typed over it.
/// Owner: app
#[test]
fn an_edit_inside_the_text_is_made_where_the_caret_is() {
    let mut s = State::new(Rules::public());
    type_in(&mut s, "abcd");
    let _ = key(&mut s, Key::Left);
    let _ = key(&mut s, Key::Left);
    assert_eq!(key(&mut s, Key::Backspace), Last::Typed);
    assert_eq!((text(&s), s.edit().caret), ("acd", Some(1)));
    assert_eq!(key(&mut s, Key::Delete), Last::Typed);
    assert_eq!(text(&s), "ad");
    type_in(&mut s, "xy");
    assert_eq!((text(&s), s.edit().caret), ("axyd", Some(3)));
    send(&mut s, Msg::Shift(true));
    let _ = key(&mut s, Key::Home);
    assert_eq!(s.edit().selected(4), Some((0, 3)));
    send(&mut s, Msg::Shift(false));
    assert_eq!(key(&mut s, Key::Char('Q')), Last::Typed);
    assert_eq!((text(&s), s.edit().caret), ("Qd", Some(1)));
    let _ = key(&mut s, Key::End);
    assert_eq!(s.edit(), Edit::default());
    assert_eq!(key(&mut s, Key::Delete), Last::Ignored);
}

/// Invariant: Up and Down move the caret a line only in a field of several lines, and on its first or last line they are left to the screen to scroll.
/// Regression: Up in a one-line field jumps the caret to its start, or Down on the last line of a message is swallowed so the page does not scroll.
/// Owner: app
#[test]
fn up_and_down_move_the_caret_only_in_a_field_of_several_lines() {
    let lines = vec![
        Line {
            first: 0,
            edges: vec![0, 10, 20, 30],
        },
        Line {
            first: 3,
            edges: vec![0, 10, 20, 30],
        },
    ];
    let mut one = State::new(Rules::public());
    let mut many = State::new(Rules::public().multiline());
    for s in [&mut one, &mut many] {
        type_in(s, "abcdef");
        send(s, Msg::Drawn(lines.clone()));
        let _ = key(s, Key::Left);
        let _ = key(s, Key::Left);
    }
    assert_eq!(key(&mut one, Key::Up), Last::Ignored);
    assert_eq!(one.edit().caret, Some(4));
    assert_eq!(key(&mut many, Key::Up), Last::Moved);
    assert_eq!(many.edit().caret, Some(1));
    assert_eq!(key(&mut many, Key::Up), Last::Ignored);
    assert_eq!(key(&mut many, Key::Down), Last::Moved);
    assert_eq!(many.edit().caret, Some(4));
    // A line's first character is of that line, not at the end of the one before.
    send(&mut many, Msg::Press(Press::At(3)));
    assert_eq!(key(&mut many, Key::Up), Last::Moved);
    assert_eq!(many.edit().caret, Some(0));
}

/// Invariant: What was typed is gone from the field and from its view after a lock, the field says it holds a secret while it does, and no print of the field shows the text.
/// Regression: A field's text, or the window of it kept for drawing, stays in the app's state after a lock, or its Debug print writes what was typed.
/// Owner: app
#[test]
fn a_lock_wipes_what_was_typed_and_a_print_shows_none_of_it() {
    let mut s = State::new(Rules::public());
    assert!(!s.holds().typed);
    type_in(&mut s, "hunter2");
    assert!(s.holds().typed);
    assert!(!format!("{s:?}").contains("hunter"));
    let m = Msg::Key(Key::Char('q'));
    assert!(m.public().is_none());
    send(&mut s, Msg::Press(Press::At(2)));
    s.at_lock();
    assert!(s.is_empty() && !s.holds().typed);
    assert_eq!(s.edit(), Edit::default());
    assert_eq!((s.read(0).window(), s.read(0).first()), ("", 0));
}

/// Invariant: A control character other than a newline is drawn as one mark, a line break other than a newline as another, and a zero-width or formatting character as the first, one mark for one character; a text with none is shown as it is.
/// Regression: A control or zero-width character in a signed message or an address is drawn as nothing, so a person signs or checks text that differs from what they read.
/// Owner: app
#[test]
fn invisible_characters_are_drawn_as_marks() {
    let shown = visible("a\u{7}b\u{200b}c\u{ad}d\re\u{2028}f\ng");
    assert_eq!(
        shown,
        format!("a{HIDDEN_MARK}b{HIDDEN_MARK}c{HIDDEN_MARK}d{BREAK_MARK}e{BREAK_MARK}f\ng")
    );
    assert!(matches!(
        visible("plain\ntext"),
        std::borrow::Cow::Borrowed(_)
    ));
    assert_eq!(first_line("\n\u{200b}x\ny"), format!("{HIDDEN_MARK}x"));
    // From every part of the list of them: joiners, direction overrides, a variation selector, a
    // byte order mark, a tag; and the characters beside them are left.
    let marked = "\u{34f}\u{61c}\u{180e}\u{200d}\u{202e}\u{2066}\u{3164}\u{fe0f}\u{feff}\u{fffb}\u{1d173}\u{e0001}\u{e0fff}";
    for c in marked.chars() {
        assert_eq!(visible(&c.to_string()), HIDDEN_MARK.to_string(), "{c:?}");
    }
    for c in "é\u{2010}한\u{ff01}😀".chars() {
        assert_eq!(visible(&c.to_string()), c.to_string());
    }
}

/// Invariant: A text of a megabyte is in view as at most twice the window of characters round the caret, worked out when the text or the caret changes: the field's read of it at the end, after Home and after a move into the middle hands the same few characters whatever the text's length, with the caret and the selection counted in them, and a short text is in view whole.
/// Regression: Drawing a long field measured the whole text, up to a megabyte, on every frame, or the window stayed where the caret was before a key moved it.
/// Owner: app
#[test]
fn a_megabyte_text_is_in_view_as_a_window_round_the_caret() {
    use crate::WINDOW;
    let mut s = State::new(Rules::public().capped(1 << 20));
    type_in(&mut s, "abc");
    assert_eq!((s.read(0).window(), s.read(0).first()), ("abc", 0));
    let long = format!(
        "{}{}{}",
        "a".repeat(1 << 18),
        "b".repeat(1 << 18),
        "c".repeat((1 << 20) - (1 << 19))
    );
    assert_eq!(long.len(), 1 << 20);
    fill(&mut s, &long);
    let at_end = s.read(0);
    assert!(at_end.window().chars().count() <= 2 * WINDOW);
    assert!(at_end.window().ends_with("ccc") && !at_end.window().contains('a'));
    assert_eq!(at_end.first(), (1 << 20) - WINDOW);
    assert_eq!(at_end.window_edit(), Edit::default());
    let _ = key(&mut s, Key::Home);
    let at_home = s.read(0);
    assert!(at_home.window().starts_with("aaa") && !at_home.window().contains('c'));
    assert_eq!((at_home.first(), at_home.window_edit().caret), (0, Some(0)));
    // Into the middle: the caret is a window's length in, the window round it.
    for _ in 0..WINDOW + 3 {
        let _ = key(&mut s, Key::Right);
    }
    let middle = s.read(0);
    assert!(middle.window().chars().count() <= 2 * WINDOW);
    assert_eq!(middle.first(), 3);
    assert_eq!(middle.window_edit().caret, Some(WINDOW));
    // A selection from the start reaches past the window and is held to its edge.
    send(&mut s, Msg::Shift(true));
    let _ = key(&mut s, Key::Home);
    let selected = s.read(0);
    assert_eq!(selected.window_edit().anchor, Some(WINDOW));
}

/// Invariant: A drag across a field's characters selects from where it began to where it is, whichever way it goes, never into the fixed characters, and a character typed replaces the selection.
/// Regression: A drag moves the caret only, or restarts its selection at each step, so what it went over is not selected.
/// Owner: app
#[test]
fn a_drag_selects_from_where_it_began_to_where_it_is() {
    let mut s = State::new(Rules::public());
    fill(&mut s, "abcdef");
    send(&mut s, Msg::Press(Press::placed(1, false, false)));
    send(&mut s, Msg::Press(Press::placed(3, false, true)));
    send(&mut s, Msg::Press(Press::placed(4, false, true)));
    assert_eq!(s.edit().selected(6), Some((1, 4)));
    send(&mut s, Msg::Press(Press::placed(0, false, true)));
    assert_eq!(s.edit().selected(6), Some((0, 1)));
    send(&mut s, Msg::Press(Press::placed(4, false, true)));
    assert_eq!(key(&mut s, Key::Char('x')), Last::Typed);
    assert_eq!(text(&s), "axef");
    send(&mut s, Msg::Floor(2));
    send(&mut s, Msg::Press(Press::placed(3, false, false)));
    send(&mut s, Msg::Press(Press::placed(0, false, true)));
    assert_eq!(s.edit().selected(4), Some((2, 3)));
}

/// Invariant: With a stick in, a secret field (seed words, a share) takes no key, no fill and no press, and its text and its caret stay as they were; a plain field takes them still, and a clear still empties the secret one.
/// Regression: Seed words were typed into a field with a stick attached unless each feature remembered to refuse the key.
/// Owner: app
#[test]
fn a_secret_field_takes_nothing_with_a_stick_in() {
    let stick = TestView::device().with_stick_attached();
    let to = |state: &mut State, msg: Msg| {
        let _ = seen(update(state, msg, &stick.ctx()));
    };
    let mut secret = State::new(Rules::secret().latin());
    type_in(&mut secret, "above");
    let mut plain = State::new(Rules::public().latin());
    for c in ['j', 'u'] {
        to(&mut secret, Msg::Key(Key::Char(c)));
        to(&mut plain, Msg::Key(Key::Char(c)));
    }
    to(&mut secret, Msg::Key(Key::Backspace));
    to(&mut secret, Msg::Fill(SecretText::of("zoo")));
    for press in [Press::At(1), Press::All(1), Press::Drag(1)] {
        to(&mut secret, Msg::Press(press));
        assert_eq!(secret.edit(), Edit::default());
    }
    assert_eq!(text(&secret), "above");
    assert_eq!(text(&plain), "ju");
    to(&mut secret, Msg::Clear);
    assert_eq!(text(&secret), "");
}

/// Invariant: A stick put in empties a secret field, its view with it, and leaves a plain field's text.
/// Regression: The seed words typed so far stay in the field, and on the screen, while the stick is in.
/// Owner: app
#[test]
fn a_stick_put_in_empties_a_secret_field_alone() {
    let mut secret = State::new(Rules::secret().latin());
    let mut plain = State::new(Rules::public().latin());
    for s in [&mut secret, &mut plain] {
        type_in(s, "above");
        s.stick_arrived();
    }
    assert!(secret.is_empty() && !secret.holds().typed);
    assert_eq!(secret.read(0).window(), "");
    assert_eq!(text(&plain), "above");
}

/// Invariant: Left and Right put a selection away with the caret at its near edge, and with Shift held they grow it a character at a time from where it began.
/// Regression: Left after a selection steps one character back from the caret, so the next character goes in at a place the person did not see the caret at.
/// Owner: app
#[test]
fn left_and_right_leave_a_selection_at_its_edge_and_shift_grows_it() {
    let mut s = State::new(Rules::public());
    fill(&mut s, "abcdef");
    for (go, at) in [(Key::Left, 2), (Key::Right, 4)] {
        send(&mut s, Msg::Press(Press::At(2)));
        send(&mut s, Msg::Press(Press::Drag(4)));
        let _ = key(&mut s, go);
        assert_eq!((s.edit().caret, s.edit().selected(6)), (Some(at), None));
    }
    send(&mut s, Msg::Shift(true));
    let _ = key(&mut s, Key::Left);
    let _ = key(&mut s, Key::Left);
    assert_eq!(s.edit().selected(6), Some((2, 4)));
}
