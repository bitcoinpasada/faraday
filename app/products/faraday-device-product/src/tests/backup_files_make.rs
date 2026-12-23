//! Back up's wallet sheet item, by the presses a person makes: **Make it** puts the wallet's sheet
//! in the Outbox, the item is then done, and the plan goes on to Write to sticks' Lock and write (`docs/WALLETS.md` §13, `docs/BACKUP-FLOW.md` §10.2).

#![cfg(test)]

use faraday_backup::Press as BackUp;
use faraday_backup::board::{BoardPress, Ready};
use faraday_plan::Item;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::backup_flow_way_in::{after_the_lock, backup_flow_page, drawn};
use super::backup_sticks_read_back::{sticks_put_in, written_names};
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

fn enter(run: &mut Run) {
    run.input(Input::Key(Key::Enter));
    run.rest();
}

/// Back up's checklist for a key kept on paper and in a vault on a stick, the wallet sheet on the
/// paper as the plan has it: the templates printed, the words typed back, Save into the open vault
/// and on to the next item.
fn past_the_vault() -> Run {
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
    forward(&mut run);
    run.touch(&own(BackUp::Open(Item::Templates)));
    run.rest();
    forward(&mut run);
    forward(&mut run);
    run.typed(ORDINARY);
    enter(&mut run);
    forward(&mut run);
    let vault = own(BackUp::Open(Item::Vault(0)));
    if super::has(&run, &vault) {
        run.scroll_to(&vault);
        run.touch(&vault);
        run.rest();
    }
    // Save into; on to the item after it.
    forward(&mut run);
    forward(&mut run);
    run
}

/// The names the lock kept in the Outbox.
pub(super) fn kept_names(run: &Run) -> Vec<String> {
    run.fixtures
        .kept()
        .map(|k| {
            k.outbox
                .iter()
                .map(|(n, _)| n.as_str().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// Invariant: The wallet sheet's item offers Make it; its press (Enter) puts the wallet's sheet in the Outbox and the item is done, so the plan goes on to Write to sticks, whose Lock and write locks and opens the wallet's backup flow with the sheet kept for the stick, and the sticks written hold it once.
/// Regression: The wallet sheet had no Make, so a plan that held it never reached Lock and write (the backup's text was not built); then the sheet was kept for a stick that was never given it.
/// Owner: app
#[test]
fn make_it_puts_the_wallet_sheet_out_and_the_plan_reaches_lock_and_write() {
    let mut run = past_the_vault();
    assert!(
        drawn(&run, EN.item_title_the_wallet),
        "the wallet sheet's item: {:?}",
        run.texts()
    );
    assert!(
        drawn(&run, EN.item_action_make),
        "its Make it: {:?}",
        run.texts()
    );
    // Make it, by Enter: the sheet goes out, and the item is done.
    enter(&mut run);
    assert!(
        drawn(&run, EN.item_action_continue) || drawn(&run, EN.item_action_done),
        "the item is done: {:?}",
        run.texts()
    );
    // On through the items left (the envelopes), each settled.
    for _ in 0..4 {
        if drawn(&run, EN.backup_flow_lock_and_write) {
            break;
        }
        forward(&mut run);
    }
    assert!(
        drawn(&run, EN.backup_flow_lock_and_write),
        "Write to sticks: {:?}",
        run.texts()
    );
    forward(&mut run);
    assert!(run.fixtures.kept().is_some(), "the lock kept the carry");
    let names = kept_names(&run);
    assert!(
        names.iter().any(|n| n.ends_with("-backup.pdf")),
        "the wallet sheet waits for the stick: {names:?}"
    );
    let next = after_the_lock(&run);
    assert_eq!(next.page(), backup_flow_page(), "the backup flow opens");
    // The sticks written: the sheet is on one of them, once.
    let (_kit, next) = sticks_put_in(&run, &["stick", "stick2"]);
    let sticks = written_names(&next);
    let sheets = sticks
        .iter()
        .flatten()
        .filter(|n| n.ends_with("-backup.pdf"));
    assert_eq!(sheets.count(), 1, "{sticks:?} {:?}", next.texts());
}
