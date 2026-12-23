//! A passphrase typed on a hardware keyboard: the line that says its keys are read as a US
//! keyboard's, and the step that waits for the passphrase to be shown once (`docs/KEYS.md` §2).

#![cfg(test)]

use faraday_kernel::Tool;
use faraday_pass_field::{Press as Pass, Which};
use faraday_port::event::{Input, Key, KeyBy};
use faraday_seed_checks::{Field, Press as Seed};
use faraday_strings::EN;

use super::{Run, at_seed_pass, keys_of, open_keys_page, seed_continue, seed_press, with_typed};
use crate::{AppPress, Press};

/// The line's first sentence: the rest wraps, and may stand under the keyboard.
fn sentence() -> &'static str {
    EN.keys_read_as_us.split_inclusive('.').next().unwrap_or("")
}

fn says_so(run: &Run) -> bool {
    run.texts().join(" ").contains(sentence())
}

/// Whether the line is anywhere on the page, which stands where it was found.
fn said_down_the_page(run: &mut Run) -> bool {
    let mut said = false;
    run.down_the_page(24, |run| {
        said = says_so(run);
        said
    });
    said
}

/// Invariant: On Check a seed's passphrase card, characters pressed on the on-screen keyboard bring no line and wait for nothing; one typed on a hardware keyboard brings the line that keys are read as a US keyboard's, and the passphrase typed twice is used only after the eye has shown it once.
/// Regression: Nothing said that a hardware keyboard's keys are read as a US one's, so a passphrase typed on another layout made another key with no word of why; this card did not wait for the eye either (main c4ef92575).
/// Owner: app
#[test]
fn a_passphrase_of_hardware_keys_says_so_and_waits_to_be_shown() {
    let mut run = at_seed_pass();
    run.touch_where(seed_press(|p| {
        matches!(p, Seed::Key(Field::Pass, t) if t.by == KeyBy::Screen && t.key == Key::Char('a'))
    }));
    run.rest();
    assert!(!says_so(&run), "the panel's own keys: {:?}", run.texts());
    keys_of(&mut run, "b");
    run.rest();
    assert!(says_so(&run), "a hardware key: {:?}", run.texts());
    run.bring_where(seed_press(|p| {
        matches!(p, Seed::Pass(Pass::Box(Which::Again)))
    }));
    keys_of(&mut run, "ab");
    run.rest();
    let account = |run: &mut Run| {
        run.bring_where(seed_continue());
        run.rest();
        // The card's last choice is under its paths on the small panel.
        run.scroll_where(seed_press(|p| matches!(p, Seed::Other)));
        run.draws_where(seed_press(|p| matches!(p, Seed::Other)))
    };
    assert!(!account(&mut run), "not used unseen: {:?}", run.texts());
    run.bring_where(seed_press(|p| matches!(p, Seed::Pass(Pass::Eye))));
    run.rest();
    assert!(account(&mut run), "shown once: {:?}", run.texts());
}

/// Invariant: Add a key says under its passphrase, once, that keys are read as a US keyboard's while a character of it came from a hardware keyboard, and no longer once the field is emptied.
/// Regression: The line was drawn nowhere (main c4ef92575).
/// Owner: app
#[test]
fn add_a_key_says_hardware_keys_are_read_as_a_us_keyboards() {
    let mut run = with_typed("");
    open_keys_page(&mut run, Tool::AddKey);
    run.rest();
    run.watch_text();
    let field = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Keys(
                faraday_keys_area::Press::AddKey(faraday_add_key::Press::Pass(Pass::Box(
                    Which::First
                )))
            )))
        )
    };
    run.bring_where(field);
    run.rest();
    assert!(!says_so(&run));
    run.input(Input::Key(Key::Char('z')));
    run.rest();
    // Under the last box: on the panel the keyboard is up over it, and the page is turned to it.
    assert!(said_down_the_page(&mut run), "{:?}", run.page_lines());
    let drawn = run.texts().join(" ");
    assert_eq!(drawn.matches(sentence()).count(), 1, "{drawn}");
    run.input(Input::Key(Key::Backspace));
    run.rest();
    assert!(!said_down_the_page(&mut run), "emptied");
    assert!(
        !drawn.contains(EN.never_real_seed),
        "the caution is an online product's: {drawn}"
    );
}
