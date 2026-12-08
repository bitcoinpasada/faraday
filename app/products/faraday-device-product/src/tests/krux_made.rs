//! A Krux code made on the device by presses alone: it reaches the Outbox beside its picture,
//! and Check my code opens it again under the passphrase typed once more.

use faraday_krux::{Press as KruxPress, Slot};
use faraday_pass_field::{Press as PassPress, Which};
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::{KeysPress, Run, keys_press, open_keys_page};
use crate::Press;

/// A press of the Krux tool's own control that `is`.
fn krux(is: impl Fn(&KruxPress) -> bool) -> impl Fn(&Press) -> bool {
    keys_press(move |k| matches!(k, KeysPress::Krux(FlowPress::Own(p)) if is(p)))
}

/// Continue, as the flow container draws it.
fn forward() -> impl Fn(&Press) -> bool {
    keys_press(|k| matches!(k, KeysPress::Krux(FlowPress::Forward(_))))
}

fn shows(run: &Run, is: impl Fn(&str) -> bool) -> bool {
    run.texts().iter().any(|t| is(t))
}

/// Types `text` into the field `slot`'s `which` by pressing its box first.
fn type_into(run: &mut Run, slot: Slot, which: Which, text: &str) {
    run.touch_where(krux(move |k| {
        *k == KruxPress::Pass(slot, PassPress::Box(which))
    }));
    for c in text.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
}

/// Rests until `is` is drawn, as long as a seal of 100,000 rounds takes on the test's clock.
fn until(run: &mut Run, is: impl Fn(&str) -> bool) -> bool {
    for _ in 0..400 {
        if shows(run, &is) {
            return true;
        }
        run.rest();
    }
    shows(run, is)
}

/// The device at the Krux tool's Code card for the text "a note" under the passphrase "one two".
fn at_code(width: u16, height: u16) -> Run {
    let mut run = Run::start_at(width, height, 286);
    open_keys_page(&mut run, faraday_kernel::Tool::KruxCode);
    run.watch_text();
    // Read -> Contents: the typed text.
    run.touch_where(forward());
    run.rest();
    type_into(&mut run, Slot::Text, Which::First, "a note");
    run.touch_where(forward());
    run.rest();
    // Make: the passphrase twice.
    type_into(&mut run, Slot::Make, Which::First, "one two");
    type_into(&mut run, Slot::Make, Which::Again, "one two");
    run.touch_where(forward());
    assert!(
        until(&mut run, |t| t == EN.kef_check_my_code),
        "the code is made: {:?}",
        run.texts()
    );
    run
}

fn in_the_outbox(t: &str, ext: &str) -> bool {
    t.starts_with("krux-v20-") && t.ends_with(&format!("{ext} is in the Outbox."))
}

/// Invariant: The code made is put in the Outbox beside its picture by the session (the toast names the picture's placed name), and Check my code opens it under the passphrase typed again: a wrong passphrase says the code did not open and asks again, the right one reads Checked and leaves no field; Enter, as well as Continue, presses the check.
/// Regression: The code is made and never reaches the Outbox, the session refuses the pair as a secret, or Check my code reads Checked for a passphrase that does not open the code.
/// Owner: app
#[test]
fn a_made_code_reaches_the_outbox_and_is_checked_by_presses() {
    let mut run = at_code(480, 640);
    assert!(
        shows(&run, |t| in_the_outbox(t, ".png")),
        "the picture's name is toasted: {:?}",
        run.texts()
    );
    run.touch_where(krux(|k| *k == KruxPress::Check));
    run.rest();
    // A wrong passphrase: said, and asked again.
    type_into(&mut run, Slot::Check, Which::First, "wrong");
    run.touch_where(forward());
    assert!(
        until(&mut run, |t| t == EN.krux_check_failed),
        "{:?}",
        run.texts()
    );
    // The right one, and Enter presses the check.
    run.touch_where(krux(|k| {
        *k == KruxPress::Pass(Slot::Check, PassPress::Box(Which::First))
    }));
    for _ in 0.."wrong".len() {
        run.input(Input::Key(Key::Backspace));
    }
    for c in "one two".chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.input(Input::Key(Key::Enter));
    assert!(
        until(&mut run, |t| t == EN.kef_checked),
        "{:?}",
        run.texts()
    );
    assert!(
        !run.draws_where(krux(|k| matches!(k, KruxPress::Pass(Slot::Check, _)))),
        "the field is gone"
    );
}

/// Invariant: On the small panel and the large one alike the Code card draws Copy by hand for a code that fits a blank template, and its press draws the grid and Show the code in place of the picture.
/// Regression: Copy by hand is drawn off the small panel's screen or its press draws nothing.
/// Owner: app
#[test]
fn copy_by_hand_is_drawn_and_pressed_on_the_code_card() {
    for (w, h) in [(480, 640), (1280, 800)] {
        let mut run = at_code(w, h);
        run.touch_where(krux(|k| *k == KruxPress::CopyByHand));
        run.rest();
        assert!(
            shows(&run, |t| t == EN.kef_show_code),
            "{w}x{h}: Show the code replaces Copy by hand: {:?}",
            run.texts()
        );
        assert!(run.draws_where(krux(|k| matches!(k, KruxPress::Mark(_)))));
    }
}
