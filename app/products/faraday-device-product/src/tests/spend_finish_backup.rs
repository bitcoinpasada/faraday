//! A spend short of nothing but a backup: a key made here waits for it, and Signers leads to that
//! backup, begun there or left part way.
//!
//! The walk makes a key, locks and starts again, so it takes over a second.

use faraday_backup::Press as BackUp;
use faraday_backup::board::BoardPress;
use faraday_port::bytes::Bytes;
use faraday_present::FlowPress;
use faraday_spend::Press as S;
use faraday_strings::EN;
use faraday_text::Text;

use super::backup_release::{key_back_at, locked_with, press};
use super::home_sign_lead::sign_from_home;
use super::spend_keys::{on_to, own};
use super::*;

/// The spend carried on from Home to Signers, where the key made here says it waits, and Finish the
/// backup pressed on its row.
fn finish_the_backup(run: &mut Run) {
    sign_from_home(run);
    let finish = own(S::FinishBackup);
    on_to(run, &finish);
    let says = run.page_lines();
    assert!(
        says.iter().any(|l| l.contains(EN.glance_waiting_backup)),
        "{says:?}"
    );
    run.bring_where(&finish);
    run.rest();
}

/// Invariant: At Signers, Finish the backup on the row of a key made here opens the backup of the spend's wallet: its plan where none was begun, and the one begun as it was left, at its plan with the answer given and at its checklist.
/// Regression: Signers led nowhere, or Finish the backup began the backup anew and the plan's answers were lost.
/// Owner: app
#[test]
fn finish_the_backup_at_signers_opens_the_backup_as_it_was_left() {
    let (words, mut carry) = locked_with(|_| Vec::new());
    // A 2-of-3 wallet the spend registers: a single key's spend has no Signers.
    let psbt = faraday_testkit::registrable_with(&words).expect("the spend is made");
    carry.inbox.push((Text::of("pay.psbt"), Bytes::new(psbt)));
    let mut run = key_back_at((1920, 1080, 160), Path::new(""), &words, carry);
    sign_from_home(&mut run);
    run.bring_where(own(S::RegisterOpen));
    run.rest();
    run.hold(&Press::App(AppPress::Device(
        faraday_device::Press::Signing(faraday_signing_area::Press::Spend(FlowPress::Own(
            S::RegisterHold,
        ))),
    )));
    run.rest();

    finish_the_backup(&mut run);
    let begun = run.page_lines();
    let software = BackUp::Board(Box::new(BoardPress::Software));
    press(&mut run, &back_up(FlowPress::Own(software)));
    let (page, plan) = (run.page(), run.page_lines());
    assert_ne!(plan, begun, "the press changed the plan");

    finish_the_backup(&mut run);
    assert_eq!(run.page(), page, "{:?}", run.texts());
    assert_eq!(run.page_lines(), plan, "the plan as it was left");

    press(&mut run, &back_up_continue());
    let (page, list) = (run.page(), run.page_lines());
    assert_ne!(list, plan, "the checklist");
    finish_the_backup(&mut run);
    assert_eq!(run.page(), page, "{:?}", run.texts());
    assert_eq!(run.page_lines(), list, "the checklist as it was left");
}
