//! Back up begun on a wallet asks its backup flow for the marks it carried across its lock, and
//! the flow's answer reaches Back up (`docs/BACKUP-FLOW.md` §10.2).

use faraday_kernel::{FlowMsg, Route, WalletId};
use faraday_text::Text;

use crate::Msg;
use crate::update::{backup_flow_out, backup_out, create_out, restore_out, wallets_out};

/// Invariant: Back up's Begun goes to the wallet's backup flow with the wallet and its checksum, and the flow's MarksKept comes back to Back up with every mark as the flow carried it.
/// Regression: The area had no route between the two, so Back up's past-lock message was never sent and the marks the flow carried were read by no one.
/// Owner: app
#[test]
fn begun_and_the_carried_marks_are_routed_between_back_up_and_its_flow() {
    let asked = backup_out(faraday_backup::Out::Begun {
        wallet: WalletId::minted(2),
        checksum: Text::of("qwer1234"),
        same: Text::of("ab12"),
    });
    assert!(matches!(
        asked,
        Route::To(Msg::BackUpBegun { wallet, checksum, same })
            if wallet == WalletId::minted(2) && (&*checksum, &*same) == ("qwer1234", "ab12")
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
            files: vec![faraday_plan::Item::Sheets, faraday_plan::Item::SeedFiles],
        }
    );
}

/// Invariant: A change of the plan on Back up's board past the lock goes to the wallet's backup flow with the wallet's checksum, and the plan the flow keeps comes back to Back up as the flow has it.
/// Regression: Neither had a way to the other, so a vault added on Back up's board past the lock was never made.
/// Owner: app
#[test]
fn a_plan_changed_past_the_lock_goes_to_the_flow_and_comes_back() {
    let mut answers = faraday_plan::Answers::default();
    answers.places = 3;
    let changed = backup_out(faraday_backup::Out::PlanChanged {
        checksum: Text::of("qwer1234"),
        to: Box::new(answers.clone()),
    });
    assert!(matches!(
        changed,
        Route::To(Msg::BackupFlow(FlowMsg::Own(faraday_backup_flow::Own::Plan { checksum, to })))
            if checksum.as_str() == "qwer1234" && *to == answers
    ));
    let shape = faraday_plan::Shape {
        m: 2,
        keys: 3,
        paths: Vec::new(),
        seeds: Vec::new(),
        splits: false,
        vaults: 1,
        seed_alone_fails: true,
        text_files: false,
        silent: false,
        said: false,
    };
    let now = backup_flow_out(faraday_backup_flow::Out::PlanNow(Box::new(
        faraday_backup_flow::PlanNow {
            checksum: Text::of("qwer1234"),
            shape: shape.clone(),
            answers: answers.clone(),
        },
    )));
    let Route::To(Msg::Backup(FlowMsg::Own(faraday_backup::Own::PlanNow(now)))) = now else {
        panic!("the flow's plan goes to Back up");
    };
    assert!(now.checksum.as_str() == "qwer1234" && now.shape == shape && now.answers == answers);
}

/// Invariant: Back up begun on a wallet from its page, from Make a new wallet's Check or from Restore's end card tells Make a new wallet and the wallet's backup flow that it was begun on that wallet.
/// Regression: Make a new wallet heard only of a Back up begun from its own Check, so Change stayed offered once the made wallet's backup had begun elsewhere, and took back a wallet whose keys were already written down.
/// Owner: app
#[test]
fn back_up_begun_anywhere_is_told_to_make_a_new_wallet() {
    use faraday_kernel::{Carried, Feature};
    let held = super::spending();
    let view = faraday_app_test::TestView::device();
    let mut cx = view.ctx();
    cx.view.session = &held;
    cx.view.mode.network = faraday_bip::keys::Network::Testnet;
    let wallet = WalletId::minted(0);
    for begin in [
        wallets_out(faraday_wallets::Out::BackUp(wallet)),
        create_out(faraday_create::Out::Checked { wallet }),
        restore_out(faraday_restore::Out::BackUp(wallet)),
    ] {
        let Route::To(begin) = begin else {
            panic!("Back up begins");
        };
        let mut state = crate::Wallets::start(&mut Carried::empty(), &cx).0;
        let fx = faraday_app_test::seen(crate::Wallets::update(&mut state, begin, &cx));
        assert!(
            matches!(
                fx.thens.as_slice(),
                [Msg::BackUpBegun { wallet: w, .. }] if *w == wallet
            ),
            "told of the wallet"
        );
    }
}
