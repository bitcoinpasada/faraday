//! Spend run whole by touch (`docs/FLOWS.md`, Spend tab; DESIGN §5, `Spend`): Review states
//! whether the transaction is replaceable, and its table of inputs and outputs stands only
//! between its Show the table and Hide the table.

use faraday_present::FlowPress as F;
use faraday_strings::EN;

use super::*;

/// Invariant: Opened from Home's Sign on a PSBT the device holds a key of, Spend's Review states whether the transaction is replaceable, draws its table of inputs only after a touch on Show the table, and takes it away on a touch on Hide the table.
/// Regression: Review drew every input and output at once with no way to put them away, and said nothing of replacement.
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
    // The PSBT's spend opens on Review, which states whether it is replaceable.
    let toggle = spend_press(|s| matches!(s, F::Own(faraday_spend::Press::ToggleTable)));
    let shown = scrolled_through(&mut run);
    assert!(
        shown.iter().any(|t| t == EN.step_replacement),
        "Review states whether it is replaceable: {shown:?}"
    );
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
