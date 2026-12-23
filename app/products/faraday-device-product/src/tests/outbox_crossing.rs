//! What crosses a lock in the Outbox: a secret only where the person held the button for it. A
//! child password (a secret of no format the Outbox reads) goes out only by the Secret out sheet's
//! hold; a tap on the hold writes nothing; the one held is in what the lock keeps, marked held. A
//! vault key's words go out the same way, by Save to a stick's hold.

use faraday_bip85::Press as P;
use faraday_present::FlowPress;
use faraday_present::Pressed as _;

use faraday_vault_contents::Press as Contents;

use super::{
    KeysPress, ORDINARY, Run, at_child_value, contents, keys_press, open_keys_page, open_the_vault,
    with_the_vault, with_typed,
};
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
pub(super) fn locked(run: &mut Run) -> (Vec<String>, bool) {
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

/// The test vault on the Pi's panel, unlocked by its passphrase, its Load sheet declined, and the
/// page of its key record up.
fn at_the_vaults_key() -> Run {
    let mut run = with_the_vault((480, 640, 286));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    run.rest();
    open_the_vault(&mut run);
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.rest();
    if run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    }
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::Kind(0))));
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
    run
}

/// Invariant: A vault key's words and SeedQR go to the Outbox by Save to a stick only when its hold is held to its end, the hold passed down through the Vaults area to the vault's page; a tap on the hold writes nothing, and both files held for are in what a lock keeps, marked held.
/// Regression: The Vaults area rebuilt its pages' context without the person's hold, so Save to a stick of a seed (and Make a key file, and Create with a drawn key file) did nothing when held.
/// Owner: app
#[test]
fn a_vault_keys_words_cross_a_lock_only_when_the_person_held_for_them() {
    let mut run = at_the_vaults_key();
    run.touch_where(contents(|c| matches!(c, Contents::SaveToStick)));
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::SaveGo)));
    run.rest();
    let is_hold = contents(|c| matches!(c, Contents::SaveHold));
    let hold = run
        .runtime
        .hits()
        .iter()
        .find(|h| is_hold(&h.press))
        .map(|h| h.press.clone())
        .expect("Save asks the hold");
    run.touch(&hold);
    run.rest();
    assert!(
        run.draws_where(|p| *p == hold),
        "a tap leaves the hold asking"
    );
    run.hold(&hold);
    run.rest();
    assert!(
        !run.draws_where(|p| *p == hold),
        "the hold wrote and closed"
    );
    let (mut names, marked) = locked(&mut run);
    names.sort();
    assert_eq!(
        names,
        ["seed-1.txt", "seedqr-1.png", "test.kdbx"],
        "the words held for cross the lock beside the vault it came in with"
    );
    assert!(marked, "they cross marked as held");
}

/// The code sheet's press `is`, of Scan's sheet over any page.
fn on_the_sheet(is: impl Fn(&faraday_scan::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::App(AppPress::Device(faraday_device::Press::Scan(s))) if is(s))
}

/// Saves the picture of the code on the sheet and puts the sheet away.
pub(super) fn save_the_picture(run: &mut Run) {
    run.touch_where(on_the_sheet(|s| *s == faraday_scan::Press::QrPng));
    run.rest();
    run.touch_where(on_the_sheet(|s| *s == faraday_scan::Press::QrDone));
    run.rest();
}

/// Invariant: The pictures of public codes Faraday offers to save (a silent payments address, its record, a Lightning node id) go to the Outbox with no hold, their codes read back from the PNG as public, and cross a lock unmarked.
/// Regression: Admitting a picture only when its decoded codes read as public could refuse Faraday's own public pictures, so Save picture wrote nothing.
/// Owner: app
#[test]
fn faradays_public_code_pictures_go_out_with_no_hold() {
    let mut run = super::silent::at_the_address();
    run.touch_where(|p| *p == super::silent::own(faraday_silent::Press::Code));
    run.rest();
    save_the_picture(&mut run);
    let record = super::silent::own(faraday_silent::Press::RecordCode);
    run.scroll_to(&record);
    run.touch_where(|p| *p == record);
    run.rest();
    save_the_picture(&mut run);
    let (names, marked) = locked(&mut run);
    assert_eq!(
        names.iter().filter(|n| n.ends_with(".png")).count(),
        2,
        "the address's and the record's pictures wait for the stick: {names:?}"
    );
    assert!(!marked, "neither is held");

    let mut run = super::with_the_key_loaded();
    run.open_tool(faraday_kernel::Tool::LightningNode);
    run.touch_where(super::lightning_out::lightning(|l| {
        matches!(
            l,
            faraday_lightning::LightningPress::Pick(faraday_lightning::NodeSource::Key(_))
        )
    }));
    run.rest();
    run.touch_where(super::lightning_out::lightning(|l| {
        matches!(l, faraday_lightning::LightningPress::Code)
    }));
    run.rest();
    save_the_picture(&mut run);
    let (names, _) = locked(&mut run);
    assert_eq!(
        names.iter().filter(|n| n.ends_with(".png")).count(),
        1,
        "the node id's picture waits for the stick: {names:?}"
    );
}
