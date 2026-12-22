//! The wallet made is the one the person has in front of them: what is typed, made or loading for a
//! slot is never dropped by the button that makes the wallet. Every press is one the screen draws.

use super::run::{Run, begun, card, onward, send};
use super::scan_slot::{change, loaded};
use super::slot_pass::{fp_shown, opened, shown, typed};
use super::vault_key::{about, on_keys, shelf};
use super::*;
use faraday_kernel::{Worded, route};
use faraday_key_making::Press as P;
use faraday_pass_field::{Press as Pp, Which};
use faraday_port::event::{Key, KeyBy, Typed};

/// Why the step's Continue is refused, in the words a press on it puts at the step's foot; `None`
/// where it is live. A press that is refused asks nothing of the session.
fn why_not(f: &mut Run, tv: &TestView, s: &Session) -> Option<String> {
    let (_, how) = drawn_continue(f.inner(), tv, s).expect("Keys draws its Continue");
    if how == "live" {
        return None;
    }
    let fx = seen(route::<MakeWallet>(f, FlowMsg::Forward, &cx(tv, s)));
    assert!(fx.changes.is_empty(), "no wallet is made");
    let why = f.refused().expect("the foot says why");
    Some(faraday_app_test::with_show(|show| match why.words(show) {
        faraday_kernel::Line::Fixed(t) => t.to_string(),
        faraday_kernel::Line::Filled(t) => t.as_str().to_string(),
    }))
}

/// A making of 12 words opened on slot `slot` with New key, by dice, and one roll in it.
fn rolled(f: &mut Run, tv: &TestView, s: &Session, slot: u8) {
    let _ = card(f, tv, s, Press::KeyOnCard(slot));
    let _ = card(f, tv, s, Press::Making(P::Words(12)));
    let _ = card(f, tv, s, Press::Making(P::Typing(false)));
    let _ = card(f, tv, s, Press::Making(P::Roll(2)));
}

/// Invariant: While a passphrase typed for the key in the slot is not added, in one box or both, Make the wallet is refused and its reason names the boxes; emptied, the wallet is made of the key as it is.
/// Regression: Make the wallet beside a passphrase typed and not yet added makes the wallet of the key without it and wipes the boxes with nothing said.
/// Owner: app
#[test]
fn make_the_wallet_waits_for_a_passphrase_typed() {
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = begun(&c);
    opened(&mut f, &c, &s, 0);
    assert_eq!(why_not(&mut f, &tv, &s), None, "nothing is typed");
    let boxes = Some(faraday_strings::EN.create_not_passphrase.to_string());
    let _ = card(&mut f, &tv, &s, Press::SlotPass(Pp::Box(Which::First)));
    let key = |key| {
        FlowPress::Own(Press::SlotPassKey(Typed {
            key,
            by: KeyBy::Screen,
        }))
    };
    let _ = send(&mut f, &c, key(Key::Char('x')));
    assert_eq!(why_not(&mut f, &tv, &s), boxes, "one box");
    let _ = send(&mut f, &c, key(Key::Backspace));
    assert_eq!(why_not(&mut f, &tv, &s), None, "emptied");
    typed(&mut f, &tv, &s);
    assert_eq!(why_not(&mut f, &tv, &s), boxes, "both boxes");
    assert_eq!(shown(&f, &tv, &s), (fp_shown(s.fp(0)), 2));
}

/// Invariant: New key on a slot that holds a key: from the first roll until the new key is in the slot, Make the wallet is refused and its reason names the slot, for a single key and for a multisig with every slot filled; with the making put away the wallet is made of the key the slot holds.
/// Regression: Make the wallet makes it of the key the slot held before and wipes the new words, which the person has written down as this wallet's.
/// Owner: app
#[test]
fn make_the_wallet_waits_for_a_key_being_made() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    for keys in [1u8, 2] {
        let mut f = begun(&c);
        if keys == 1 {
            let _ = card(&mut f, &tv, &s, Press::Kind(NewKind::NativeSegwit.index()));
            let _ = card(&mut f, &tv, &s, Press::Backup(Form::Words.code()));
        } else {
            let _ = card(&mut f, &tv, &s, Press::Kind(NewKind::Multi.index()));
            let _ = card(&mut f, &tv, &s, Press::N(-1));
            let _ = onward(&mut f, &tv, &s);
        }
        for k in 0..keys {
            let _ = card(&mut f, &tv, &s, Press::SlotHere(k, s.fp(usize::from(k))));
        }
        let last = keys - 1;
        change(&mut f, &tv, &s, last);
        rolled(&mut f, &tv, &s, last);
        let number = keys.to_string();
        let being_made = Text::fill(faraday_strings::EN.create_not_being_made, &[&number]);
        assert_eq!(
            why_not(&mut f, &tv, &s).as_deref(),
            Some(being_made.as_str()),
            "of {keys}"
        );
        let _ = card(&mut f, &tv, &s, Press::CardAway);
        assert_eq!(why_not(&mut f, &tv, &s), None, "of {keys}, put away");
    }
}

/// Invariant: An open vault's key pressed for a slot that holds another: Make the wallet waits until it is loaded, and the wallet is then of the key pressed.
/// Regression: The wallet is made of the key the slot held before the press, and the one the person chose fills nothing.
/// Owner: app
#[test]
fn make_the_wallet_waits_for_a_vaults_key_that_loads() {
    let tv = view().with_vaults(Box::new(shelf()));
    let s = Session::of(&[0, 1]);
    let c = cx(&tv, &s);
    let mut f = on_keys(&tv, &s);
    let _ = send(&mut f, &c, FlowPress::Back);
    let _ = card(&mut f, &tv, &s, Press::N(-1));
    let _ = onward(&mut f, &tv, &s);
    for k in 0..2u8 {
        let _ = card(&mut f, &tv, &s, Press::SlotHere(k, s.fp(usize::from(k))));
    }
    change(&mut f, &tv, &s, 0);
    let mut fx = card(&mut f, &tv, &s, Press::SlotVault(0, about()));
    let (_, answer) = changed(fx.changes.remove(0));
    let loading = Text::fill(faraday_strings::EN.create_not_loading, &["1"]);
    assert_eq!(why_not(&mut f, &tv, &s).as_deref(), Some(loading.as_str()));
    loaded(&mut f, &c, answer);
    let rows = shown(&f, &tv, &s).0;
    assert_eq!(rows[..1], fp_shown(about()), "the key is in its slot");
    assert_ne!(why_not(&mut f, &tv, &s).as_deref(), Some(loading.as_str()));
}

/// Invariant: A key made on the card over a passphrase typed for the key in the slot is not added while the passphrase is typed: its button says why, and the passphrase and the words stay.
/// Regression: The new key takes the slot and the passphrase typed goes with the key it was typed for, with nothing said.
/// Owner: app
#[test]
fn a_key_made_over_a_typed_passphrase_waits_for_it() {
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = begun(&c);
    opened(&mut f, &c, &s, 0);
    change(&mut f, &tv, &s, 0);
    for p in [
        Press::KeyOnCard(0),
        Press::Making(P::Words(12)),
        Press::Making(P::Typing(false)),
        Press::OtherWays,
        Press::Making(P::Way(faraday_key_making::Way::Hex.index())),
    ] {
        let _ = card(&mut f, &tv, &s, p);
    }
    for _ in 0..32 {
        let _ = card(&mut f, &tv, &s, Press::Making(P::Hex('0')));
    }
    let _ = card(&mut f, &tv, &s, Press::Making(P::Finish));
    typed(&mut f, &tv, &s);
    let own = FlowMsg::Own(Own::Press(Press::Lock));
    let fx = seen(route::<MakeWallet>(&mut f, own, &c));
    assert!(fx.changes.is_empty(), "no key is added");
    assert_eq!(fx.refused.len(), 1, "and why is said");
    assert_eq!(shown(&f, &tv, &s), (fp_shown(s.fp(0)), 2));
    assert!(drawn_presses(f.inner(), &tv, &s).contains(&Press::MakeAgain));
}

/// Invariant: With a passphrase typed for the key in the slot, New key on a single key backed up as codex32 shares opens no worksheet, whose key would take the slot, and says why; the passphrase stays typed.
/// Regression: The shares made there make the wallet at once, and the passphrase typed goes with nothing said.
/// Owner: app
#[test]
fn codex32_shares_wait_for_a_passphrase_typed() {
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = begun(&c);
    opened(&mut f, &c, &s, 0);
    let _ = send(&mut f, &c, FlowPress::Open(Step::BackupForm));
    let _ = card(&mut f, &tv, &s, Press::Backup(Form::Codex32.code()));
    typed(&mut f, &tv, &s);
    change(&mut f, &tv, &s, 0);
    let own = FlowMsg::Own(Own::Press(Press::KeyOnCard(0)));
    let fx = seen(route::<MakeWallet>(&mut f, own, &c));
    assert!(fx.outs.is_empty(), "no worksheet opens");
    assert_eq!(fx.refused.len(), 1, "and why is said");
    assert!(AtLock::holds(f.inner()).typed);
    assert_eq!(shown(&f, &tv, &s), (fp_shown(s.fp(0)), 2));
}
