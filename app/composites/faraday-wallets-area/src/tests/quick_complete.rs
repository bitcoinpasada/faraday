//! Back up's quick paper backup, complete at its match, ends the creation it was begun from
//! without leaving the end card (`docs/BACKUP-FLOW.md` §19.7).

use faraday_app_test::{TestView, seen};
use faraday_kernel::{Carried, Ending, Feature, Route};

use super::kind_press;
use crate::{Msg, Out, Wallets};

/// Invariant: The quick paper backup's Complete, begun from Make a new wallet, reaches Make a new wallet as its BackedUp and nothing leaves the screen; begun elsewhere it is dropped.
/// Regression: Complete went up as a Finished, so the end card's page closed at the match, or the creation stood and the idle lock stayed off after the backup was done.
/// Owner: app
#[test]
fn a_complete_quick_backup_ends_the_creation_and_leaves_the_end_card_standing() {
    let told =
        crate::update::backup_out(faraday_backup::Out::Complete(faraday_backup::From::Create));
    let Route::To(told) = told else {
        panic!("a complete quick backup from Create is told to Make a new wallet");
    };
    assert!(matches!(told, Msg::BackedUp));
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Wallets::start(&mut Carried::empty(), &cx).0;
    let _ = Wallets::update(&mut state, kind_press(), &cx);
    assert!(Wallets::refuses(&state, &told, &cx.view).is_none());
    let fx = Wallets::update(&mut state, told, &cx);
    assert!(
        !seen(fx)
            .outs
            .iter()
            .any(|o| matches!(o, Out::Leave(Ending::Finished))),
        "the end card stays: Open the wallet leaves"
    );
    for from in [
        faraday_backup::From::Wallet,
        faraday_backup::From::Vault,
        faraday_backup::From::Restore,
    ] {
        match crate::update::backup_out(faraday_backup::Out::Complete(from)) {
            Route::Drop => {}
            _ => panic!("a quick backup begun elsewhere tells no one"),
        }
    }
}
