//! Back up's Write to sticks and its Lock and write, by the presses a person makes: the checklist
//! goes to the wallet's backup flow, the lock follows at once, and the next process opens on the
//! backup flow's Write card with the plan's sticks and the checklist kept (`docs/BACKUP-FLOW.md`
//! §10.2, §4.5).

#![cfg(test)]

use faraday_backup::Press as BackUp;
use faraday_backup::board::{BoardPress, Ready, Thing, Zone};
use faraday_plan::Item;
use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_port::event::{Input, Key};
use faraday_port::storage::StickId;
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_text::Text;

use super::backup_flow_way_in::{after_the_lock, backup_flow_page, drawn, kept_by};
use super::backup_vault_save::at_the_plan_from;
use super::{ORDINARY, Run, back_up, back_up_continue};
use crate::Press;

fn own(p: BackUp) -> Press {
    back_up(FlowPress::Own(p))
}

fn forward(run: &mut Run) {
    let forward = back_up_continue();
    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
}

/// Back up's checklist for a key kept on paper and in a vault on a stick, every item but Write to
/// sticks done as a person does them: the templates printed, the words typed back, Save into the
/// open vault, the envelopes ready. Write to sticks is open.
fn at_write_to_sticks() -> Run {
    let vault = faraday_testkit::test_vault().unwrap_or_default();
    let mut run = at_the_plan_from(super::with_a_vault_given(
        vault,
        (1366, 768, 96),
        Some([7; 32]),
    ));
    run.watch_text();
    let plan = own(BackUp::Board(Box::new(BoardPress::Plan(
        Ready::PaperAndVault,
    ))));
    run.scroll_to(&plan);
    run.touch(&plan);
    run.rest();
    // The wallet sheet taken off the paper: the vault keeps the description.
    for p in [
        BoardPress::Customize,
        BoardPress::Off(Zone::Paper(0), Thing::Whole),
    ] {
        let p = own(BackUp::Board(Box::new(p)));
        run.scroll_to(&p);
        run.touch(&p);
        run.rest();
    }
    forward(&mut run);
    run.touch(&own(BackUp::Open(Item::Templates)));
    run.rest();
    forward(&mut run);
    forward(&mut run);
    run.typed(ORDINARY);
    run.input(Input::Key(Key::Enter));
    run.rest();
    forward(&mut run);
    let vault = own(BackUp::Open(Item::Vault(0)));
    if super::has(&run, &vault) {
        run.scroll_to(&vault);
        run.touch(&vault);
        run.rest();
    }
    // Save into; on to the envelopes; the envelopes ready.
    for _ in 0..3 {
        forward(&mut run);
    }
    let sticks = own(BackUp::Open(Item::Sticks));
    if super::has(&run, &sticks) {
        run.scroll_to(&sticks);
        run.touch(&sticks);
        run.rest();
    }
    run
}

/// Invariant: Write to sticks' Lock and write, once every other item is done, locks at once with no Lock sheet, and the next process opens on the wallet's backup flow at its Write card, a row for the vault's stick, with the backup named by the wallet.
/// Regression: The item had no Lock and write, or the checklist was not handed to the backup flow, so nothing came back after the lock and the backup could never be written.
/// Owner: app
#[test]
fn lock_and_write_hands_the_checklist_to_the_backup_flow() {
    let mut run = at_write_to_sticks();
    assert!(
        drawn(&run, EN.backup_flow_lock_and_write),
        "Write to sticks' foot: {:?}",
        run.texts()
    );
    assert!(run.fixtures.kept().is_none());
    forward(&mut run);
    assert_eq!(run.sheets(), 0, "no Lock sheet asks: {:?}", run.texts());
    assert!(run.fixtures.kept().is_some(), "the lock kept the carry");
    let next = after_the_lock(&run);
    assert_eq!(next.page(), backup_flow_page(), "the backup flow opens");
    assert!(
        drawn(&next, EN.medium_write_the_sticks),
        "on Write: {:?}",
        next.texts()
    );
    assert!(
        drawn(&next, "Place 1"),
        "a row for the vault's stick at its place: {:?}",
        next.texts()
    );
}

/// Invariant: After Back up's Lock and write, a stick put in at Write and confirmed as the plan's takes the vault's file, which is then listed as written.
/// Regression: The flow kept only the vault's number over the lock, not which vault it was, so no sealed file was found for it and its stick could never be written.
/// Owner: app
#[test]
fn the_vault_of_the_plan_is_written_to_its_stick_after_the_lock() {
    let mut run = at_write_to_sticks();
    forward(&mut run);
    let kit = super::Kit::with_an_empty_stick();
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(kept_by(&run));
    let mut next = Run::start_with(fixtures, 480, 640);
    let stick = || StickId(Text::of("stick"));
    next.fixtures.input(&[Scripted::Stick(stick(), false)]);
    next.settle();
    next.watch_text();
    next.fixtures.input(&[Scripted::Stick(stick(), true)]);
    next.settle();
    next.rest();
    super::backup_flow_make::forward(&mut next);
    for _ in 0..20 {
        next.settle();
        next.rest();
    }
    let vaults = next
        .fixtures
        .written()
        .iter()
        .filter(|(_, name, _)| name.as_str().ends_with(".kdbx"))
        .count();
    assert_eq!(vaults, 1, "the vault's file: {:?}", next.texts());
}
