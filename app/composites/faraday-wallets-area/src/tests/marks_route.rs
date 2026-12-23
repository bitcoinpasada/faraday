//! The marks a wallet's backup flow carried across its lock reach Back up (`docs/BACKUP-FLOW.md`
//! §10.2).

use faraday_kernel::{FlowMsg, Route, WalletId};

use crate::Msg;
use crate::update::backup_flow_out;

/// Invariant: The marks a wallet's backup flow kept across a lock reach Back up, each as the flow carried it.
/// Regression: One mark is handed back as another, so after the unlock an item done shows as not done, or the other way round.
/// Owner: app
#[test]
fn a_flows_kept_marks_reach_back_up_as_they_are() {
    for (printed, shown, envelopes) in [
        (true, false, false),
        (false, true, false),
        (false, false, true),
    ] {
        let marks = faraday_backup_flow::Marked {
            printed,
            shown,
            envelopes,
            typed: vec![1],
            scanned: vec![2],
            phrased: vec![3],
            kef: vec![4],
            parts: vec![(5, 6)],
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
                printed,
                shown,
                envelopes,
                typed: vec![1],
                scanned: vec![2],
                phrased: vec![3],
                kef: vec![4],
                parts: vec![(5, 6)],
                files: vec![faraday_plan::Item::Sheets, faraday_plan::Item::SeedFiles],
            }
        );
    }
}
