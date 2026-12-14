//! The F1 key in Faraday Demo opens the Guide at the step's own section, as the ? on the bar does,
//! and puts it away again (`docs/GUIDE-IN-APP.md` section 1.2).

use faraday_messages::CheckPress;
use faraday_port::event::{Input, Key};

use super::Run;
use super::messages_samples::{check, on_check, settle, texts};
use crate::Press;

fn guide(is: impl Fn(&faraday_guide_sheet::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Guide(g))) if is(g)
        )
    }
}

/// Whether the guide stands: its sheet or pane (Close), or the strip at the foot (Expand).
fn guide_is_up(run: &Run) -> bool {
    run.draws_where(&guide(|g| {
        matches!(
            g,
            faraday_guide_sheet::Press::Close | faraday_guide_sheet::Press::Expand
        )
    }))
}

/// F1 puts the sheet back to the strip it came from (as Done does) and a second F1 puts the strip
/// away.
fn put_away(run: &mut Run) {
    for _ in 0..2 {
        if guide_is_up(run) {
            run.input(Input::Key(Key::Help));
            settle(run);
        }
    }
}

/// F1, and the guide opened whole where the window holds it as the strip at the foot.
fn help(run: &mut Run) {
    run.input(Input::Key(Key::Help));
    settle(run);
    let expand = guide(|g| matches!(g, faraday_guide_sheet::Press::Expand));
    if run.draws_where(&expand) {
        run.touch_where(&expand);
        settle(run);
    }
}

/// Invariant: In Faraday Demo, F1 on Check a signed message's first step opens the Guide at its Opening section, F1 again puts it away (a sheet back to its strip, the strip away), and after the check F1 opens it at the Verdict section.
/// Regression: F1 reached no screen, so no key opened the Guide, and the Demo's ? knew nothing of a step's section.
/// Owner: app
#[test]
fn f1_opens_the_guide_at_the_demos_step() {
    let mut run = on_check();
    help(&mut run);
    assert!(guide_is_up(&run), "F1 opens the guide");
    let seen = texts(&run);
    assert!(
        seen.iter().any(|t| t == "Opening"),
        "at the step's section: {seen:?}"
    );
    put_away(&mut run);
    assert!(!guide_is_up(&run), "F1 puts it away");

    let sample = check(|c| *c == CheckPress::Sample);
    run.touch_where(&sample);
    settle(&mut run);
    run.touch_where(&check(|c| matches!(c, CheckPress::File(_))));
    settle(&mut run);
    help(&mut run);
    assert!(guide_is_up(&run), "F1 opens the guide on the result");
    let seen = texts(&run);
    assert!(
        seen.iter().any(|t| t == "Verdict"),
        "at the result's section: {seen:?}"
    );
}
