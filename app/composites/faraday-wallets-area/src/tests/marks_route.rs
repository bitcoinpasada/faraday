//! Back up begun on a wallet asks its backup flow for the marks it carried across its lock, and
//! the flow's answer reaches Back up (`docs/BACKUP-FLOW.md` §10.2).

use faraday_kernel::{FlowMsg, Route, WalletId};
use faraday_text::Text;

use crate::Msg;
use crate::update::{backup_flow_out, backup_out};

/// Invariant: Back up's Begun goes to the wallet's backup flow with the wallet and its checksum, and the flow's MarksKept comes back to Back up with every mark as the flow carried it.
/// Regression: The area had no route between the two, so Back up's past-lock message was never sent and the marks the flow carried were read by no one.
/// Owner: app
#[test]
fn begun_and_the_carried_marks_are_routed_between_back_up_and_its_flow() {
    let asked = backup_out(faraday_backup::Out::Begun {
        wallet: WalletId::minted(2),
        checksum: Text::of("qwer1234"),
    });
    assert!(matches!(
        asked,
        Route::To(Msg::BackupFlow(FlowMsg::Own(
            faraday_backup_flow::Own::BackUpBegun { wallet, checksum }
        ))) if wallet == WalletId::minted(2) && checksum.as_str() == "qwer1234"
    ));
    let marks = faraday_backup_flow::Marked {
        printed: true,
        shown: true,
        envelopes: false,
        typed: vec![0],
        scanned: vec![1],
        phrased: vec![0],
        kef: vec![1],
        parts: vec![(0, 2)],
        strings: vec![(1, 0), (1, 1)],
        skipped: vec![(1, 1)],
        vaults: vec![0, 1],
        files: vec![faraday_plan::Item::Sheets, faraday_plan::Item::SeedFiles],
    };
    let back = backup_flow_out(faraday_backup_flow::Out::MarksKept {
        wallet: WalletId::minted(2),
        marks: Box::new(marks),
    });
    let Route::To(Msg::Backup(FlowMsg::Own(faraday_backup::Own::MarksKept { wallet, marks }))) =
        back
    else {
        panic!("the flow's marks go to Back up");
    };
    assert_eq!(wallet, WalletId::minted(2));
    assert_eq!(
        *marks,
        faraday_backup::Returned {
            printed: true,
            shown: true,
            envelopes: false,
            typed: vec![0],
            scanned: vec![1],
            phrased: vec![0],
            kef: vec![1],
            parts: vec![(0, 2)],
            strings: vec![(1, 0), (1, 1)],
            skipped: vec![(1, 1)],
            vaults: vec![0, 1],
            files: vec![faraday_plan::Item::Sheets, faraday_plan::Item::SeedFiles],
        }
    );
}
