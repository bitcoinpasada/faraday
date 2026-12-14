//! A key's making while a hide of real risk stands: a device that can capture the screen held by
//! the device check, or the idle warning's mask. The entries, the word being made, Words so far
//! and the words made are off the screen, and they come back with no press once the check lets
//! the device through or the person returns. Make a new wallet's Keys card and New key's
//! Entries step draw the same making.

use faraday_key_making::Way;
use faraday_port::event::{Input, Key};
use faraday_strings::EN;

use faraday_create::Press as C;
use faraday_key_making::Press as M;
use faraday_present::FlowPress;

use super::create_dice_working::card_way;
use super::dice_working::{SIZES, new_key_way};
use super::{KeysPress, Run, create_press, held_capture};
use crate::{AppPress, Press};

/// The first word of the rolls typed (all 1s): the typed box's text.
const ROLLS: &str = "111111";

/// A press on the Devices sheet.
fn devices(p: faraday_devices::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Devices(p)))
}

/// Whether a line exactly `text` is drawn now.
fn has(run: &Run, text: &str) -> bool {
    run.texts().iter().any(|t| t == text)
}

/// The page turned until a line `text` is drawn, from its top.
fn bring_into_view(run: &mut Run, text: &str) -> bool {
    run.wheel_until(&|_| false, -40);
    for _ in 0..200 {
        run.rest();
        if has(run, text) {
            return true;
        }
        for x in [240, 900] {
            run.input(Input::Wheel {
                at: run.over_the_page(x, 320),
                dx: 0,
                dy: 6,
            });
        }
    }
    false
}

/// What the person sees of the making: the entry just made, the word being made and the word,
/// Words so far.
struct Seen {
    last: bool,
    strip: bool,
    word: bool,
    so_far: bool,
}

fn seen(run: &mut Run) -> Seen {
    let texts = run.texts();
    let starts = |prefix: &str| texts.iter().any(|t| t.starts_with(prefix));
    Seen {
        last: starts("Last"),
        strip: texts.iter().any(|t| t == EN.keygen_word_being_made),
        word: texts.iter().any(|t| t == "abandon"),
        // Words so far: a row's place in the list, or on the Pi's panel the button to its page.
        so_far: texts.iter().any(|t| t.contains("of the list")) || starts(EN.keygen_words_so_far),
    }
}

/// Make a new wallet's Keys card with the rolls typed, and New key's Entries step with them, on
/// each display; the page turned to where the word being made is drawn.
fn makings() -> Vec<(&'static str, Run)> {
    let mut out = Vec::new();
    for size in SIZES {
        for (name, mut run) in [
            ("Make a new wallet", card_way(size, Way::DiceWords)),
            ("New key", new_key_way(size, Way::DiceWords)),
        ] {
            run.typed(ROLLS);
            run.rest();
            assert!(
                bring_into_view(&mut run, "abandon"),
                "{name} at {size:?}: the word being made is not drawn: {:?}",
                run.texts()
            );
            out.push((name, run));
        }
    }
    out
}

/// Invariant: A device that can capture the screen arriving takes the entry just made, the word being made, the word and Words so far off the screen of Make a new wallet's Keys card and of New key's Entries; letting it through (Continue anyway, then Let through) brings every one back with no press on the page.
/// Regression: A hide took the working off for good, or took none of it off, so a capture device saw the rolls and the words a key is made from (main 77ffe1d08).
/// Owner: app
#[test]
fn a_capture_device_arriving_hides_the_making_until_it_is_let_through() {
    for (name, mut run) in makings() {
        let before = seen(&mut run);
        assert!(
            before.last && before.strip && before.word && before.so_far,
            "{name}: the making shows its working first: {:?}",
            run.texts()
        );
        held_capture(&mut run);
        run.rest();
        assert_eq!(run.sheets(), 1, "{name}: the Devices sheet is up");
        let hidden = seen(&mut run);
        assert!(
            !hidden.last && !hidden.strip && !hidden.word && !hidden.so_far,
            "{name}: nothing of the entries is drawn while the device is held: {:?}",
            run.texts()
        );
        run.touch_where(|p| *p == devices(faraday_devices::Press::Continue));
        run.rest();
        assert!(
            !seen(&mut run).word,
            "{name}: asking to continue shows nothing yet"
        );
        run.hold(&devices(faraday_devices::Press::LetThrough));
        run.rest();
        assert_eq!(run.sheets(), 0, "{name}: the sheet is gone");
        let back = seen(&mut run);
        assert!(
            back.last && back.strip && back.word && back.so_far,
            "{name}: the working is back once the device is let through: {:?}",
            run.texts()
        );
    }
}

/// Invariant: The idle warning's hide takes the same off the screen, with a sheet over the page or, where the idle lock holds off, with none; the person's next input brings it back with no press on the page.
/// Regression: The idle hide took nothing off a making that has no eye to close, or kept it off after the person came back (main 4f273508a).
/// Owner: app
#[test]
fn the_idle_warning_hides_the_making_until_the_person_returns() {
    for (name, mut run) in makings() {
        let mut hidden = false;
        for _ in 0..90 {
            run.fixtures.advance(60_000);
            run.settle();
            if !seen(&mut run).word {
                hidden = true;
                break;
            }
        }
        assert!(hidden, "{name}: the idle hide came");
        // New key lets the idle warning come over the page; Make a new wallet's key, kept
        // nowhere, holds the idle lock off, so its hide comes with no sheet at all.
        assert_eq!(
            run.sheets(),
            usize::from(name == "New key"),
            "{name}: the sheet over the page"
        );
        let now = seen(&mut run);
        assert!(
            !now.last && !now.strip && !now.so_far,
            "{name}: nothing of the entries is drawn at the idle hide: {:?}",
            run.texts()
        );
        // The warning takes the next key and goes; with none up the next input is the return.
        if run.sheets() > 0 {
            run.input(Input::Key(Key::Char('c')));
        } else {
            run.input(Input::Wheel {
                at: run.over_the_page(240, 320),
                dx: 0,
                dy: 1,
            });
        }
        for _ in 0..3 {
            run.fixtures.advance(1_000);
            run.settle();
        }
        run.rest();
        assert_eq!(run.sheets(), 0, "{name}: no sheet is left");
        let back = seen(&mut run);
        assert!(
            back.last && back.strip && back.word && back.so_far,
            "{name}: the working is back once the person returns: {:?}",
            run.texts()
        );
    }
}

/// The words of 128 tails: eleven of "abandon" and the checksum word, "about".
const ABOUT: &str = "about";

/// Make a new wallet's Keys card with 128 tails entered and the words made, and New key's Key step
/// with them, on each display; the page turned to where the words are drawn.
fn made() -> Vec<(&'static str, Run)> {
    let mut out = Vec::new();
    for size in SIZES {
        let mut card = card_way(size, Way::Coins);
        card.typed(&"T".repeat(128));
        card.rest();
        card.scroll_to(&create_press(C::Making(M::Finish)));
        card.touch(&create_press(C::Making(M::Finish)));
        card.rest();
        let mut key = new_key_way(size, Way::Coins);
        key.typed(&"T".repeat(128));
        key.rest();
        let next = Press::App(AppPress::Device(faraday_device::Press::Keys(
            KeysPress::KeyGen(FlowPress::continue_hit()),
        )));
        key.scroll_to(&next);
        key.touch(&next);
        key.rest();
        for (name, mut run) in [("Make a new wallet", card), ("New key", key)] {
            assert!(
                bring_into_view(&mut run, ABOUT),
                "{name} at {size:?}: the words made are drawn with no Show words: {:?}",
                run.texts()
            );
            out.push((name, run));
        }
    }
    out
}

/// Invariant: The words made from entries on the screen are off the screen while a device that can capture it is held, on Make a new wallet's Keys card and on New key's Key step, and come back with no press once it is let through.
/// Regression: The words were left on a screen a capture device could read, or kept off after the device was let through.
/// Owner: app
#[test]
fn the_words_made_hide_while_a_capture_device_is_held() {
    for (name, mut run) in made() {
        held_capture(&mut run);
        run.rest();
        assert_eq!(run.sheets(), 1, "{name}: the Devices sheet is up");
        assert!(
            !has(&run, ABOUT),
            "{name}: the words are off the screen: {:?}",
            run.texts()
        );
        run.touch_where(|p| *p == devices(faraday_devices::Press::Continue));
        run.rest();
        run.hold(&devices(faraday_devices::Press::LetThrough));
        run.rest();
        assert!(
            has(&run, ABOUT),
            "{name}: the words are back: {:?}",
            run.texts()
        );
    }
}

/// Invariant: The rolls typed into the box are off the screen while a device that can capture it is held, and are back once it is let through, on Make a new wallet's Keys card and on New key's Entries.
/// Regression: The typed box kept the rolls on a screen a capture device could read.
/// Owner: app
#[test]
fn the_rolls_typed_hide_while_a_capture_device_is_held() {
    for size in SIZES {
        for (name, mut run, typed) in [
            (
                "Make a new wallet",
                card_way(size, Way::DiceWords),
                create_press(C::Making(M::Typing(true))),
            ),
            (
                "New key",
                new_key_way(size, Way::DiceWords),
                Press::App(AppPress::Device(faraday_device::Press::Keys(
                    KeysPress::KeyGen(FlowPress::Own(faraday_keygen::Press::Making(M::Typing(
                        true,
                    )))),
                ))),
            ),
        ] {
            // The Pi's panel starts on Buttons: the typed box is chosen first.
            run.scroll_to(&typed);
            run.touch(&typed);
            run.rest();
            run.typed(ROLLS);
            run.rest();
            assert!(
                bring_into_view(&mut run, ROLLS),
                "{name} at {size:?}: the typed box shows the rolls: {:?}",
                run.texts()
            );
            held_capture(&mut run);
            run.rest();
            assert!(
                !has(&run, ROLLS),
                "{name} at {size:?}: the rolls are off the screen: {:?}",
                run.texts()
            );
            run.touch_where(|p| *p == devices(faraday_devices::Press::Continue));
            run.rest();
            run.hold(&devices(faraday_devices::Press::LetThrough));
            assert!(
                has(&run, ROLLS),
                "{name} at {size:?}: the rolls are back: {:?}",
                run.texts()
            );
        }
    }
}
