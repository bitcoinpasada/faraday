//! Spend run whole by touch (`docs/FLOWS.md`, Spend tab; DESIGN §5, `Spend`): Review states
//! whether the transaction is replaceable, and its table of inputs and outputs stands only
//! between its Show the table and Hide the table.

use faraday_present::FlowPress as F;
use faraday_strings::EN;

use super::*;

/// Invariant: Opened from Home's Sign on a PSBT the device holds a key of, Spend's Review draws its table of inputs only after a touch on Show the table, and takes it away on a touch on Hide the table.
/// Regression: Review drew every input and output at once with no way to put them away.
/// Owner: app
#[test]
fn reviews_table_shows_and_hides_by_touch() {
    let mut run = with_a_wallet_and_its_psbt_in_the_inbox();
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Home(
                faraday_home::Press::Sign(_)
            )))
        )
    });
    run.rest();
    let spend = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::Spend,
    ));
    assert_eq!(run.page(), (spend.scope, spend.n), "Sign opened Spend");
    let toggle = spend_press(|s| matches!(s, F::Own(faraday_spend::Press::ToggleTable)));
    let shown = scrolled_through(&mut run);
    assert!(!shown.iter().any(|t| t == EN.step_input), "{shown:?}");
    run.bring_where(&toggle);
    run.rest();
    let shown = scrolled_through(&mut run);
    assert!(
        shown.iter().any(|t| t == EN.step_hide_the_table),
        "{shown:?}"
    );
    assert!(shown.iter().any(|t| t == EN.step_input), "{shown:?}");
    run.bring_where(&toggle);
    run.rest();
    let shown = scrolled_through(&mut run);
    assert!(
        shown.iter().any(|t| t == EN.step_show_the_table),
        "{shown:?}"
    );
    assert!(!shown.iter().any(|t| t == EN.step_input), "{shown:?}");
}

/// Invariant: On the small panel Review's Continue is offered only with the end of the card in view: until then the foot reads Scroll to the end, each touch of it brings more of the card in, and the last row of its open table, the fee, is on screen when Continue comes; scrolled back up, Continue waits again.
/// Regression: Continue stood at the panel's foot from the start, so a transaction was gone past with its fee, recipients and warnings never in view.
/// Owner: app
#[test]
fn review_is_read_to_its_end_before_continue() {
    let mut run = with_a_wallet_and_its_psbt_in_the_inbox();
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Home(
                faraday_home::Press::Sign(_)
            )))
        )
    });
    run.rest();
    let go_on = spend_press(|s| *s == F::continue_hit());
    let read_on = spend_press(|s| matches!(s, F::ReadOn(_)));
    let toggle = spend_press(|s| matches!(s, F::Own(faraday_spend::Press::ToggleTable)));
    run.bring_where(&toggle);
    run.rest();
    // The table stands open: the card goes on below the panel again, from its top.
    for _ in 0..60 {
        run.wheel(-120);
    }
    run.rest();
    assert!(!run.draws_where(&go_on), "Continue before the end was seen");
    let mut touches = 0;
    while run.draws_where(&read_on) {
        assert!(
            !run.draws_where(&go_on),
            "one of the two stands at the foot"
        );
        assert!(run.texts().iter().any(|t| t == EN.step_scroll_to_end));
        run.touch_where(&read_on);
        run.rest();
        touches += 1;
        assert!(touches < 30, "Scroll to the end never reaches it");
    }
    assert!(touches > 0);
    assert!(run.draws_where(&go_on), "Continue at the card's end");
    let seen = run.texts();
    assert!(
        seen.iter().any(|t| t == EN.step_fee),
        "the last row: {seen:?}"
    );
    run.wheel(-120);
    run.rest();
    assert!(!run.draws_where(&go_on), "scrolled back up");
}

/// Every line the page draws as the wheel takes it from its top to its foot.
fn scrolled_through(run: &mut Run) -> Vec<String> {
    let mut shown = Vec::new();
    for dy in [-40, 40] {
        for _ in 0..40 {
            shown.extend(run.texts());
            run.input(Input::Wheel {
                at: run.over_the_page(240, 200),
                dx: 0,
                dy,
            });
            for _ in 0..4 {
                run.fixtures.advance(100);
                run.settle();
            }
        }
    }
    shown.extend(run.texts());
    shown
}
