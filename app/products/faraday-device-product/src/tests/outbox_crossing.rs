//! What crosses a lock in the Outbox: a secret only where the person held the button for it. A
//! child password (a secret of no format the Outbox reads) goes out only by the Secret out sheet's
//! hold; a tap on the hold writes nothing; the one held is in what the lock keeps, marked held.

use faraday_bip85::Press as P;
use faraday_present::FlowPress;
use faraday_present::Pressed as _;

use super::{KeysPress, ORDINARY, Run, at_child_value, keys_press, open_keys_page, with_typed};
use crate::{AppPress, Press};

/// A press of Child keys' own whose press `is`.
fn own(is: impl Fn(&P) -> bool) -> impl Fn(&Press) -> bool {
    keys_press(move |k| matches!(k, KeysPress::Bip85(FlowPress::Own(p)) if is(p)))
}

/// The Secret out sheet's press of this name: the sheet is the device composite's.
fn sheet_press(run: &Run, name: &str) -> Press {
    run.runtime
        .hits()
        .iter()
        .find(|h| {
            matches!(
                &h.press,
                Press::App(AppPress::Device(faraday_device::Press::Secrets(p)))
                    if format!("{p:?}") == name
            )
        })
        .map(|h| h.press.clone())
        .unwrap_or_else(|| {
            let drawn: Vec<_> = run.runtime.hits().iter().map(|h| h.press.kind()).collect();
            panic!("{name} is not drawn: {drawn:?}")
        })
}

/// A Base64 child password on the Value card on the Pi's panel, its Secret out sheet up at the hold.
fn at_the_hold() -> Run {
    let mut run = with_typed(ORDINARY);
    open_keys_page(&mut run, faraday_kernel::Tool::Bip85);
    at_child_value(&mut run, 4);
    run.touch_where(own(|p| *p == P::File));
    run.rest();
    let unprotected = sheet_press(&run, "Unprotected");
    run.touch(&unprotected);
    run.rest();
    run
}

/// The lock pressed from the bar's menu on the Pi's panel, its sealing question answered: the
/// names of the Outbox's files it keeps, and whether the held mark is kept beside them.
fn locked(run: &mut Run) -> (Vec<String>, bool) {
    run.touch(&Press::App(AppPress::More));
    run.rest();
    run.touch(&Press::App(AppPress::Lock));
    run.rest();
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
        run.rest();
    }
    let kept = run.fixtures.kept().expect("the lock kept the carry");
    let names = kept
        .outbox
        .iter()
        .map(|(n, _)| n.as_str().to_owned())
        .collect();
    let marked = kept
        .kept
        .iter()
        .any(|(n, _)| n.as_str() == "session.secret-out");
    (names, marked)
}

/// Invariant: A child password goes to the Outbox only by the hold held to its end; a tap on the hold writes nothing, and the password held for is in what a lock keeps for the stick, with the held mark beside the Outbox.
/// Regression: The Outbox let in any file that did not read as a known secret, so a password or a secret of a format Faraday does not read crossed a lock with no hold.
/// Owner: app
#[test]
fn a_password_crosses_a_lock_only_when_the_person_held_for_it() {
    let mut run = at_the_hold();
    let hold = sheet_press(&run, "Hold");
    run.touch(&hold);
    run.rest();
    assert!(
        run.draws_where(|p| *p == hold),
        "a tap leaves the hold asking"
    );
    run.hold(&hold);
    run.rest();
    let (names, marked) = locked(&mut run);
    assert_eq!(
        names,
        ["password.txt"],
        "the held password crosses the lock"
    );
    assert!(marked, "it crosses marked as held");
}
