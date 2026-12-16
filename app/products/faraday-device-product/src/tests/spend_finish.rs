//! Spend's Finish run by touch (`docs/WALLETS.md` §4): once the device's key signs a single-key
//! spend, Finish states the finished transaction's id, takes it apart on Decode it, and takes a
//! result back out of the Outbox on Remove, which then offers Make again.

use faraday_present::FlowPress as F;

use super::*;

/// Home's Sign on the Inbox's PSBT, its steps gone through by their drawn Continues, and Sign
/// here touched: Spend stands at Finish.
fn signed_to_finish() -> Run {
    let mut run = with_a_wallet_and_its_psbt_in_the_inbox();
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Home(
                faraday_home::Press::Sign(_)
            )))
        )
    });
    run.rest();
    let sign = spend_press(|s| matches!(s, F::Own(faraday_spend::Press::SignHere)));
    let forward = spend_press(|s| matches!(s, F::Forward(_)));
    for _ in 0..30 {
        if run.draws_where(&sign) {
            break;
        }
        run.bring_where(&forward);
        run.rest();
    }
    run.bring_where(&sign);
    run.rest();
    run
}

/// Invariant: After the device signs, Finish's Decode it opens the Decode page on the finished transaction.
/// Regression: Finish offered only two Outbox buttons, and nothing on it took the finished transaction apart.
/// Owner: app
#[test]
fn finishs_decode_it_opens_decode_on_the_finished_transaction() {
    let mut run = signed_to_finish();
    run.bring_where(spend_press(|s| {
        matches!(s, F::Own(faraday_spend::Press::DecodeFinished))
    }));
    run.rest();
    let decode = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::Decode,
    ));
    assert_eq!(
        run.page(),
        (decode.scope, decode.n),
        "Decode it opened Decode"
    );
}

/// Invariant: Finish's Remove of the finished transaction takes its file out of the Outbox, kept as the lock keeps it, and the result then offers Make again in its place.
/// Regression: A result put in the Outbox at Finish could not be taken back from Finish.
/// Owner: app
#[test]
fn finishs_remove_takes_the_transaction_back_and_offers_make_again() {
    let mut run = signed_to_finish();
    let remove = spend_press(|s| matches!(s, F::Own(faraday_spend::Press::RemoveTx)));
    run.bring_where(&remove);
    run.rest();
    // Make again stands in Remove's place: brought into view and touched, it would put the
    // file back, so it is only found here.
    let again = spend_press(|s| matches!(s, F::Own(faraday_spend::Press::TxToOutbox)));
    let mut found = run.draws_where(&again);
    for dy in [40, -40] {
        for _ in 0..20 {
            if found {
                break;
            }
            run.input(Input::Wheel {
                at: run.over_the_page(240, 200),
                dx: 0,
                dy,
            });
            run.rest();
            found = run.draws_where(&again);
        }
    }
    assert!(found, "Make again is drawn");
    run.touch(&Press::App(AppPress::More));
    run.touch(&Press::App(AppPress::Lock));
    let sealing = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Power(
                faraday_power::Press::Lock | faraday_power::Press::LockWithoutSealing
            )))
        )
    };
    if run.draws_where(sealing) {
        run.touch_where(sealing);
    }
    let kept = run.fixtures.kept().expect("the lock kept the Outbox");
    assert!(
        !kept
            .outbox
            .iter()
            .any(|(name, _)| name.as_str().ends_with("-final.txn")),
        "the finished transaction left the Outbox"
    );
    assert!(
        kept.outbox
            .iter()
            .any(|(name, _)| name.as_str().ends_with("-signed.psbt")),
        "the signed PSBT stayed"
    );
}

/// Invariant: Finish's Show the raw hex shows the hex of the finished transaction the Outbox holds, and Hide the raw hex puts it away; of the buttons under what waits for the stick, Power off asks first as the results still wait, Sign another opens Files, and Lock, which loses nothing here, locks and keeps the Outbox.
/// Regression: Finish had no raw hex to copy by hand, and ended with no way on.
/// Owner: app
#[test]
fn finish_shows_the_raw_hex_and_ends_with_the_ways_on() {
    use faraday_spend::Press as S;
    let own = |p: S| spend_press(move |s| matches!(s, F::Own(o) if *o == p));
    // A version 2 transaction's first bytes: nothing else on the page starts so.
    let hex = |run: &mut Run| run.page_lines().iter().any(|l| l.starts_with("02000000"));
    let mut run = signed_to_finish();
    assert!(!hex(&mut run), "not shown until asked for");
    run.bring_where(own(S::ToggleHex));
    run.rest();
    assert!(hex(&mut run), "{:?}", run.page_lines());
    run.bring_where(own(S::ToggleHex));
    run.rest();
    assert!(!hex(&mut run), "hidden again");

    let spend = run.page();
    run.bring_where(own(S::PowerOff));
    run.rest();
    let off = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Power(
                faraday_power::Press::PowerOff
            )))
        )
    };
    assert!(run.draws_where(off), "asked first: {:?}", run.texts());
    run.input(Input::Back);
    run.rest();
    assert!(!run.draws_where(off) && run.page() == spend, "put away");

    run.bring_where(own(S::SignAnother));
    run.rest();
    let files =
        faraday_device::anchor(faraday_device::Page::Files(faraday_files_area::Page::Files));
    assert_eq!(run.page(), (files.scope, files.n), "Sign another");
    run.input(Input::Back);
    run.rest();
    assert_eq!(run.page(), spend, "Back from Files");

    assert!(run.fixtures.kept().is_none(), "nothing has locked yet");
    run.bring_where(own(S::Lock));
    run.rest();
    assert!(run.fixtures.kept().is_some(), "locked, the Outbox kept");
}
