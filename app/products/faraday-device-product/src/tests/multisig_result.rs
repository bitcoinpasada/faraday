//! Check a multisig setup's Result, pressed as drawn: a setup the camera reads, Add this wallet
//! through the confirmation sheet's hold, and Open the wallet (`docs/FLOWS.md`, Check a multisig
//! setup).

use faraday_port::event::{Input, Key, TouchPhase};
use faraday_present::FlowPress;
use faraday_seed_checks::Press as Check;
use faraday_strings::EN;

use super::Run;
use super::multisig_setup::{multisig_page, open_the_check};
use crate::{AppPress, Press};

/// The small panel and a wide window that holds the sheet of a wallet of three keys whole.
const SIZES: [(u16, u16, u16); 2] = [(480, 640, 286), (1920, 1080, 160)];

/// A press of the check's flow, as the device sends it.
fn check(p: FlowPress<faraday_seed_checks::Step, Check>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Checks(
        faraday_checks_area::Press::SeedChecks(p),
    )))
}

fn is_check(
    run_press: &Press,
    is: impl Fn(&FlowPress<faraday_seed_checks::Step, Check>) -> bool,
) -> bool {
    matches!(
        run_press,
        Press::App(AppPress::Device(faraday_device::Press::Checks(
            faraday_checks_area::Press::SeedChecks(p),
        ))) if is(p)
    )
}

/// The drawn control whose press `is`, as the screen holds it.
fn drawn_press(run: &Run, is: impl Fn(&Press) -> bool) -> Option<Press> {
    run.runtime
        .hits()
        .iter()
        .find(|h| is(&h.press))
        .map(|h| h.press.clone())
}

/// The check open at `size` with the camera, its Scan touched, and the 2-of-3 test wallet's
/// setup read by the camera: its Result shows.
fn result_at(size: (u16, u16, u16)) -> Run {
    let mut run = Run::start_cameras(size.0, size.1, size.2, &["Camera"]);
    open_the_check(&mut run);
    let scan = drawn_press(&run, |p| {
        is_check(p, |f| matches!(f, FlowPress::Own(Check::Ways(_))))
    })
    .expect("the Setup card's Scan");
    run.touch(&scan);
    run.fixtures
        .camera_code(faraday_testkit::savings_on(faraday_bip::keys::Network::Mainnet).as_bytes());
    run.settle();
    run.rest();
    run.watch_text();
    assert_eq!(run.page(), multisig_page());
    assert!(
        run.texts().iter().any(|t| t.contains("Step 2 of 2")),
        "{size:?}: {:?}",
        run.texts()
    );
    run
}

/// The container's Continue, Add this wallet or Open the wallet, touched as drawn.
fn touch_onward(run: &mut Run) {
    run.touch(&check(FlowPress::continue_hit()));
    run.rest();
    run.watch_text();
}

/// Touches the smallest drawn control of the top layer that sends `press`: the sheet's Cancel
/// button, not the scrim beside the sheet that sends the same.
fn touch_button(run: &mut Run, press: &Press) {
    let top = run.runtime.hits().iter().map(|h| h.layer).max();
    let rect = run
        .runtime
        .hits()
        .iter()
        .filter(|h| Some(h.layer) == top && h.press == *press)
        .map(|h| h.rect)
        .min_by_key(|r| r.w.saturating_mul(r.h))
        .expect("the control is drawn");
    let at = faraday_port::values::Point {
        x: rect.x + rect.w / 2,
        y: rect.y + rect.h / 2,
    };
    for phase in [TouchPhase::Down, TouchPhase::Up] {
        run.input(Input::Touch { at, phase });
    }
}

/// Whether the confirmation sheet stands: its Cancel, and the scrim beside it, are drawn.
fn sheet_up(run: &Run) -> bool {
    let decline = check(FlowPress::Own(Check::Decline));
    run.draws_where(|p| *p == decline)
}

fn shows(run: &Run, want: &str) -> bool {
    run.texts().iter().any(|t| t == want)
}

/// The page turned down by the wheel, as a person turns it, until `want` is drawn; whether it is.
fn scrolled_to(run: &mut Run, want: &str) -> bool {
    for _ in 0..30 {
        if shows(run, want) {
            return true;
        }
        for x in [240, 900] {
            run.input(Input::Wheel {
                at: run.over_the_page(x, 320),
                dx: 0,
                dy: 40,
            });
        }
        run.rest();
        run.watch_text();
    }
    shows(run, want)
}

/// Invariant: On a setup the camera read, the Result's Add this wallet adds nothing until the confirmation sheet's hold; once held the Result reads "Loaded here as" its name and its Continue is Open the wallet, which lands on Wallets. On the small panel and a wide window.
/// Regression: A checked setup could not be loaded from the check, or was loaded without the sheet that shows its keys, or Open the wallet opened nothing.
/// Owner: app
#[test]
fn add_this_wallet_adds_it_at_the_hold_and_open_the_wallet_lands_on_it() {
    for size in SIZES {
        let mut run = result_at(size);
        // The Result is longer with each key's mark and tick: Add this wallet, the card's foot,
        // comes into view by turning the page on a window of this height.
        assert!(
            scrolled_to(&mut run, EN.mscheck_add),
            "{size:?}: {:?}",
            run.texts()
        );
        touch_onward(&mut run);
        assert!(
            sheet_up(&run),
            "{size:?}: the sheet is up: {:?}",
            run.texts()
        );
        assert!(
            !shows(&run, EN.made_wallet_open),
            "{size:?}: nothing added yet"
        );
        run.hold(&check(FlowPress::Own(Check::Confirm)));
        run.rest();
        run.watch_text();
        assert!(!sheet_up(&run), "{size:?}: the sheet is gone");
        assert!(
            scrolled_to(&mut run, EN.made_wallet_open),
            "{size:?}: {:?}",
            run.texts()
        );
        run.scroll_to(&check(FlowPress::Own(Check::Done)));
        run.watch_text();
        assert!(
            run.texts().iter().any(|t| t.starts_with("Loaded here as")),
            "{size:?}: {:?}",
            run.texts()
        );
        touch_onward(&mut run);
        assert_ne!(run.page(), multisig_page(), "{size:?}: the check is left");
        let wallets = faraday_device::anchor(faraday_device::Page::Wallets(
            faraday_wallets_area::Page::Wallets,
        ));
        assert_eq!(run.page(), (wallets.scope, wallets.n), "{size:?}");
    }
}

/// Invariant: The confirmation sheet's Cancel, touched or by Escape, puts it away and leaves the Result as it was, with Add this wallet and nothing added.
/// Regression: Cancel on the sheet added the wallet, or left the check with no Result.
/// Owner: app
#[test]
fn decline_on_the_sheet_leaves_the_result_with_nothing_added() {
    for size in SIZES {
        for way in [None, Some(Key::Escape)] {
            let mut run = result_at(size);
            touch_onward(&mut run);
            assert!(sheet_up(&run), "{size:?}");
            match way {
                None => touch_button(&mut run, &check(FlowPress::Own(Check::Decline))),
                Some(k) => run.input(Input::Key(k)),
            }
            run.rest();
            run.watch_text();
            assert!(!sheet_up(&run), "{size:?} {way:?}");
            assert_eq!(run.page(), multisig_page(), "{size:?} {way:?}");
            assert!(
                scrolled_to(&mut run, EN.mscheck_add),
                "{size:?} {way:?}: {:?}",
                run.texts()
            );
        }
    }
}
