//! A key made here whose backup is not done, at Signers.

use faraday_app_test::{TestView, seen};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_testkit::{kits, test_seeds};

use crate::finish_tests::{P, at_signers, frame, touch};
use crate::{Out, Press};

const SIZE: (u16, u16) = (1000, 1400);

/// Invariant: At Signers a key that waits for its backup says so, and its row's Finish the backup asks for the backup of the wallet the spend is from; a key that waits for none has no such row.
/// Regression: The row said the key signs here, and only Sign then refused it, with no way on to its backup.
/// Owner: app
#[test]
fn a_key_that_waits_for_its_backup_leads_to_it() {
    let tv = || {
        TestView::demo()
            .with_selftest_passed()
            .with_key(test_seeds()[0])
            .with_loaded_wallet(kits()[0].clone())
    };
    let finish: P = FlowPress::Own(Press::FinishBackup);
    let free = tv();
    let (presses, texts) = frame(&at_signers(&free), &free, SIZE);
    let waits = |texts: &[String]| texts.iter().any(|t| t.contains(EN.glance_waiting_backup));
    assert!(!presses.contains(&finish) && !waits(&texts), "{texts:?}");

    let held = tv().with_held_key();
    let wallet = held.ctx().view.session.wallets()[0].id;
    let mut flow = at_signers(&held);
    let (_, texts) = frame(&flow, &held, SIZE);
    assert!(waits(&texts), "{texts:?}");
    let outs = seen(touch(&mut flow, &held, SIZE, &finish)).outs;
    assert!(matches!(outs.as_slice(), [Out::BackUp(of)] if *of == wallet));
}
