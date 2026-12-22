//! What a line about a refusal, or a cosigner carried over a move, stands beside: it goes with it.

use super::run::{Run, begun, card, onward, reply};
use super::scan_slot::{change, loaded, said};
use super::vault_key::{on_keys, shelf, vault_pressed};
use super::*;
use faraday_kernel::{Notice, route};
use faraday_key_making::Press as P;

fn refusal() -> faraday_keys::Refusal {
    faraday_keys::Refusal::Words(Text::of("x"))
}

/// Invariant: Why the session refused a wallet stands until what the wallet is made of changes: another key put in a slot takes the line down.
/// Regression: The reason given for the old slots stays at the foot of the new ones, which nothing has refused.
/// Owner: app
#[test]
fn a_refused_wallets_reason_goes_with_the_slot_it_was_given_for() {
    let (tv, s) = (view(), Session::of(&[0, 1, 2]));
    let c = cx(&tv, &s);
    let mut f = begun(&c);
    let _ = card(&mut f, &tv, &s, Press::Kind(NewKind::Multi.index()));
    let _ = card(&mut f, &tv, &s, Press::N(-1));
    let _ = onward(&mut f, &tv, &s);
    for k in 0..2u8 {
        let _ = card(&mut f, &tv, &s, Press::SlotHere(k, s.fp(usize::from(k))));
    }
    let mut fx = onward(&mut f, &tv, &s);
    let no = Done::AddWallet(Err(AddRefusal::Refused(refusal())));
    let _ = reply(&mut f, &c, &mut fx, session_done(no));
    assert!(said(&f, &tv, &s).is_some(), "the reason is drawn");
    change(&mut f, &tv, &s, 0);
    let _ = card(&mut f, &tv, &s, Press::SlotHere(0, s.fp(2)));
    assert_eq!(said(&f, &tv, &s), None);
}

/// Invariant: Why the session refused a key made on the card stands beside the words it refused: Make again takes it down with them.
/// Regression: The next words made for the slot are drawn with the refusal of the ones before.
/// Owner: app
#[test]
fn a_refused_keys_reason_goes_with_its_words() {
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let mut f = begun(&c);
    let _ = card(&mut f, &tv, &s, Press::Kind(NewKind::NativeSegwit.index()));
    let _ = card(&mut f, &tv, &s, Press::Backup(Form::Words.code()));
    for p in [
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
    let mut fx = card(&mut f, &tv, &s, Press::Lock);
    let _ = reply(
        &mut f,
        &c,
        &mut fx,
        session_done(Done::AddKey(Err(refusal()))),
    );
    assert!(said(&f, &tv, &s).is_some(), "the reason is drawn");
    let _ = card(&mut f, &tv, &s, Press::MakeAgain);
    assert_eq!(said(&f, &tv, &s), None);
}

/// Invariant: Why the session did not mark the wallet checked goes once it is marked.
/// Regression: Check says the wallet matches and still draws the refusal of the press before.
/// Owner: app
#[test]
fn a_wallet_marked_checked_takes_down_the_refusal_before_it() {
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = begun(&c);
    let _ = card(&mut f, &tv, &s, Press::Kind(NewKind::NativeSegwit.index()));
    let _ = card(&mut f, &tv, &s, Press::Backup(Form::Words.code()));
    let _ = card(&mut f, &tv, &s, Press::SlotHere(0, s.fp(0)));
    let mut answer = |done| {
        let mut fx = onward(&mut f, &tv, &s);
        let _ = reply(&mut f, &c, &mut fx, session_done(done));
        said(&f, &tv, &s).is_some()
    };
    assert!(!answer(Done::AddWallet(Ok(WalletId::minted(0)))));
    assert!(answer(Done::MarkChecked(Err(refusal()))));
    assert!(!answer(Done::MarkChecked(Ok(()))));
}

/// Invariant: A cosigner kept for a move to its network goes when the move's lock stops: the session stays where it was, and a lock that comes later carries nothing of it.
/// Regression: A plain lock long after opens Make a new wallet again on a key and slots the person had left.
/// Owner: app
#[test]
fn a_move_that_stopped_leaves_no_cosigner_for_the_next_lock() {
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let key = Session::of(&[2]).text(0, NewKind::Multi, 0);
    for stopped in [false, true] {
        let mut f: Run = begun(&c);
        let _ = card(&mut f, &tv, &s, Press::Kind(NewKind::Multi.index()));
        let _ = onward(&mut f, &tv, &s);
        let own = FlowMsg::Own(Own::Offered(0, key.clone()));
        let mut fx = seen(route::<MakeWallet>(&mut f, own, &c));
        let moves = Done::Follow(Ok(Followed::Moves(Network::Testnet)));
        let _ = reply(&mut f, &c, &mut fx, session_done(moves));
        if stopped {
            let _ =
                <MakeWallet as faraday_kernel::Feature>::notice(&mut f, &Notice::LockStopped, &c);
        }
        let mut carried = faraday_kernel::Carried::empty();
        <MakeWallet as faraday_kernel::Feature>::carry(&mut f, &mut carried);
        let kept = carried.take::<crate::kept::Offered>(crate::kept::COSIGNER);
        assert_eq!(kept.is_none(), stopped);
    }
}

/// The text of no key, scanned for Key 1 of a two-key multisig on Keys, and why it is not one said.
fn key_1_refused(tv: &TestView, s: &Session) -> Run {
    let c = cx(tv, s);
    let mut f = begun(&c);
    let _ = card(&mut f, tv, s, Press::Kind(NewKind::Multi.index()));
    let _ = card(&mut f, tv, s, Press::N(-1));
    let _ = onward(&mut f, tv, s);
    let own = FlowMsg::Own(Own::Offered(0, Text::of("no key")));
    let _ = seen(route::<MakeWallet>(&mut f, own, &c));
    assert!(said(&f, tv, s).is_some(), "the reason is drawn");
    f
}

/// Invariant: Why a key scanned for Key 1 was refused stands until Key 1 is filled, however it is filled: a key made on the card and locked in takes the line down.
/// Regression: Key 2's question stands over the refusal of Key 1's scan, as if Lock in had failed.
/// Owner: app
#[test]
fn a_refused_scans_reason_goes_with_the_key_locked_in() {
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = key_1_refused(&tv, &s);
    for p in [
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
    assert!(said(&f, &tv, &s).is_some(), "Key 1 still waits");
    let mut fx = card(&mut f, &tv, &s, Press::Lock);
    let _ = reply(&mut f, &c, &mut fx, session_done(Done::AddKey(Ok(s.id(0)))));
    assert_eq!(said(&f, &tv, &s), None);
}

/// Invariant: Why a key was refused for Key 1 is not said beside another key's question.
/// Regression: The person opens Key 2 to change it and reads that its key was refused.
/// Owner: app
#[test]
fn a_refused_keys_reason_is_not_said_of_another_key() {
    let (tv, s) = (view(), Session::of(&[0]));
    let mut f = key_1_refused(&tv, &s);
    for k in 0..2 {
        let _ = card(&mut f, &tv, &s, Press::SlotLater(k));
    }
    change(&mut f, &tv, &s, 0);
    let own = FlowMsg::Own(Own::Offered(0, Text::of("no key")));
    let _ = seen(route::<MakeWallet>(&mut f, own, &cx(&tv, &s)));
    assert!(said(&f, &tv, &s).is_some(), "of Key 1");
    change(&mut f, &tv, &s, 1);
    assert_eq!(said(&f, &tv, &s), None);
}

/// Invariant: Why the session refused the wallet goes when one of its keys leaves the session.
/// Regression: The refusal of a wallet of the old keys stands over the empty slot, which nothing has refused.
/// Owner: app
#[test]
fn a_refused_wallets_reason_goes_with_a_key_removed() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    let mut f = begun(&c);
    let _ = card(&mut f, &tv, &s, Press::Kind(NewKind::Multi.index()));
    let _ = card(&mut f, &tv, &s, Press::N(-1));
    let _ = onward(&mut f, &tv, &s);
    for k in 0..2u8 {
        let _ = card(&mut f, &tv, &s, Press::SlotHere(k, s.fp(usize::from(k))));
    }
    let mut fx = onward(&mut f, &tv, &s);
    let no = Done::AddWallet(Err(AddRefusal::Refused(refusal())));
    let _ = reply(&mut f, &c, &mut fx, session_done(no));
    assert!(said(&f, &tv, &s).is_some(), "the reason is drawn");
    let fewer = Session::of(&[0]);
    let gone = faraday_kernel::shared::Changed::Session(session::Changed::KeyGone(s.id(1)));
    let _ = <MakeWallet as faraday_kernel::Feature>::notice(
        &mut f,
        &Notice::Shared(&gone),
        &cx(&tv, &fewer),
    );
    assert_eq!(said(&f, &tv, &fewer), None);
}

/// Invariant: Why a key scanned for one key was refused stands while its question does, also when an open vault's key asked for before comes into another key's slot.
/// Regression: The vault's key loads while the person reads why the scan was refused, and the line goes with nothing done about it.
/// Owner: app
#[test]
fn a_refused_scans_reason_stands_while_a_vaults_key_fills_another_slot() {
    let tv = view().with_vaults(Box::new(shelf()));
    let s = Session::of(&[0]);
    let c = cx(&tv, &s);
    let mut f = on_keys(&tv, &s);
    for k in 0..2 {
        let _ = card(&mut f, &tv, &s, Press::SlotLater(k));
    }
    change(&mut f, &tv, &s, 0);
    let vault = vault_pressed(&mut f, &tv, &s);
    change(&mut f, &tv, &s, 1);
    let own = FlowMsg::Own(Own::Offered(1, Text::of("no key")));
    let _ = seen(route::<MakeWallet>(&mut f, own, &c));
    let why = said(&f, &tv, &s);
    assert!(why.is_some(), "of Key 2");
    loaded(&mut f, &c, vault);
    assert_eq!(said(&f, &tv, &s), why, "Key 2 is still asked for");
}

/// Invariant: Why a typed xpub was refused goes from under its field once the account it was refused at is another.
/// Regression: The key typed is at the account now chosen, and the field still says it is at another path.
/// Owner: app
#[test]
fn a_typed_xpubs_reason_goes_with_the_account_it_was_given_for() {
    use faraday_port::event::Key;
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let mut f = begun(&c);
    let _ = card(&mut f, &tv, &s, Press::Kind(NewKind::Multi.index()));
    let _ = onward(&mut f, &tv, &s);
    let _ = card(&mut f, &tv, &s, Press::XpubOpen(0));
    for key in [Key::Char('x'), Key::Enter] {
        let own = FlowMsg::Own(Own::Xpub(faraday_text_field::Msg::Key(key)));
        let _ = seen(route::<MakeWallet>(&mut f, own, &c));
    }
    let error = |f: &Run| {
        faraday_app_test::with_show(|show| {
            let drawn = ShowFlow::card(f.inner(), &c.view, show).0;
            drawn.into_iter().find_map(|b| match b {
                Block::Field(m) => Some(m.error.is_some()),
                _ => None,
            })
        })
    };
    assert_eq!(error(&f), Some(true));
    let _ = super::run::send(&mut f, &c, FlowPress::Back);
    let _ = super::run::send(&mut f, &c, FlowPress::Own(Press::Account(1)));
    let _ = onward(&mut f, &tv, &s);
    assert_eq!(error(&f), Some(false), "the field stands without it");
}
