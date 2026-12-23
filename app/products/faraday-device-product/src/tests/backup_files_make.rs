//! Back up's wallet sheet item, by the presses a person makes: **Make it** puts the wallet's sheet
//! in the Outbox, the item is then done, and the plan goes on to Write to sticks' Lock and write (`docs/WALLETS.md` §13, `docs/BACKUP-FLOW.md` §10.2).
//!
//! The walk goes over two processes of the whole app, so it takes over a second.

#![cfg(test)]

use faraday_backup::Press as BackUp;
use faraday_backup::board::{BoardPress, Ready};
use faraday_plan::Item;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::backup_flow_way_in::{after_the_lock, backup_flow_page, drawn};
use super::backup_key_sticks::the_kept_file;
use super::backup_sticks_read_back::sticks_put_in;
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

/// The open item's Continue from the keyboard: Tab to it, then Enter.
fn forward_by_keys(run: &mut Run) {
    let forward = back_up_continue();
    let mut tabs = 0;
    while run.runtime.focused() != Some(&forward) {
        assert!(tabs < 80, "Tab never reaches Continue: {:?}", run.texts());
        run.input(Input::Key(Key::Tab));
        run.rest();
        tabs += 1;
    }
    enter(run);
}

/// What the row of the item titled `title` says of it in Your choices: "To do" or "Done".
fn state_of(run: &Run, title: &str) -> Option<String> {
    let texts: Vec<String> = run.texts().iter().map(|t| t.to_string()).collect();
    let mut rows = texts.windows(2).filter(|w| w[0] == title);
    rows.find(|w| w[1] == EN.backup_to_do || w[1] == EN.backup_done)
        .map(|w| w[1].clone())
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
    forward_by_keys(&mut run);
    forward_by_keys(&mut run);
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

/// Invariant: The wallet sheet's item offers Make it; its press puts the wallet's sheet in the Outbox and its row then says Done; Save into, Make it, the envelopes and Lock and write are each pressed by Tab to the button and Enter, and the sheet is written to a stick.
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
    let sheet = |run: &Run| state_of(run, EN.item_title_the_wallet);
    assert_eq!(sheet(&run).as_deref(), Some(EN.backup_to_do));
    // Make it, from the keyboard: the sheet goes out, and the item is done.
    forward_by_keys(&mut run);
    assert_eq!(
        sheet(&run).as_deref(),
        Some(EN.backup_done),
        "{:?}",
        run.texts()
    );
    // On through the items left (the envelopes), each settled.
    for _ in 0..4 {
        if drawn(&run, EN.backup_flow_lock_and_write) {
            break;
        }
        forward_by_keys(&mut run);
    }
    assert!(
        drawn(&run, EN.backup_flow_lock_and_write),
        "Write to sticks: {:?}",
        run.texts()
    );
    forward_by_keys(&mut run);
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
    let _ = the_kept_file(&run, &next, "-backup.pdf");
}
