//! What a line about a refusal, or a cosigner carried over a move, stands beside: it goes with it.

use super::run::{Run, begun, card, onward, reply};
use super::scan_slot::{change, said};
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
