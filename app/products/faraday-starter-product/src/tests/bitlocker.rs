//! BitLocker on the Start page (`docs/STARTER.md` §6, F49): suspended and resumed by a press, and
//! its recovery key printed on the sheet, so a start from the stick does not lock the person out.

use faraday_port::Text;
use faraday_port::event::Key;
use faraday_port::system::{BitLocker, BitLockerStep, Os, Protection, Reason, RecoveryKey};
use faraday_starter_start::Press as Start;
use faraday_strings::EN;
use faraday_text::secret::SecretText;

use super::Run;
use super::guides::says;
use super::let_through::{open_start, ready_to_restart, start};

pub(super) fn drive(protection: Protection, starts_left: Option<u32>) -> BitLocker {
    BitLocker {
        drive: Text::of("C:"),
        protection,
        starts_left,
    }
}

fn key() -> RecoveryKey {
    RecoveryKey {
        drive: Text::of("C:"),
        id: Text::of("11111111-2222-3333-4444-555555555555"),
        key: SecretText::of("111111-222222-333333-444444-555555-666666-777777-888888"),
    }
}

/// A Windows computer with BitLocker on, on its Start page, keeping the text the page draws.
#[expect(
    clippy::disallowed_methods,
    reason = "the tests read the text the page drew"
)]
fn protected() -> Run {
    // Tall, so the whole page is on the screen.
    let mut run = Run::start_at(1280, 2800, 160);
    run.runtime.record_ink(true);
    run.fixtures.bitlocker_is(drive(Protection::On, None));
    ready_to_restart(&mut run, Os::Windows);
    open_start(&mut run);
    run
}

/// Whether the restart asks for a hold: the page's first step opens the sheet, a tap on its
/// Restart leaves the sheet up, and Cancel puts it away.
fn restart_is_a_hold(run: &mut Run) -> bool {
    let before = run.restarts.len();
    run.touch_where(start(Start::RestartFirmware));
    run.touch_where(start(Start::RestartNow));
    let held = run.on_screen_where(start(Start::RestartNow));
    if held {
        assert_eq!(run.restarts.len(), before, "a tap restarted");
        run.touch_where(start(Start::CancelRestart));
    } else {
        assert_eq!(run.restarts[before..], ["firmware"]);
    }
    held
}

/// Invariant: With BitLocker on, the Start page suspends it by a press that waits for the elevation prompt; suspended, it offers Resume in its place and the restart asks for no hold; resumed, Suspend is back and the restart is held again.
/// Regression: The Starter had no way to suspend BitLocker, so a start from the stick could lock the person out of Windows; and a drive it had suspended still read as protected (main 5d818fb5b)
/// Owner: app
#[test]
fn bitlocker_is_suspended_and_resumed_from_the_start_page() {
    let mut run = protected();
    assert!(!run.on_screen_where(start(Start::Resume)));
    assert!(restart_is_a_hold(&mut run));
    run.touch_where(start(Start::Suspend));
    assert_eq!(
        run.fixtures.bitlocker_step_asked(),
        Some(BitLockerStep::Suspend)
    );
    run.fixtures
        .bitlocker_step_ends(Ok(()), drive(Protection::Suspended, Some(3)));
    run.settle();
    assert!(!run.on_screen_where(start(Start::Suspend)));
    // The page opened again reads the drive without the count: the one the step read stands.
    run.key(Key::Escape);
    open_start(&mut run);
    assert!(says(
        &mut run,
        "Suspended · turns back on by itself after Windows starts 3 times"
    ));
    run.touch_where(start(Start::Resume));
    run.fixtures
        .bitlocker_step_ends(Ok(()), drive(Protection::On, None));
    run.settle();
    assert!(run.on_screen_where(start(Start::Suspend)));
    assert!(restart_is_a_hold(&mut run));
    // A step that is declined changes nothing, and can be asked again.
    run.touch_where(start(Start::Suspend));
    run.fixtures
        .bitlocker_step_ends(Err(Reason::Declined), drive(Protection::On, None));
    run.settle();
    assert!(restart_is_a_hold(&mut run));
    run.touch_where(start(Start::Suspend));
    run.fixtures
        .bitlocker_step_ends(Ok(()), drive(Protection::Suspended, Some(3)));
    run.settle();
    assert!(!restart_is_a_hold(&mut run));
}

/// Invariant: The recovery key is read and printed only where the person turned it on, on a sheet told to hold a secret, and then the restart asks for no hold; an empty list, a refused prompt or the page left before the key came prints nothing and the restart stays held.
/// Regression: An empty list of recovery keys did not say there was none, so a sheet without a key could pass for one with it (main 153b7b72c)
/// Owner: app
#[test]
fn the_recovery_key_is_printed_only_where_it_is_asked_for_and_read() {
    let mut run = protected();
    run.touch_where(start(Start::Print));
    assert!(!run.fixtures.recovery_key_asked());
    assert_eq!(run.fixtures.printed().len(), 1);
    assert!(!run.fixtures.printed()[0].1);
    run.touch_where(start(Start::IncludeKey));
    for (nothing, why) in [
        (Err(Reason::Declined), EN.starter_why_declined),
        (Ok(Vec::new()), EN.starter_why_no_recovery_key),
    ] {
        run.touch_where(start(Start::Print));
        assert!(run.fixtures.recovery_key_asked());
        run.fixtures.recovery_key_read(nothing);
        run.settle();
        assert_eq!(run.fixtures.printed().len(), 1);
        assert!(says(&mut run, why), "{why}");
    }
    // Left before the key came: the sheet is not made over another page.
    run.touch_where(start(Start::Print));
    run.key(Key::Escape);
    run.fixtures.recovery_key_read(Ok(vec![key()]));
    run.settle();
    assert_eq!(run.fixtures.printed().len(), 1);
    open_start(&mut run);
    assert!(restart_is_a_hold(&mut run));
    run.touch_where(start(Start::Print));
    run.fixtures.recovery_key_read(Ok(vec![key()]));
    run.settle();
    assert_eq!(run.fixtures.printed().len(), 2);
    assert!(run.fixtures.printed()[1].1, "the sheet holds the key");
    assert!(!restart_is_a_hold(&mut run));
}
