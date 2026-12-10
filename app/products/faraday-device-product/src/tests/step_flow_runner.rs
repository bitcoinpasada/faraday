//! A step flow's runner keeps which steps are done: Back goes to the step before, a row of Your
//! choices opens a step done or the first not done and no step further on, and a flow left and
//! come back to stands at the first step not done. Vanity runs on the runner's own moves, so these
//! are its Back and rows, driven by drawn presses alone.

use faraday_present::FlowPress as F;
use faraday_present::Pressed as _;
use faraday_vanity::{Press as Van, Step};

use super::{
    AppPress, KeysPress, ORDINARY, ORDINARY_TOO, Page, Press, Run, key_typed_on, keys_press,
    open_keys_page, with_typed_at,
};

const WIDE: (u16, u16, u16) = (1600, 1100, 160);
const NARROW: (u16, u16, u16) = (480, 640, 286);

/// Two ordinary keys loaded, on a window of `size`, Vanity opened on its Key step.
fn vanity_on(size: (u16, u16, u16)) -> Run {
    let mut run = key_typed_on(with_typed_at(size, ORDINARY), ORDINARY_TOO);
    open_keys_page(&mut run, faraday_kernel::Tool::Vanity);
    run
}

fn key_row(p: &Press) -> bool {
    keys_press(|k| matches!(k, KeysPress::Vanity(F::Own(Van::Key(_)))))(p)
}

fn dial_row(p: &Press) -> bool {
    keys_press(|k| matches!(k, KeysPress::Vanity(F::Own(Van::Dial(_)))))(p)
}

fn script_row(p: &Press) -> bool {
    keys_press(|k| matches!(k, KeysPress::Vanity(F::Own(Van::Script(_)))))(p)
}

fn prefix_field(p: &Press) -> bool {
    keys_press(|k| matches!(k, KeysPress::Vanity(F::Own(Van::Field(_)))))(p)
}

/// The row of Your choices that opens `step`.
fn choice_row(step: Step) -> impl Fn(&Press) -> bool {
    keys_press(move |k| matches!(k, KeysPress::Vanity(F::Open(s)) if *s == step))
}

/// Which of Vanity's first four steps the card on screen is.
fn card(run: &Run) -> Step {
    let mut stands = Vec::new();
    for (step, is) in [
        (Step::Key, key_row as fn(&Press) -> bool),
        (Step::Dial, dial_row),
        (Step::Script, script_row),
        (Step::Prefix, prefix_field),
    ] {
        if run.draws_where(is) {
            stands.push(step);
        }
    }
    assert_eq!(stands.len(), 1, "one card stands: {stands:?}");
    stands[0]
}

/// A key, the account dial and a kind of address chosen, which leaves the characters to type.
fn chosen(run: &mut Run) {
    run.touch_where(key_row);
    run.rest();
    run.touch_where(dial_row);
    run.rest();
    run.touch_where(script_row);
    run.rest();
    assert_eq!(card(run), Step::Prefix, "the three choices made");
}

fn back(run: &mut Run) {
    run.touch_where(|p| p.kind() == "faraday-present.Back" || *p == Press::App(AppPress::Back));
    run.rest();
}

/// The flow left for Home and Tools' Vanity tile pressed again.
fn left_and_back(run: &mut Run) {
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.rest();
    assert!(!run.draws_where(dial_row), "Vanity is left");
    open_keys_page(run, faraday_kernel::Tool::Vanity);
}

/// Invariant: Back on a step of a flow on the runner goes to the step before: from the characters to the kind of address, to the dial and to the key, and Back from the first step leaves the flow.
/// Regression: Back went nowhere or left the flow from a middle step.
/// Owner: app
#[test]
fn back_goes_to_the_step_before() {
    for size in [WIDE, NARROW] {
        let mut run = vanity_on(size);
        chosen(&mut run);
        back(&mut run);
        assert_eq!(
            card(&run),
            Step::Script,
            "{size:?}: Back from the characters"
        );
        back(&mut run);
        assert_eq!(card(&run), Step::Dial, "{size:?}: Back from the kind");
        back(&mut run);
        assert_eq!(card(&run), Step::Key, "{size:?}: Back from the dial");
        back(&mut run);
        assert!(
            !run.draws_where(key_row),
            "{size:?}: Back from the first step leaves"
        );
    }
}

/// Invariant: A flow on the runner left and come back to stands at the first step not done: Vanity left on the dial after Back from the characters returns to the kind of address, the step its choices stopped before, not the dial it was left on.
/// Regression: A flow left came back to the step it was left at, a step already done, though the person's next choice was further on.
/// Owner: app
#[test]
fn a_flow_come_back_to_stands_at_the_first_step_not_done() {
    for size in [WIDE, NARROW] {
        let mut run = vanity_on(size);
        chosen(&mut run);
        back(&mut run);
        back(&mut run);
        assert_eq!(card(&run), Step::Dial, "{size:?}: left on the dial");
        left_and_back(&mut run);
        assert_eq!(
            card(&run),
            Step::Script,
            "{size:?}: back at the first step not done"
        );
    }
}

/// Invariant: A step the flow went on from stands as done only while its answer stands: after Back to the dial the kind of address and the characters are not done, and their rows of Your choices open the kind (the first not done) but not the characters further on.
/// Regression: Every row opened wherever the key was chosen, so a row skipped the steps between and the characters opened with no kind chosen.
/// Owner: app
#[test]
fn a_row_opens_a_step_done_or_the_first_not_done_and_no_further() {
    let mut run = vanity_on(WIDE);
    chosen(&mut run);
    back(&mut run);
    back(&mut run);
    assert_eq!(card(&run), Step::Dial);
    // Further on than the first step not done.
    if run.draws_where(choice_row(Step::Prefix)) {
        run.touch_where(choice_row(Step::Prefix));
        run.rest();
    }
    assert_eq!(card(&run), Step::Dial, "the characters' row opens nothing");
    run.touch_where(choice_row(Step::Script));
    run.rest();
    assert_eq!(card(&run), Step::Script, "the first step not done opens");
    run.touch_where(choice_row(Step::Key));
    run.rest();
    assert_eq!(card(&run), Step::Key, "a step done opens");
}

/// Invariant: A change on an earlier step that the later steps no longer fit makes them not done: after the key of a search is chosen again, the dial, the kind and the characters are not done and the characters' row opens nothing.
/// Regression: A later step stayed done after the key it was chosen for was changed, and its row opened onto a choice that no longer held.
/// Owner: app
#[test]
fn a_change_before_a_step_makes_it_not_done() {
    let mut run = vanity_on(WIDE);
    chosen(&mut run);
    // The first key chosen: the dial, the kind and the characters follow it.
    run.touch_where(choice_row(Step::Key));
    run.rest();
    assert_eq!(card(&run), Step::Key);
    run.touch_where(key_row);
    run.rest();
    assert_eq!(card(&run), Step::Dial);
    if run.draws_where(choice_row(Step::Prefix)) {
        run.touch_where(choice_row(Step::Prefix));
        run.rest();
    }
    assert_eq!(card(&run), Step::Dial, "the characters are not done");
}
