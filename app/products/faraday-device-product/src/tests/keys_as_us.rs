//! A passphrase typed on a hardware keyboard: the line that says its keys are read as a US
//! keyboard's, and the step that waits for the passphrase to be shown once (`docs/KEYS.md` §2).

#![cfg(test)]

use faraday_pass_field::{Press as Pass, Which};
use faraday_port::event::{Key, KeyBy};
use faraday_seed_checks::{Field, Press as Seed};
use faraday_strings::EN;

use super::{Run, at_seed_pass, keys_of, seed_continue, seed_press};

/// The line's first sentence: the rest wraps, and may stand under the keyboard.
fn sentence() -> &'static str {
    EN.keys_read_as_us.split_inclusive('.').next().unwrap_or("")
}

fn says_so(run: &Run) -> bool {
    run.texts().join(" ").contains(sentence())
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
