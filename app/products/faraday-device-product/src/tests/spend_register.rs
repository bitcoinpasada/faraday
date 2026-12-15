//! Spend's register sheet run by touch (`docs/SPEND-FROM-BACKUP.md` §8; `docs/WALLETS.md` §3.5):
//! a PSBT of a multisig the device holds a key of, with every cosigner's key in it, offers
//! Register this wallet on Review; the sheet is the wallet confirmation sheet, a key ticked there
//! is the wallet's key check, read by the wallet's card and by Review, and Cancel and Escape put
//! the sheet away with nothing registered.

use faraday_present::FlowPress as F;
use faraday_spend::Press as S;
use faraday_strings::EN;

use super::decode_ways::with_inbox_bytes;
use super::*;

/// The small panel with a PSBT of the 2-of-3 over `ORDINARY`'s key and two other keys in the
/// Inbox, `ORDINARY` typed in on Add key, and the file's Sign offer touched on Files: Spend open.
fn spend_of_the_shared_wallet() -> Run {
    let psbt =
        faraday_testkit::registrable_with(ORDINARY).expect("a PSBT with its cosigners' keys");
    let run = with_inbox_bytes((480, 640, 286), &[("shared-unsigned.psbt", psbt)]);
    let mut run = key_typed_on(run, ORDINARY);
    run.watch_text();
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Files),
    ))));
    run.touch_where(files_press(|f| {
        matches!(f, faraday_files_area::FilesPress::Menu(_))
    }));
    run.touch_where(files_press(|f| {
        matches!(
            f,
            faraday_files_area::FilesPress::Offer(faraday_files_area::Offer::Sign(_))
        )
    }));
    for _ in 0..5 {
        run.rest();
    }
    let spend = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::Spend,
    ));
    assert_eq!(run.page(), (spend.scope, spend.n), "Sign opened Spend");
    run
}

/// Spend's own press `p`, as the device routes it.
fn own(p: S) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Signing(
        faraday_signing_area::Press::Spend(F::Own(p)),
    )))
}

/// Register this wallet brought into view on Review and touched: the sheet stands.
fn register_opened(run: &mut Run) {
    run.bring_where(spend_press(|s| matches!(s, F::Own(S::RegisterOpen))));
    run.rest();
    assert!(
        run.draws_where(|p| *p == own(S::RegisterCancel)),
        "the register sheet stands with its Cancel"
    );
}

/// Every line drawn as the wheel takes what stands from its top to its foot.
fn scrolled_through(run: &mut Run) -> Vec<String> {
    let mut shown = Vec::new();
    for dy in [-40, 40] {
        for _ in 0..30 {
            shown.extend(run.texts());
            run.input(Input::Wheel {
                at: run.over_the_page(240, 200),
                dx: 0,
                dy,
            });
            for _ in 0..4 {
                run.fixtures.advance(100);
                run.settle();
            }
        }
    }
    shown.extend(run.texts());
    shown
}

/// Invariant: On a PSBT of a multisig that holds the loaded key, Review's Register this wallet opens the register sheet; a key ticked on it and the sheet's hold held to its end register the wallet, the sheet goes, Review's key block reads that key Checked by you, and the wallet's card on Wallets reads it Checked by you too.
/// Regression: A key the person ticked on the register sheet read Not checked on Review, which read only a key's own tick and none of the wallet's (the ticks lived in the Wallets feature alone).
/// Owner: app
#[test]
fn a_key_ticked_on_the_register_sheet_reads_checked_on_review_and_on_the_wallet() {
    let mut run = spend_of_the_shared_wallet();
    register_opened(&mut run);
    // Only a key nothing loaded vouches for takes a tick: the loaded key's own row takes none.
    let ticks: Vec<u8> = run
        .runtime
        .hits()
        .iter()
        .filter_map(|h| match &h.press {
            Press::App(AppPress::Device(faraday_device::Press::Signing(
                faraday_signing_area::Press::Spend(F::Own(S::RegisterTick(i))),
            ))) => Some(*i),
            _ => None,
        })
        .collect();
    let Some(&first) = ticks.first() else {
        panic!("a key the sheet offers to tick");
    };
    run.touch(&own(S::RegisterTick(first)));
    run.rest();
    assert!(
        run.texts().iter().any(|t| t == EN.keycheck_checked),
        "the ticked key reads Checked by you on the sheet: {:?}",
        run.texts()
    );
    run.hold(&own(S::RegisterHold));
    for _ in 0..5 {
        run.rest();
    }
    assert!(
        !run.draws_where(|p| *p == own(S::RegisterCancel)),
        "the sheet went once the wallet was registered"
    );
    let review = scrolled_through(&mut run);
    assert!(
        review.iter().any(|t| t == EN.keycheck_checked),
        "Review reads the key ticked on the sheet as Checked by you: {review:?}"
    );
    // The wallet's own card reads the same tick.
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Wallets),
    ))));
    run.rest();
    run.touch_where(|p| {
        matches!(
            session_press(p),
            Some(faraday_present::SessionPress::Wallet(_))
        ) || matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Wallets(faraday_wallets::Press::Open(_))
            )))
        )
    });
    run.rest();
    let card = scrolled_through(&mut run);
    assert!(
        card.iter().any(|t| t == EN.keycheck_checked),
        "the wallet's card reads the key Checked by you: {card:?}"
    );
}

/// Invariant: The register sheet goes on Cancel and on Escape (the device's Back key), typing in its name or not, each time with nothing registered: Spend stands with Register this wallet offered again. The sheet is modal: the bar's Back under it takes no touch.
/// Regression: A way out of the sheet left it standing over Review, or registered the wallet, or left Spend.
/// Owner: app
#[test]
fn cancel_escape_and_back_put_the_register_sheet_away_with_nothing_registered() {
    let mut run = spend_of_the_shared_wallet();
    let spend = run.page();
    for way in ["Cancel", "Escape", "Escape while typing"] {
        register_opened(&mut run);
        assert!(
            !run.draws_where(spend_press(|s| matches!(s, F::Back))),
            "the sheet is modal: Back under it takes no touch"
        );
        match way {
            "Cancel" => run.touch(&own(S::RegisterCancel)),
            "Escape" => key(&mut run, faraday_port::event::Key::Escape),
            _ => {
                run.touch(&own(S::RegisterField));
                run.rest();
                key(&mut run, faraday_port::event::Key::Escape);
            }
        }
        run.rest();
        assert!(
            !run.draws_where(|p| *p == own(S::RegisterCancel)),
            "{way}: the sheet went"
        );
        assert_eq!(run.page(), spend, "{way}: Spend stands");
    }
    // Nothing was registered: Review offers the sheet again.
    register_opened(&mut run);
    run.touch(&own(S::RegisterCancel));
}

/// Invariant: Once the wallet is registered with no key ticked, a touch on a key of Review's key block that nothing loaded vouches for ticks it on the wallet, so Review reads it Checked by you, and a second touch unticks it, so Review reads no key Checked by you.
/// Regression: Review's key block took no touch (`main` ticked a key there, `KeyBlockOf::Wallet`), so a key compared while signing could only be ticked by leaving Spend for the wallet's card.
/// Owner: app
#[test]
fn a_key_ticked_on_review_is_the_wallets_tick_and_a_second_touch_unticks_it() {
    let mut run = spend_of_the_shared_wallet();
    register_opened(&mut run);
    run.hold(&own(S::RegisterHold));
    for _ in 0..5 {
        run.rest();
    }
    let tick = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Signing(
                faraday_signing_area::Press::Spend(F::Own(S::ReviewTick(_))),
            )))
        )
    };
    assert!(
        !scrolled_through(&mut run)
            .iter()
            .any(|t| t == EN.keycheck_checked),
        "no key is ticked yet"
    );
    run.bring_where(tick);
    run.rest();
    assert!(
        scrolled_through(&mut run)
            .iter()
            .any(|t| t == EN.keycheck_checked),
        "the key touched on Review reads Checked by you"
    );
    run.bring_where(tick);
    run.rest();
    assert!(
        !scrolled_through(&mut run)
            .iter()
            .any(|t| t == EN.keycheck_checked),
        "a second touch unticks it"
    );
}
