//! How New key's dice open: on the faces where the window is one column, on the typed box where it
//! is wider, and where the Pi's panel shows them.

#![cfg(test)]

use faraday_key_making::{Press as M, Way};
use faraday_keygen::Press as P;
use faraday_port::event::{Key, KeyBy};
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::Run;
use super::dice_working::{SIZES, new_key_way};
use crate::{AppPress, Press};

fn key_gen(p: &Press) -> Option<&P> {
    match p {
        Press::App(AppPress::Device(faraday_device::Press::Keys(
            faraday_keys_area::Press::KeyGen(FlowPress::Own(p)),
        ))) => Some(p),
        _ => None,
    }
}

/// The faces that take a press in the window as it stands.
fn faces(run: &Run) -> usize {
    (1..=6)
        .filter(|n| {
            run.draws_where(|p| matches!(key_gen(p), Some(P::Making(M::Roll(r))) if r == n))
        })
        .count()
}

/// The on-screen keyboard's 3, typing into the rolls.
fn screen_three(p: &Press) -> bool {
    matches!(key_gen(p), Some(P::EntryKey(t)) if t.by == KeyBy::Screen && t.key == Key::Char('3'))
}

/// Invariant: On the Pi's panel New key's dice open on the six faces, all in the window without a scroll and still there once a word's rolls are in; a press on Typed brings the on-screen keyboard up, and its 3 is a roll.
/// Regression: The choice of Typed or Buttons stood over the pad and pushed it off the foot, or a press on Typed left the keyboard down, so nothing could be typed (main c59eceeb5, 1cbd24b0c).
/// Owner: app
#[test]
fn the_pis_dice_open_on_faces_in_view_and_typed_brings_the_keyboard_up() {
    let mut run = new_key_way(SIZES[1], Way::DiceHashed);
    assert_eq!(faces(&run), 6, "as the card opens: {:?}", run.texts());
    for _ in 0..6 {
        run.touch_where(|p| matches!(key_gen(p), Some(P::Making(M::Roll(2)))));
        run.rest();
    }
    assert_eq!(faces(&run), 6, "after six rolls: {:?}", run.texts());
    run.bring_where(|p| matches!(key_gen(p), Some(P::Making(M::Typing(true)))));
    run.rest();
    run.touch_where(screen_three);
    run.rest();
    assert!(
        run.page_lines().iter().any(|t| t.starts_with("7 of ")),
        "the keyboard's 3 is the seventh roll: {:?}",
        run.texts()
    );
}

/// Invariant: New key's dice open on the faces in a window of one column, a phone's as well as the Pi's, and on the typed box, with no faces, in a wider one.
/// Regression: The start was asked of the Pi's panel and not of the columns, so a one-column window that is no Pi opened on Typed and a wide one could open on Buttons (main 56479fe6a).
/// Owner: app
#[test]
fn dice_open_by_the_windows_columns() {
    // A phone's window, one column and tall, then the wide display.
    for (size, on_faces) in [((720, 1560, 320), true), (SIZES[0], false)] {
        let mut run = new_key_way(size, Way::DiceHashed);
        let is = |p: &Press| matches!(key_gen(p), Some(P::Making(M::Roll(1))));
        assert_eq!(
            super::dice_working::drawn(&mut run, is),
            on_faces,
            "{size:?}"
        );
    }
}

/// Invariant: The device has no die of its own: beside New key's dice, whatever way reads them, nothing rolls for the person, before the first roll and after it.
/// Regression: Faraday Demo's die was offered by the making both products share, so the device rolled the dice a key is made of.
/// Owner: app
#[test]
fn the_device_rolls_no_dice() {
    for way in [
        Way::DiceWords,
        Way::DiceFlips,
        Way::DiceHashed,
        Way::DiceSixAsZero,
    ] {
        let mut run = new_key_way(SIZES[0], way);
        for _ in 0..2 {
            let die = |p: &Press| matches!(key_gen(p), Some(P::Making(M::Roller(_))));
            assert!(!super::dice_working::drawn(&mut run, die));
            let lines = run.page_lines();
            for word in [EN.roller_roll, EN.roller_by_this_computer] {
                assert!(!lines.iter().any(|t| t == word), "{word}: {lines:?}");
            }
            run.input(faraday_port::event::Input::Key(Key::Char('2')));
            run.rest();
        }
    }
}
