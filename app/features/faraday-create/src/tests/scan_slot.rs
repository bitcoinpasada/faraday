//! Scan its xpub, on one slot of a multisig: the scan and its answer are that slot's, beside an
//! open vault's key loading for a slot (`main`'s `Ask::Xpub(n)`). Every press is one the card or
//! Your choices draws.

use super::run::{Run, card, send};
use super::vault_key::{about, on_keys, shelf, vault_pressed};
use super::*;
use crate::draft::Source;
use faraday_kernel::ScanFor;
use faraday_strings::EN;

/// A row of Your choices pressed: the slot's question opens again.
pub(super) fn change(f: &mut Run, tv: &TestView, ses: &Session, slot: u8) {
    let c = cx(tv, ses);
    let drawn = faraday_app_test::with_show(|show| {
        f.inner()
            .rows_under(Step::Keys, &c.view, show)
            .into_iter()
            .any(|row| row.press == Some(Press::SlotPick(slot)))
    });
    assert!(drawn, "Your choices draws the slot's row");
    let _ = send(f, &c, FlowPress::Own(Press::SlotPick(slot)));
}

/// Scan its xpub pressed on `slot`, which the card draws: the scan it asks for.
fn scan_pressed(f: &mut Run, tv: &TestView, ses: &Session, slot: u8) -> ScanFor {
    let fx = card(f, tv, ses, Press::Scan(slot));
    match fx.outs.as_slice() {
        [Out::Scan(scan)] => *scan,
        _ => panic!("the press asks for a scan and nothing else"),
    }
}

/// The scan's answer `text` for `slot`, up to the network the session is asked to follow.
fn scan_answers(f: &mut Run, c: &Ctx<'_>, slot: u8, text: &Text) -> Fx {
    let own = FlowMsg::Own(Own::Offered(slot, text.clone()));
    let fx = seen(faraday_kernel::route::<MakeWallet>(f, own, c));
    assert!(fx.refused.is_empty(), "the answer is taken");
    fx
}

/// The session's `Same` to the follow `fx` asks.
fn followed(f: &mut Run, c: &Ctx<'_>, fx: &mut Fx) {
    let same = session_done(Done::Follow(Ok(Followed::Same)));
    let _ = super::run::reply(f, c, fx, same);
}

/// The vault key's load answered with the key.
pub(super) fn loaded(
    f: &mut Run,
    c: &Ctx<'_>,
    answer: faraday_kernel::ChangeReply<FlowMsg<Step, Own>>,
) {
    let (msg, _) = answer(session_done(Done::LoadVaultKey(Ok(about()))));
    let _ = seen(faraday_kernel::route::<MakeWallet>(f, msg, c));
}

/// What the Keys step says it could not do.
pub(super) fn said(f: &Run, tv: &TestView, ses: &Session) -> Option<String> {
    let c = cx(tv, ses);
    faraday_app_test::with_show(|show| {
        f.inner().failure(&c.view, show).map(|line| match line {
            faraday_kernel::Line::Fixed(t) => t.to_string(),
            faraday_kernel::Line::Filled(t) => t.as_str().to_string(),
        })
    })
}

/// Invariant: A scan asked on Key 2 asks for Key 2's xpub and its key fills Key 2, while Key 1 waits for a cosigner too and an open vault's key is loading for Key 3; each fills its own slot whichever answers first.
/// Regression: The scan named no slot: its key went to the first slot left for later, so once the vault's key had answered, a cosigner's key landed in a slot the person did not press.
/// Owner: app
#[test]
fn a_scans_key_fills_the_slot_pressed_beside_a_vault_keys_load() {
    let other = Session::of(&[2]);
    let text = other.text(0, NewKind::Multi, 0);
    let tv = view().with_vaults(Box::new(shelf()));
    let ses = Session::of(&[0]);
    let c = cx(&tv, &ses);
    for vault_first in [true, false] {
        let mut f = on_keys(&tv, &ses);
        for slot in 0..3 {
            let _ = card(&mut f, &tv, &ses, Press::SlotLater(slot));
        }
        change(&mut f, &tv, &ses, 2);
        let mut fx = card(&mut f, &tv, &ses, Press::SlotVault(2, about()));
        let (_, vault) = changed(fx.changes.remove(0));
        change(&mut f, &tv, &ses, 1);
        assert_eq!(scan_pressed(&mut f, &tv, &ses, 1), ScanFor::SlotKey(2));
        if vault_first {
            loaded(&mut f, &c, vault);
            let mut fx = scan_answers(&mut f, &c, 1, &text);
            followed(&mut f, &c, &mut fx);
        } else {
            let mut fx = scan_answers(&mut f, &c, 1, &text);
            followed(&mut f, &c, &mut fx);
            loaded(&mut f, &c, vault);
        }
        assert_eq!(
            f.inner().draft.slots,
            [
                Source::Later,
                Source::Cosigner(text.clone()),
                Source::Here(about())
            ],
            "vault first: {vault_first}"
        );
        assert_eq!(said(&f, &tv, &ses), None);
    }
}

/// Invariant: Where an open vault's key loads for the same slot a scan was asked for, the first to answer fills it: the vault's key stays when the scan's key comes after it, also between the scan's answer and the session's, and the step says the scanned key is not in that slot; the scanned key stays when the load ends after it.
/// Regression: The session's answer put the scanned key in its slot without looking at what the slot held by then, so the key on screen was replaced unseen.
/// Owner: app
#[test]
fn a_key_that_comes_second_replaces_nothing_and_the_step_says_so() {
    let other = Session::of(&[2]);
    let text = other.text(0, NewKind::Multi, 0);
    let tv = view().with_vaults(Box::new(shelf()));
    let ses = Session::of(&[0]);
    let c = cx(&tv, &ses);
    let held = Text::fill(EN.create_scan_slot_filled, &["1"]);
    let begun = || {
        let mut f = on_keys(&tv, &ses);
        let vault = vault_pressed(&mut f, &tv, &ses);
        assert_eq!(scan_pressed(&mut f, &tv, &ses, 0), ScanFor::SlotKey(1));
        (f, vault)
    };

    let (mut f, vault) = begun();
    loaded(&mut f, &c, vault);
    let fx = scan_answers(&mut f, &c, 0, &text);
    assert!(fx.changes.is_empty(), "no network is followed for it");
    assert_eq!(f.inner().draft.slots[0], Source::Here(about()));
    assert_eq!(said(&f, &tv, &ses).as_deref(), Some(held.as_str()));
    // The slot emptied by the person takes a key again, and the line goes with it.
    change(&mut f, &tv, &ses, 0);
    let _ = card(&mut f, &tv, &ses, Press::SlotClear(0));
    assert_eq!(said(&f, &tv, &ses), None);

    let (mut f, vault) = begun();
    let mut fx = scan_answers(&mut f, &c, 0, &text);
    loaded(&mut f, &c, vault);
    followed(&mut f, &c, &mut fx);
    assert_eq!(f.inner().draft.slots[0], Source::Here(about()));
    assert_eq!(said(&f, &tv, &ses).as_deref(), Some(held.as_str()));

    let (mut f, vault) = begun();
    let mut fx = scan_answers(&mut f, &c, 0, &text);
    followed(&mut f, &c, &mut fx);
    loaded(&mut f, &c, vault);
    assert_eq!(f.inner().draft.slots[0], Source::Cosigner(text));
}
