//! What stands only while the wallet's keys, account and path are what they were: a wallet held
//! back for its confirmation, and why a make or a key was refused.

use faraday_app_test::{Seen, TestView, changed, seen};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::shared::{AnyChange, Changed, Done as Reply};
use faraday_kernel::{Feature, FileId, FlowMsg, KeyId, Notice, route, session};
use faraday_port::bytes::Bytes;
use faraday_testkit::{TestSeed, test_seeds};
use faraday_text::Text;

use super::{
    DESCRIPTION, MULTI, ORDINARY, at_seeds, press, refusals, say, scanned, started,
};
use crate::{Count, Msg, Out, Own, Restore, State, Step};

/// A session of these seeds.
fn holding(seeds: &[TestSeed]) -> TestView {
    seeds
        .iter()
        .fold(TestView::device(), |tv, s| tv.with_key(*s))
}

fn fingerprints(tv: &TestView) -> Vec<Fingerprint> {
    let cx = tv.ctx();
    cx.view.session.keys().all().map(|k| k.fingerprint).collect()
}

/// Answers the first change of `fx` with what `given` makes of it, and gives the flow the answer.
#[track_caller]
fn reply(
    flow: &mut State,
    tv: &TestView,
    fx: &mut Seen<Msg, Out>,
    given: impl FnOnce(AnyChange) -> session::Done,
) -> Seen<Msg, Out> {
    let (change, reply) = changed(fx.changes.remove(0));
    let (msg, _) = reply(Reply::Session(given(change)));
    seen(route::<Restore>(flow, msg, &tv.ctx()))
}

/// Make the wallet, answered with a wallet held back for the person's confirmation.
#[track_caller]
fn held_back(flow: &mut State, tv: &TestView) {
    let mut asked = seen(route::<Restore>(flow, FlowMsg::Forward, &tv.ctx()));
    let _ = reply(flow, tv, &mut asked, |change| {
        let AnyChange::Session(session::Change::AddWallet(add)) = change else {
            panic!("Make the wallet adds a wallet");
        };
        session::Done::AddWallet(Err(session::AddRefusal::Unconfirmed(session::Confirm {
            policy: add.policy,
            name: add.name,
            source: add.source,
        })))
    });
}

/// Make the wallet, refused by the session.
fn refused(flow: &mut State, tv: &TestView) {
    let mut asked = seen(route::<Restore>(flow, FlowMsg::Forward, &tv.ctx()));
    let _ = reply(flow, tv, &mut asked, |_| {
        session::Done::AddWallet(Err(session::AddRefusal::Refused(
            faraday_keys::Refusal::Words(Text::of("x")),
        )))
    });
}

/// The fingerprints of the wallet the open step's Continue asks the session for, added or
/// confirmed.
fn asked_for(flow: &mut State, tv: &TestView) -> Vec<Fingerprint> {
    let mut asked = seen(route::<Restore>(flow, FlowMsg::Forward, &tv.ctx()));
    let policy = match changed(asked.changes.remove(0)).0 {
        AnyChange::Session(session::Change::AddWallet(add)) => add.policy,
        AnyChange::Session(session::Change::ConfirmWallet(c)) => c.0.policy,
        _ => panic!("a wallet is asked for"),
    };
    policy.keys().iter().filter_map(|k| k.fingerprint()).collect()
}

fn key_gone(flow: &mut State, now: &TestView) {
    let gone = Changed::Session(session::Changed::KeyGone(KeyId::minted(1)));
    let _ = <Restore as Feature>::notice(flow, &Notice::Shared(&gone), &now.ctx());
}

/// Invariant: The wallet Continue confirms is the one Seeds shows: a wallet held back for the person's confirmation goes when a key of it leaves the session and another fills its slot, and when share files bring another wallet's description, so the session is asked for the wallet of the slots as they stand.
/// Regression: Continue confirms the wallet made of the old keys, so the wallet in the session holds a key the person removed and not the one shown in its slot.
/// Owner: app
#[test]
fn a_wallet_held_back_goes_with_the_keys_it_was_made_of() {
    let [a, b, c] = test_seeds();
    let tv = holding(&[a, b]);
    let (now, fps) = (holding(&[a, c]), fingerprints(&holding(&[a, b, c])));
    // DESCRIPTION's third key, given as one at the kind's own account.
    let cosigner = DESCRIPTION
        .split([',', ')'])
        .find(|p| p.starts_with("[3596be95"))
        .expect("the third key")
        .replace("/1h/2h]", "/0h/2h]");
    let waiting = || {
        let mut flow = started(&tv);
        let _ = press(&mut flow, &tv, MULTI, 0);
        let _ = seen(route::<Restore>(&mut flow, FlowMsg::Forward, &tv.ctx()));
        let _ = press(&mut flow, &tv, "I do not have it", 0);
        let _ = say(&mut flow, &tv, Own::Took(fps[0]));
        let _ = say(&mut flow, &tv, Own::Took(fps[1]));
        let _ = scanned(&mut flow, &tv, &cosigner);
        held_back(&mut flow, &tv);
        flow
    };
    let third = Fingerprint([0x35, 0x96, 0xbe, 0x95]);
    assert_eq!(
        asked_for(&mut waiting(), &tv),
        [fps[0], fps[1], third],
        "nothing changed: the wallet held back is confirmed"
    );
    let mut flow = waiting();
    key_gone(&mut flow, &now);
    let _ = say(&mut flow, &now, Own::Took(fps[2]));
    assert_eq!(asked_for(&mut flow, &now), [fps[0], fps[2], third]);
    let mut flow = waiting();
    let mut read = say(&mut flow, &tv, Own::Sheets(vec![FileId::minted(100)]));
    let _ = reply(&mut flow, &tv, &mut read, |_| {
        session::Done::ReadFile(Ok(Bytes::new(DESCRIPTION.as_bytes().to_vec())))
    });
    assert_eq!(flow.inner().at, Step::Seeds);
    for _ in 0..3 {
        let _ = press(&mut flow, &tv, "Not here", 0);
    }
    assert_eq!(
        asked_for(&mut flow, &tv),
        [
            Fingerprint([0xbf, 0x45, 0x9b, 0x98]),
            Fingerprint([0xc0, 0x34, 0x4c, 0x97]),
            third,
        ]
    );
}

/// Invariant: Why the session refused the wallet, and why a key was refused, stand beside the wallet as it was: the account stepped or a slot opened again takes the line down.
/// Regression: "Not made yet" or "Every slot is filled" stays at the foot of a wallet with an empty slot, or at another account, which nothing has refused.
/// Owner: app
#[test]
fn a_refusal_goes_with_the_slots_and_the_account_it_was_given_for() {
    let [a, b, _] = test_seeds();
    let ordinary = TestSeed {
        name: "ordinary",
        words: ORDINARY,
    };
    let tv = holding(&[a, b]);
    let (now, fps) = (holding(&[ordinary]), fingerprints(&tv));
    let filled = || {
        let mut flow = at_seeds(&tv);
        let _ = say(&mut flow, &tv, Own::Took(fps[0]));
        flow
    };
    let mut stepped = filled();
    refused(&mut stepped, &tv);
    assert_eq!(refusals(&stepped, &tv).len(), 1, "the reason is drawn");
    let _ = say(&mut stepped, &tv, Own::Account(None));
    let _ = say(&mut stepped, &tv, Own::Account(Some(Count::More)));
    assert!(refusals(&stepped, &tv).is_empty(), "another account");
    let mut full = filled();
    let _ = say(&mut full, &tv, Own::Took(fps[1]));
    assert_eq!(
        refusals(&full, &tv),
        [faraday_strings::EN.restore_refusal_every]
    );
    key_gone(&mut full, &now);
    assert!(refusals(&full, &now).is_empty(), "its slot is empty");
}
