//! A stick arriving while the backup flow is on screen is the flow's: the visit does not take the
//! person to Files (BACKUP-FLOW, "Never the stick visit").

use faraday_fixture_adapters::Scripted;

use faraday_present::FlowPress;

use super::{
    AppPress, Kit, ORDINARY, Page, Press, Run, back_up, create_flow, has, key_typed_on,
    make_a_backup_plan, making_a_wallet_on,
};

/// A stick put in (`true`) or pulled, and the run left to settle.
fn stick(run: &mut Run, inn: bool) {
    let id = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    run.fixtures.input(&[Scripted::Stick(id, inn)]);
    run.settle();
    run.rest();
}

/// Back up's plan opened for a new wallet by presses, the kit's stick out.
fn at_plan(kit: &Kit) -> Run {
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    stick(&mut run, false);
    let mut run = making_a_wallet_on(key_typed_on(run, ORDINARY));
    let forward = create_flow(FlowPress::continue_hit());
    for _ in 0..3 {
        run.scroll_to(&forward);
        run.touch(&forward);
        run.rest();
    }
    make_a_backup_plan(&mut run);
    assert!(
        has(&run, &back_up(FlowPress::ChoicesOpen)),
        "Back up's plan is open"
    );
    run
}

/// Invariant: A stick that arrives while Back up's plan is on screen leaves the person on the flow; the same stick arriving on Home shows Files.
/// Regression: The stick visit's Show was acted on over the backup flow, pulling the person to Files mid-backup, where `main` dropped it.
/// Owner: app
#[test]
fn a_stick_arriving_over_the_backup_flow_leaves_the_flow_shown() {
    let kit = Kit::with_an_empty_stick();
    let mut run = at_plan(&kit);
    let plan = run.page();
    stick(&mut run, true);
    assert_eq!(run.page(), plan, "the flow stays on screen");

    // The same arrival on a menu page shows the visit.
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    stick(&mut run, false);
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    let home = run.page();
    stick(&mut run, true);
    assert_ne!(run.page(), home, "on Home the stick shows Files");
}
