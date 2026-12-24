//! What a lock tells the person, run whole: the Lock sheet asks first for a vault's unsaved
//! changes, the Locked sheet of the next process says what the lock lost, and the idle power-off
//! waits while a step flow is on screen (05 §1.1, the idle power-off; §7.4, the Locked sheet's carry).
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

use std::path::Path;

use faraday_fixture_adapters::Fixtures;
use faraday_port::event::{Input, Key};
use faraday_port::storage::{Carry, Files};
use faraday_strings::EN;

use super::{Run, create_flow, has, in_make_a_wallet, press_cancel, with_a_vault_change};
use crate::{AppPress, Press};

/// One minute of the clock, in milliseconds.
const MINUTE: u64 = 60_000;

/// The ⋮ menu's Lock, which opens the Lock sheet: on the small panel the menu has it off Home,
/// so from Home the Vaults place is opened first.
pub(super) fn press_lock(run: &mut Run) {
    let vaults = Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    )));
    // Home's rows are one column: Vaults may stand below the fold, where a person scrolls to it.
    if run.page().0 == "home.Home" {
        run.scroll_to(&vaults);
    }
    if has(run, &vaults) {
        run.touch(&vaults);
    }
    run.touch(&Press::App(AppPress::More));
    run.rest();
    run.touch(&Press::App(AppPress::Lock));
    run.rest();
}

/// The next process, started from what the last one's lock kept, on the small panel, with the
/// ink record on.
pub(super) fn after_the_lock(run: &Run) -> Run {
    after_the_lock_with(run, None)
}

/// [`after_the_lock`], the next process given `random` as its randomness where it is some.
pub(super) fn after_the_lock_with(run: &Run, random: Option<[u8; 32]>) -> Run {
    after_the_lock_at(run, random, (480, 640, 286))
}

/// [`after_the_lock_with`] on a display of `(width, height, dpi)`.
pub(super) fn after_the_lock_at(run: &Run, random: Option<[u8; 32]>, size: (u16, u16, u16)) -> Run {
    let kept = run.fixtures.kept().expect("the lock kept the carry");
    let again = |files: &Files| -> Files {
        files
            .iter()
            .map(|(name, bytes)| {
                (
                    name.clone(),
                    faraday_port::bytes::Bytes::new(bytes.expose().clone()),
                )
            })
            .collect()
    };
    let carry = Carry {
        inbox: again(&kept.inbox),
        outbox: again(&kept.outbox),
        kept: again(&kept.kept),
    };
    started_at(carry, random, size)
}

/// A process started from `carry` on a display of `(width, height, dpi)`, given `random` as its
/// randomness where it is some, with the ink record on.
pub(super) fn started_at(
    carry: Carry,
    random: Option<[u8; 32]>,
    (width, height, dpi): (u16, u16, u16),
) -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(width, height, dpi);
    if let Some(random) = random {
        fixtures.randomness(random);
    }
    fixtures.carrying(carry);
    let mut next = Run::start_with(fixtures, width, height);
    next.watch_text();
    next
}

/// Lets `minutes` pass without input, a second first so the idle count has begun.
pub(super) fn idle_for(run: &mut Run, minutes: u64) {
    run.fixtures.advance(1_000);
    run.settle();
    run.fixtures.advance(minutes * MINUTE);
    run.settle();
}

/// Invariant: With an open vault holding a change no seal has written, the ⋮ menu's Lock asks first: the Lock sheet comes up naming the vault's changes and nothing locks, and Back, Escape or Cancel puts the sheet away with nothing locked.
/// Regression: Lock went ahead at the press, or the sheet said nothing of the vault, so a change the seals could not write was lost unannounced.
/// Owner: app
/// Holds: main `idle.rs:228` (`lock_ask`).
#[test]
fn lock_asks_first_for_a_vaults_unsaved_change() {
    let mut run = with_a_vault_change();
    for leave in [Input::Back, Input::Key(Key::Escape)] {
        press_lock(&mut run);
        assert_eq!(run.sheets(), 1, "the Lock sheet asks");
        let drawn = run.texts().join(" ");
        assert!(
            drawn.contains(EN.vaults_changes_not_sealed)
                && drawn.contains(EN.waiting_for_randomness),
            "the sheet names the vault's changes: {drawn}"
        );
        assert!(run.fixtures.kept().is_none(), "nothing locked");
        run.input(leave);
        assert_eq!(run.sheets(), 0, "{leave:?} puts the sheet away");
        assert!(run.fixtures.kept().is_none(), "nothing locked");
    }
    press_lock(&mut run);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Away,
    ))));
    assert_eq!(run.sheets(), 0, "Cancel puts the sheet away");
    assert!(run.fixtures.kept().is_none(), "nothing locked");
}

/// Invariant: An idle lock over a vault's change with no randomness to seal it loses the change, and the next process's Locked sheet says so.
/// Regression: The Locked sheet said nothing after a lock that lost a vault's changes, so the person believed them saved (main 2b550d917).
/// Owner: app
/// Holds: main `vaults().unsaved` on the Locked sheet.
#[test]
fn the_locked_sheet_says_an_idle_lock_lost_a_vaults_changes() {
    let mut run = with_a_vault_change();
    idle_for(&mut run, 31);
    assert!(run.fixtures.kept().is_some(), "the idle lock went ahead");
    let next = after_the_lock(&run);
    let drawn = next.texts().join(" ");
    assert!(
        drawn.contains(EN.locked_changes_no_seed),
        "the Locked sheet names the loss: {drawn}"
    );
}

/// Invariant: The idle power-off waits while a step flow is on screen with nothing held: the idle time passes with the flow up and the device on; once the flow is left, by Back or by Cancel, the device powers off after the idle time.
/// Regression: The device powered off under an open flow, so a person reading a step at length lost it to the power-off.
/// Owner: app
/// Holds: main `state.rs:2661` and `stick/settings.rs:419` (`flow_screen`).
#[test]
fn the_idle_power_off_waits_while_a_flow_is_on_screen() {
    let make = Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    )));
    let back = create_flow(faraday_present::FlowPress::Back);
    let cancel = create_flow(faraday_present::FlowPress::Cancel);
    let sure = create_flow(faraday_present::FlowPress::CancelSure);
    let leaves: [&dyn Fn(&mut Run); 2] = [&|run| run.touch(&back), &|run| {
        press_cancel(run, |p| *p == cancel);
        if has(run, &sure) {
            run.touch(&sure);
        }
    }];
    for leave in leaves {
        let mut run = Run::start();
        run.touch(&make);
        assert!(in_make_a_wallet(&mut run));
        idle_for(&mut run, 61);
        assert!(!run.fixtures.ended(), "the device stays on under the flow");
        assert!(run.fixtures.kept().is_none(), "nothing held: no lock");
        assert!(in_make_a_wallet(&mut run), "the flow stays");

        leave(&mut run);
        assert!(!in_make_a_wallet(&mut run));
        idle_for(&mut run, 61);
        assert!(run.fixtures.ended(), "the device powers off off the flow");
    }
}
