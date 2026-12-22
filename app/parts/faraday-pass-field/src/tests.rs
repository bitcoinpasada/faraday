//! The passphrase field's rules: what each kind takes, the stick rule, the pair, the eye, and
//! what a lock, a clear and a print leave of what was typed.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{AtLock, Message};
use faraday_port::event::Key;
use faraday_port::storage::{StickId, StickInfo};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::{
    By, Kind, Last, Msg, Press, Read, Refused, State, Where, Which, differ, ready, update,
};

const PHRASE: &str = "correct horse battery staple";

fn type_in(state: &mut State, text: &str, by: By) {
    let view = TestView::device();
    let cx = view.ctx();
    for c in text.chars() {
        let _ = seen(update(state, Msg::Key(Key::Char(c), by), &cx));
    }
}

fn key(state: &mut State, key: Key) -> Last {
    let view = TestView::device();
    let _ = seen(update(state, Msg::Key(key, By::Screen), &view.ctx()));
    state.last()
}

/// The read view in Practice (the demo) or on the device, neither with a stick in.
trait ReadIn {
    fn read_in(&self, which: Which, typing: bool, practice: bool) -> Read<'_>;
}

impl ReadIn for State {
    fn read_in(&self, which: Which, typing: bool, practice: bool) -> Read<'_> {
        let view = if practice {
            TestView::demo()
        } else {
            TestView::device()
        };
        self.read(which, typing, &view.ctx().view)
    }
}

fn with_stick() -> TestView {
    TestView::device().with_sticks(vec![StickInfo {
        id: StickId(Text::of("stick")),
        label: Text::of("stick"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: Default::default(),
    }])
}

/// Invariant: A BIP-39, Krux-making and Lightning passphrase takes printable ASCII only and says so for any other letter; a vault, KeePass, Krux-reading and Core wallet passphrase takes any non-control character; a control character is no key.
/// Regression: A non-ASCII letter typed into a BIP-39 passphrase is accepted, so the seed it makes differs from what the person's other wallet gives for the same text (main e5eeecc2a).
/// Owner: app
#[test]
fn each_kind_takes_the_characters_of_its_standard() {
    for kind in [Kind::Bip39, Kind::KefMake, Kind::Lightning] {
        let mut s = State::new(kind, Where::AddKey);
        assert_eq!(key(&mut s, Key::Char('é')), Last::Refused(Refused::Ascii));
        assert_eq!(key(&mut s, Key::Char('a')), Last::Typed);
        assert_eq!(s.secret().as_str(), "a");
    }
    for kind in [Kind::KefRead, Kind::Vault, Kind::Kdbx, Kind::CoreWallet] {
        let mut s = State::new(kind, Where::AddKey);
        assert_eq!(key(&mut s, Key::Char('é')), Last::Typed);
        assert_eq!(key(&mut s, Key::Char('\u{7}')), Last::Ignored);
        assert_eq!(s.secret().as_str(), "é");
    }
}

/// Invariant: A vault item's field takes a line break and no other control character; every other kind refuses the line break as before.
/// Regression: A note's second line cannot be typed, or a line break slips into a passphrase.
/// Owner: app
#[test]
fn only_an_item_field_takes_a_line_break() {
    let mut s = State::new(Kind::Item, Where::AddKey);
    assert_eq!(key(&mut s, Key::Char('a')), Last::Typed);
    assert_eq!(key(&mut s, Key::Char('\n')), Last::Typed);
    assert_eq!(key(&mut s, Key::Char('\u{7}')), Last::Ignored);
    assert_eq!(s.secret().as_str(), "a\n");
    for kind in [Kind::Bip39, Kind::Vault, Kind::KefRead, Kind::CoreWallet] {
        let mut s = State::new(kind, Where::AddKey);
        assert_eq!(key(&mut s, Key::Char('\n')), Last::Ignored);
        assert_eq!(s.secret().as_str(), "");
    }
}

/// Invariant: A character past the kind's most is refused as too long: 256 bytes for BIP-39, the Krux make's most, 1024 for a Core wallet, none for the rest.
/// Regression: A Krux read's passphrase is capped at the Krux make's most, or a BIP-39 passphrase grows past what the standard takes (main 3e14471e0).
/// Owner: app
#[test]
fn a_character_past_the_most_is_refused_and_a_kind_without_a_most_takes_it() {
    let cases = [
        (Kind::Bip39, Some(faraday_bip::bip39::MAX_PASSPHRASE_BYTES)),
        (Kind::KefMake, Some(faraday_keys::kef::PASSPHRASE_MAX)),
        (Kind::CoreWallet, Some(1024)),
        (Kind::KefRead, None),
        (Kind::Vault, None),
    ];
    for (kind, most) in cases {
        let mut s = State::new(kind, Where::AddKey);
        type_in(&mut s, &"a".repeat(most.unwrap_or(1300)), By::Screen);
        assert_eq!(s.bytes(), most.unwrap_or(1300));
        let last = key(&mut s, Key::Char('b'));
        match most {
            Some(_) => assert_eq!(last, Last::Refused(Refused::TooLong)),
            None => assert_eq!(last, Last::Typed),
        }
    }
}

/// Invariant: With a stick in the way no character, Backspace, Delete, Enter, Tab or Shift-Tab goes in and a press on the field takes nothing; Escape is still the screen's.
/// Regression: Shift-Tab moves between a pair's fields with a stick attached, or a character is typed while keys may not load (main f60a98701).
/// Owner: app
#[test]
fn a_stick_in_the_way_refuses_every_key_that_would_change_the_field() {
    let view = with_stick();
    let cx = view.ctx();
    let mut s = State::pair(Kind::Bip39, Where::AddKey);
    for k in [
        Key::Char('a'),
        Key::Backspace,
        Key::Delete,
        Key::Enter,
        Key::Tab,
        Key::BackTab,
    ] {
        let _ = seen(update(&mut s, Msg::Key(k, By::Screen), &cx));
        assert_eq!(s.last(), Last::Refused(Refused::Stick), "{k:?}");
    }
    assert!(!s.holds_any() && !s.on_again());
    let _ = seen(update(&mut s, Msg::Press(Press::Box(Which::Again)), &cx));
    let _ = seen(update(&mut s, Msg::Press(Press::Eye), &cx));
    assert!(!s.on_again() && !s.shown());
    let _ = seen(update(&mut s, Msg::Key(Key::Escape, By::Screen), &cx));
    assert_eq!(s.last(), Last::Escape);
}

/// Invariant: A pair is ready when its two texts are alike and not empty, differs while they do not match, and Tab moves typing between the two.
/// Regression: A pair whose repeat is a prefix of the passphrase, or whose both fields are empty, counts as ready.
/// Owner: app
#[test]
fn a_pair_is_ready_only_when_both_are_alike_and_not_empty() {
    let mut s = State::pair(Kind::Vault, Where::AddKey);
    assert!(!s.ready() && !s.differ() && !s.differs_now());
    type_in(&mut s, "abc", By::Screen);
    assert_eq!(key(&mut s, Key::Tab), Last::Typed);
    assert!(s.on_again());
    type_in(&mut s, "ab", By::Screen);
    assert!(!s.ready() && s.differ() && s.differs_now());
    type_in(&mut s, "c", By::Screen);
    assert!(s.ready() && !s.differ());
    assert_eq!(key(&mut s, Key::BackTab), Last::Typed);
    assert!(!s.on_again());
    let sec = SecretText::of;
    assert!(
        ready(&sec("a"), &sec("a"))
            && !ready(&sec(""), &sec(""))
            && !differ(&sec(""), &sec(""))
            && differ(&sec("a"), &sec("ab"))
    );
    let mut single = State::new(Kind::Vault, Where::AddKey);
    assert!(!single.ready() && !single.differ());
    type_in(&mut single, "x", By::Screen);
    assert!(single.ready());
    assert_eq!(key(&mut single, Key::Tab), Last::Ignored);
}

/// Invariant: A passphrase typed with a hardware keyboard waits for the eye to be opened once; one typed on screen does not, a field that does not wait never does, and emptying the field ends the wait.
/// Regression: Add a key goes on with a passphrase the hardware keys gave in another layout, before the person has seen it.
/// Owner: app
#[test]
fn a_hardware_passphrase_waits_for_the_eye_to_be_opened_once() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new(Kind::Bip39, Where::AddKey).waiting_for_eye();
    type_in(&mut s, "a", By::Screen);
    assert!(!s.waits());
    type_in(&mut s, "b", By::Hardware);
    assert!(s.waits());
    let _ = seen(update(&mut s, Msg::Press(Press::Eye), &cx));
    assert!(s.shown() && !s.waits());
    let _ = seen(update(&mut s, Msg::Press(Press::Eye), &cx));
    assert!(!s.shown() && !s.waits());

    let mut plain = State::new(Kind::Bip39, Where::AddKey);
    type_in(&mut plain, "ab", By::Hardware);
    assert!(!plain.waits());

    let mut s = State::new(Kind::Bip39, Where::AddKey).waiting_for_eye();
    type_in(&mut s, "a", By::Hardware);
    let _ = key(&mut s, Key::Backspace);
    assert!(!s.waits());
}

/// Invariant: Hiding closes the eye and keeps what was typed; a lock empties both texts, closes the eye, and leaves nothing held.
/// Regression: A passphrase typed in a pair survives a lock in the state, or the idle warning leaves the characters on show.
/// Owner: app
#[test]
fn a_lock_empties_both_texts_and_hide_only_closes_the_eye() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::pair(Kind::Vault, Where::AddKey).waiting_for_eye();
    type_in(&mut s, PHRASE, By::Hardware);
    let _ = key(&mut s, Key::Tab);
    type_in(&mut s, PHRASE, By::Screen);
    let _ = seen(update(&mut s, Msg::Press(Press::Eye), &cx));
    assert!(s.holds().typed && s.shown());

    s.hide();
    assert!(!s.shown() && s.holds().typed && s.ready());

    let _ = seen(update(&mut s, Msg::Press(Press::Eye), &cx));
    s.at_lock();
    let held = s.holds();
    assert!(!held.kept && !held.typed && !held.session && held.asks_first.is_empty());
    assert!(s.secret().is_empty() && !s.holds_any() && !s.shown() && !s.waits() && !s.on_again());
    assert!(s.read_in(Which::Again, true, false).revealed().is_none());
}

/// Invariant: A clear when the screen is done, the entry given up or a stick arrives empties both texts and closes the eye; a take moves the passphrase out and leaves the field empty.
/// Regression: A screen left by an arrow or Escape leaves its passphrase in the field for the next screen to show.
/// Owner: app
#[test]
fn a_clear_empties_both_texts_and_a_take_leaves_the_field_empty() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::pair(Kind::Bip39, Where::AddKey);
    type_in(&mut s, "one", By::Screen);
    let taken = s.take();
    assert_eq!(taken.as_str(), "one");
    assert!(s.is_empty());
    let _ = seen(update(&mut s, Msg::Fill(SecretText::of("faraday")), &cx));
    assert!(s.ready());
    let _ = seen(update(&mut s, Msg::Press(Press::Eye), &cx));
    let _ = seen(update(&mut s, Msg::Clear, &cx));
    assert!(!s.holds_any() && !s.shown());
    let _ = seen(update(&mut s, Msg::FillFirst(SecretText::of("a")), &cx));
    let _ = seen(update(&mut s, Msg::FillAgain(SecretText::of("b")), &cx));
    assert!(s.differ());
}

/// Invariant: The typed passphrase is never Clone and never in a Debug print or a logged message: the state prints lengths, and a key's message is withheld from the log.
/// Regression: A derive of Clone or Debug on the state, or a key message logged whole, copies or prints the passphrase.
/// Owner: app
#[test]
fn the_passphrase_is_never_cloned_printed_or_logged() {
    use core::marker::PhantomData;
    trait NotClone {
        fn is_clone() -> bool {
            false
        }
    }
    impl<T> NotClone for T {}
    struct Probe<T>(PhantomData<T>);
    #[expect(dead_code, reason = "the probe's other answer is the trait's")]
    impl<T: Clone> Probe<T> {
        fn is_clone() -> bool {
            true
        }
    }
    assert!(!Probe::<State>::is_clone());

    let mut s = State::pair(Kind::Vault, Where::AddKey);
    type_in(&mut s, PHRASE, By::Screen);
    let printed = format!("{s:?}");
    assert!(
        !printed.contains("horse") && !printed.contains(PHRASE),
        "{printed}"
    );

    let msg = Msg::Key(Key::Char('h'), By::Screen);
    assert!(msg.public().is_none());
    assert!(!format!("{msg:?}").contains('h'));
}

/// Invariant: A fill puts the passphrase in the field and is withheld: it never reaches the message log or a replay.
/// Regression: A carried passphrase (a vault's, a seed read's) filled through a public message lands in the 512-line log.
/// Owner: app
#[test]
fn a_fill_is_withheld_from_the_log() {
    for msg in [
        Msg::Fill(SecretText::of(PHRASE)),
        Msg::FillFirst(SecretText::of(PHRASE)),
        Msg::FillAgain(SecretText::of(PHRASE)),
    ] {
        assert!(msg.public().is_none());
        assert!(!format!("{msg:?}").contains("horse"));
    }
    let view = TestView::device();
    let mut s = State::pair(Kind::Vault, Where::AddKey);
    let _ = seen(update(
        &mut s,
        Msg::Fill(SecretText::of(PHRASE)),
        &view.ctx(),
    ));
    assert_eq!(s.secret().as_str(), PHRASE);
    assert!(s.ready());
}

/// Invariant: The `faraday` chip is offered only in Practice, never for a KeePass prompt, and only while this field and the other of a pair are empty.
/// Regression: The chip is offered on a Mainnet device, on a KeePass export prompt whose minimum it is under, or over what the person typed (main d102b3c33).
/// Owner: app
#[test]
fn the_chip_is_offered_only_in_practice_and_over_nothing_typed() {
    let pair = State::pair(Kind::Vault, Where::AddKey);
    assert!(pair.read_in(Which::First, true, true).chip());
    assert!(pair.read_in(Which::Again, true, true).chip());
    assert!(!pair.read_in(Which::First, true, false).chip());
    assert!(
        !State::pair(Kind::Kdbx, Where::AddKey)
            .read_in(Which::First, true, true)
            .chip()
    );

    let mut typed = State::pair(Kind::Vault, Where::AddKey);
    type_in(&mut typed, "ab", By::Screen);
    assert!(!typed.read_in(Which::First, true, true).chip());
    assert!(!typed.read_in(Which::Again, true, true).chip());
    let mut again_typed = State::pair(Kind::Vault, Where::AddKey);
    let _ = key(&mut again_typed, Key::Tab);
    type_in(&mut again_typed, "ab", By::Screen);
    assert!(!again_typed.read_in(Which::First, true, true).chip());
    assert!(
        State::new(Kind::Vault, Where::AddKey)
            .read_in(Which::First, true, true)
            .chip()
    );
}

/// Invariant: The read view hands out the text only while the eye is open, and counts characters, not bytes, for the dots; focus follows the field typing goes to.
/// Regression: The view gives the passphrase while the eye is closed, so the screen draws it.
/// Owner: app
#[test]
fn the_read_view_gives_the_text_only_while_the_eye_is_open() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::pair(Kind::Vault, Where::AddKey);
    type_in(&mut s, "é1", By::Screen);
    let first = s.read_in(Which::First, true, false);
    assert_eq!(first.count(), 2);
    assert!(first.revealed().is_none() && first.focused());
    assert!(!s.read_in(Which::Again, true, false).focused());
    let _ = seen(update(&mut s, Msg::Press(Press::Eye), &cx));
    assert_eq!(s.read_in(Which::First, true, false).revealed(), Some("é1"));
    assert_eq!(s.read_in(Which::Again, true, false).revealed(), Some(""));
    let _ = seen(update(&mut s, Msg::Press(Press::Box(Which::Again)), &cx));
    assert!(s.read_in(Which::Again, true, false).focused());
    assert!(!s.read_in(Which::Again, false, false).focused());
}

fn press(state: &mut State, press: Press) {
    let view = TestView::device();
    let _ = seen(update(state, Msg::Press(press), &view.ctx()));
}

/// Invariant: A double press on a passphrase selects all of it and the next character replaces it; a double press where all is selected puts the caret where it landed; select all does what the double press does.
/// Regression: A double press on a passphrase only placed the caret, so a passphrase typed wrong had to be taken out a character at a time.
/// Owner: app
#[test]
fn a_double_press_or_select_all_selects_the_passphrase_and_a_character_replaces_it() {
    use Which::First;
    let mut s = State::new(Kind::Vault, Where::AddKey);
    type_in(&mut s, "abcd", By::Screen);
    press(&mut s, Press::Box(First));
    press(&mut s, Press::At(First, 1));
    press(&mut s, Press::Box(First));
    press(&mut s, Press::All(First, 1));
    type_in(&mut s, "x", By::Screen);
    assert_eq!(s.secret().as_str(), "x");
    type_in(&mut s, "yz", By::Screen);
    press(&mut s, Press::All(First, 1));
    press(&mut s, Press::All(First, 1));
    type_in(&mut s, "q", By::Screen);
    assert_eq!(s.secret().as_str(), "xqyz");
    assert_eq!(key(&mut s, Key::SelectAll), Last::Moved);
    type_in(&mut s, "w", By::Screen);
    assert_eq!(s.secret().as_str(), "w");
}

/// Invariant: A character typed at the caret in the middle of a passphrase at its kind's most is refused and the text kept; one typed over a selection at the most is taken in its place.
/// Regression: A character typed in the middle was measured against nothing, so a BIP-39 passphrase grew past what the standard takes, or one replacing a selection at the most was refused.
/// Owner: app
#[test]
fn a_character_in_the_middle_past_the_most_is_refused_and_one_over_a_selection_is_taken() {
    let most = faraday_bip::bip39::MAX_PASSPHRASE_BYTES;
    let mut s = State::new(Kind::Bip39, Where::AddKey);
    type_in(&mut s, &"a".repeat(most), By::Screen);
    assert_eq!(key(&mut s, Key::Home), Last::Moved);
    assert_eq!(key(&mut s, Key::Char('b')), Last::Refused(Refused::TooLong));
    assert_eq!(s.secret().as_str(), "a".repeat(most));
    press(&mut s, Press::At(Which::First, 3));
    press(&mut s, Press::Drag(Which::First, 4));
    assert_eq!(key(&mut s, Key::Char('b')), Last::Typed);
    assert_eq!(s.secret().as_str(), format!("aaab{}", "a".repeat(most - 4)));
}

/// Invariant: Typing moved to the other field of a pair (Tab, a press on its box, a place press on it), a take and a fill put the caret at the end of the field typing goes to, and a clear and a lock leave no caret for the field to draw.
/// Regression: The caret placed in the passphrase stayed where it was when typing went to the repeat and back, so a character went into the middle of the other field.
/// Owner: app
#[test]
fn typing_moved_to_the_other_field_a_take_a_fill_and_a_lock_put_the_caret_at_the_end() {
    use Which::{Again, First};
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::pair(Kind::Vault, Where::AddKey);
    type_in(&mut s, "abc", By::Screen);
    let _ = key(&mut s, Key::Home);
    let _ = key(&mut s, Key::Tab);
    type_in(&mut s, "ab", By::Screen);
    let _ = key(&mut s, Key::Home);
    let _ = key(&mut s, Key::Tab);
    type_in(&mut s, "d", By::Screen);
    assert_eq!(s.secret().as_str(), "abcd");
    press(&mut s, Press::At(First, 0));
    press(&mut s, Press::At(Again, 0));
    press(&mut s, Press::Box(First));
    type_in(&mut s, "e", By::Screen);
    assert_eq!(s.secret().as_str(), "abcde");
    let _ = key(&mut s, Key::Home);
    let _ = s.take();
    type_in(&mut s, "ab", By::Screen);
    assert_eq!(s.secret().as_str(), "ab");
    let _ = seen(update(&mut s, Msg::Press(Press::Eye), &cx));
    press(&mut s, Press::Box(Again));
    type_in(&mut s, "abc", By::Screen);
    assert_eq!(s.read_in(Again, true, false).revealed(), Some("abc"));
    let _ = key(&mut s, Key::Home);
    let _ = seen(update(&mut s, Msg::FillAgain(SecretText::of("xyz")), &cx));
    type_in(&mut s, "w", By::Screen);
    assert_eq!(s.read_in(Again, true, false).revealed(), Some("xyzw"));
    let _ = key(&mut s, Key::Home);
    let _ = seen(update(&mut s, Msg::Clear, &cx));
    assert_eq!(
        s.read_in(First, true, false).edit(),
        faraday_text_field::Edit::default()
    );
    type_in(&mut s, "ab", By::Screen);
    let _ = key(&mut s, Key::Home);
    s.at_lock();
    assert_eq!(
        s.read_in(First, true, false).edit(),
        faraday_text_field::Edit::default()
    );
}

/// Invariant: With a stick in the way the caret's keys and select all move nothing and a press on the field places nothing.
/// Regression: The caret of a field drawn off moved under a stick, so the first character typed once the stick was out went somewhere the person had not put it.
/// Owner: app
#[test]
fn a_stick_in_the_way_moves_no_caret() {
    let stick = with_stick();
    let cx = stick.ctx();
    let mut s = State::new(Kind::Vault, Where::AddKey);
    type_in(&mut s, "abc", By::Screen);
    let _ = key(&mut s, Key::Home);
    for k in [Key::End, Key::Right, Key::Left, Key::Home, Key::SelectAll] {
        let _ = seen(update(&mut s, Msg::Key(k, By::Screen), &cx));
        assert_eq!(s.last(), Last::Ignored, "{k:?}");
    }
    for p in [
        Press::At(Which::First, 2),
        Press::All(Which::First, 2),
        Press::Drag(Which::First, 3),
    ] {
        let _ = seen(update(&mut s, Msg::Press(p), &cx));
    }
    type_in(&mut s, "d", By::Screen);
    assert_eq!(s.secret().as_str(), "dabc");
}

/// Invariant: A hardware character typed over a selection of the same length makes the step wait for the eye.
/// Regression: The wait counted bytes, so a hardware character replacing one selected character left the step going on with a passphrase the person had not seen.
/// Owner: app
#[test]
fn a_hardware_character_over_a_selection_waits_for_the_eye() {
    let mut s = State::new(Kind::Bip39, Where::AddKey).waiting_for_eye();
    type_in(&mut s, "ab", By::Screen);
    press(&mut s, Press::At(Which::First, 0));
    press(&mut s, Press::Drag(Which::First, 1));
    assert!(!s.waits());
    type_in(&mut s, "x", By::Hardware);
    assert_eq!(s.secret().as_str(), "xb");
    assert!(s.waits());
}

/// Invariant: Left, Right, Home and End move the caret and let a selection go to its end; Delete takes the character after the caret and Backspace the one before, and neither does anything at its end of the text.
/// Regression: Delete did nothing in a passphrase and Backspace always took the last character, wherever the person had put the caret.
/// Owner: app
#[test]
fn the_caret_keys_move_and_delete_and_backspace_take_at_the_caret() {
    let mut s = State::new(Kind::Vault, Where::AddKey);
    type_in(&mut s, "abcd", By::Screen);
    assert_eq!(key(&mut s, Key::Delete), Last::Ignored);
    assert_eq!(key(&mut s, Key::Left), Last::Moved);
    assert_eq!(key(&mut s, Key::Backspace), Last::Typed);
    assert_eq!(s.secret().as_str(), "abd");
    assert_eq!(key(&mut s, Key::Home), Last::Moved);
    assert_eq!(key(&mut s, Key::Backspace), Last::Ignored);
    assert_eq!(key(&mut s, Key::Delete), Last::Typed);
    assert_eq!(s.secret().as_str(), "bd");
    assert_eq!(key(&mut s, Key::SelectAll), Last::Moved);
    assert_eq!(key(&mut s, Key::Left), Last::Moved);
    type_in(&mut s, "x", By::Screen);
    assert_eq!(s.secret().as_str(), "xbd");
    let _ = key(&mut s, Key::SelectAll);
    let _ = key(&mut s, Key::Right);
    let _ = key(&mut s, Key::Left);
    type_in(&mut s, "y", By::Screen);
    assert_eq!(s.secret().as_str(), "xbyd");
    let _ = key(&mut s, Key::End);
    type_in(&mut s, "z", By::Screen);
    assert_eq!(s.secret().as_str(), "xbydz");
}

/// Invariant: With a stick in, a passphrase field is drawn taking no typing and saying the stick is in, whatever its owner offers; with none it takes typing where its owner offers it.
/// Regression: A feature that offered typing with a stick in (a copy's check) drew its passphrase field as taking keys under the stick.
/// Owner: app
#[test]
fn a_stick_in_draws_the_field_taking_no_typing_whatever_its_owner_offers() {
    let s = State::new(Kind::Bip39, Where::AddKey);
    let view = with_stick();
    let read = s.read(Which::First, true, &view.ctx().view);
    assert!(!read.typing() && !read.focused() && read.stick_in());
    let free = s.read_in(Which::First, true, false);
    assert!(free.typing() && !free.stick_in());
    assert!(!s.read_in(Which::First, false, false).typing());
}

/// Invariant: A passphrase taken out of its field takes its repeat with it: nothing is held, typing is on the first box, and the next one typed on a hardware keyboard waits for the eye again.
/// Regression: Only the first box was emptied, so after a refusal the old repeat stayed in the field and a passphrase typed anew went on without the person having looked at it.
/// Owner: app
#[test]
fn a_passphrase_taken_out_leaves_nothing_behind() {
    let mut s = State::pair(Kind::Bip39, Where::MakeSlot).waiting_for_eye();
    for which in [Which::First, Which::Again] {
        press(&mut s, Press::Box(which));
        type_in(&mut s, PHRASE, By::Hardware);
    }
    press(&mut s, Press::Eye);
    press(&mut s, Press::Eye);
    assert!(s.ready() && !s.waits());
    assert_eq!(s.take().as_str(), PHRASE);
    assert!(!s.holds_any() && !s.on_again() && !s.waits());
    type_in(&mut s, "a", By::Hardware);
    assert_eq!(s.secret().as_str(), "a");
    assert!(s.waits());
}
