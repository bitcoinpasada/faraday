//! Add a passphrase to the key in a single key's slot, opened from Back up's passphrase line
//! (`docs/BACKUP-FLOW.md` §10.3). Every press is one the card draws, sent through the runner.

use super::run::{Run, begun, card, send};
use super::*;
use faraday_kernel::session::PassphrasedKey;
use faraday_kernel::{ChangeReply, route};
use faraday_pass_field::{Press as Pp, Which};
use faraday_port::event::{Key, KeyBy, Typed};

/// The page opened on the session's key `i` with the passphrase's two boxes.
pub(super) fn opened(f: &mut Run, c: &Ctx<'_>, s: &Session, i: usize) {
    let own = FlowMsg::Own(Own::AddPassphrase(s.fp(i)));
    let fx = seen(route::<MakeWallet>(f, own, c));
    assert!(matches!(fx.outs.as_slice(), [Out::Open]));
}

/// The same passphrase typed in both boxes on the on-screen keyboard.
pub(super) fn typed(f: &mut Run, tv: &TestView, s: &Session) {
    for which in [Which::First, Which::Again] {
        let _ = card(f, tv, s, Press::SlotPass(Pp::Box(which)));
        for ch in "correct horse".chars() {
            let key = Typed {
                key: Key::Char(ch),
                by: KeyBy::Screen,
            };
            let _ = send(f, &cx(tv, s), FlowPress::Own(Press::SlotPassKey(key)));
        }
    }
}

/// Add a passphrase pressed: the session's answer to it, to be given later.
fn added(f: &mut Run, tv: &TestView, s: &Session) -> ChangeReply<FlowMsg<Step, Own>> {
    let mut fx = card(f, tv, s, Press::SlotPassAdd);
    let (change, reply) = changed(fx.changes.remove(0));
    assert!(matches!(
        some_change(&change),
        session::Change::WithPassphrase(_)
    ));
    reply
}

/// The session answers with key `i` of `s` as the one the passphrase made, `new` to it or held
/// before: the keys the flow then asks it to hold for their backup.
fn made(
    f: &mut Run,
    (c, s): (&Ctx<'_>, &Session),
    reply: ChangeReply<FlowMsg<Step, Own>>,
    (i, new): (usize, bool),
) -> Vec<KeyId> {
    let (msg, _) = reply(session_done(Done::WithPassphrase(Ok(PassphrasedKey {
        fingerprint: s.fp(i),
        key: Some(s.id(i)),
        new,
    }))));
    let fx = seen(route::<MakeWallet>(f, msg, c));
    fx.changes
        .into_iter()
        .map(|asked| match changed(asked).0 {
            AnyChange::Session(session::Change::Hold(hold)) => hold.0,
            _ => panic!("nothing else is asked"),
        })
        .collect()
}

/// The fingerprints Your choices draws under Keys, and how many passphrase boxes the card draws.
pub(super) fn shown(f: &Run, tv: &TestView, s: &Session) -> (Vec<String>, usize) {
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        let rows = f.inner().rows_under(Step::Keys, &c.view, show);
        let keys = rows
            .into_iter()
            .map(|row| match row.fingerprint {
                faraday_kernel::Line::Fixed(t) => t.to_string(),
                faraday_kernel::Line::Filled(t) => t.as_str().to_string(),
            })
            .collect();
        let blocks = f.inner().card(&c.view, show).0;
        let boxes = blocks
            .iter()
            .filter(|b| matches!(b, Block::Pass(_)))
            .count();
        (keys, boxes)
    })
}

pub(super) fn fp_shown(fp: Fingerprint) -> Vec<String> {
    vec![faraday_organisms::fp_text(fp.0).as_str().to_string()]
}

/// Invariant: The key a typed passphrase makes takes the slot only of the creation that asked, while the slot holds the key it was asked on: a key the person chose for the slot meanwhile stays, its boxes gone with what was typed, and so does the key of a creation opened since on another key, its own boxes open.
/// Regression: The answer, which a heavy job makes late, fills the first slot whatever it holds by then, so the wallet is made of a key the person did not choose there.
/// Owner: app
#[test]
fn a_late_passphrase_key_never_replaces_the_key_in_the_slot() {
    let (tv, s) = (view(), Session::of(&[0, 1, 2]));
    let c = cx(&tv, &s);
    for another in [false, true] {
        let mut f = begun(&c);
        opened(&mut f, &c, &s, 0);
        typed(&mut f, &tv, &s);
        assert!(AtLock::holds(f.inner()).typed);
        let reply = added(&mut f, &tv, &s);
        let boxes = if another {
            opened(&mut f, &c, &s, 1);
            assert!(!AtLock::holds(f.inner()).typed, "what was typed is gone");
            typed(&mut f, &tv, &s);
            let _ = added(&mut f, &tv, &s);
            2
        } else {
            let _ = card(&mut f, &tv, &s, Press::SlotPick(0));
            let _ = card(&mut f, &tv, &s, Press::SlotHere(0, s.fp(1)));
            assert!(!AtLock::holds(f.inner()).typed, "what was typed is gone");
            0
        };
        assert_eq!(shown(&f, &tv, &s), (fp_shown(s.fp(1)), boxes));
        let _ = made(&mut f, (&c, &s), reply, (2, true));
        assert_eq!(
            shown(&f, &tv, &s),
            (fp_shown(s.fp(1)), boxes),
            "opened on another key: {another}"
        );
    }
}

/// Invariant: While the key a passphrase makes is worked out, Make the wallet waits; the answer then puts that key in the slot and closes the boxes, and the wallet made is of it.
/// Regression: The wallet is made from the key without its passphrase while the person waits for the one with it.
/// Owner: app
#[test]
fn the_wallet_waits_for_the_key_with_its_passphrase() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    let mut f = begun(&c);
    opened(&mut f, &c, &s, 0);
    typed(&mut f, &tv, &s);
    let reply = added(&mut f, &tv, &s);
    let early = seen(route::<MakeWallet>(&mut f, FlowMsg::Forward, &c));
    assert!(early.changes.is_empty(), "no wallet is made meanwhile");
    let _ = made(&mut f, (&c, &s), reply, (1, true));
    assert_eq!(shown(&f, &tv, &s), (fp_shown(s.fp(1)), 0));
    let fx = run::onward(&mut f, &tv, &s);
    let (change, _) = changed(fx.changes.into_iter().next().expect("the wallet"));
    let session::Change::AddWallet(add) = some_change(&change) else {
        panic!("the wallet is added");
    };
    let of: Vec<_> = add.policy.keys().iter().map(|k| k.fingerprint()).collect();
    assert_eq!(of, [Some(s.fp(1))]);
}

/// Invariant: A stick put in empties the passphrase boxes of the key in the slot, which stay open for it to be typed again, and drops the Show asked of a key's words being made, so the device check's answer shows none once the stick is out; a cosigner's xpub being typed, which is public, stays.
/// Regression: The arrival is told to the key being made alone, so a passphrase typed for the key in the slot stays in memory while a stick is read, or a Show asked before the stick opens the words after it.
/// Owner: app
#[test]
fn a_stick_put_in_empties_the_boxes_and_drops_the_show_asked() {
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = begun(&c);
    opened(&mut f, &c, &s, 0);
    typed(&mut f, &tv, &s);
    assert!(AtLock::holds(&f).typed);
    AtLock::stick_arrived(&mut f);
    assert!(!AtLock::holds(&f).typed, "nothing typed is held");
    assert_eq!(shown(&f, &tv, &s).1, 2, "the boxes stay open");

    let mut g = card_with_words(&c, 7);
    let gate = show_asked(&mut g, &c);
    AtLock::stick_arrived(&mut g);
    cleared(&mut g, &c, gate);
    assert!(g.word(0, &tv.ctx().view).is_none(), "no word shows");

    let mut x = begun(&c);
    let _ = card(&mut x, &tv, &s, Press::Kind(NewKind::Multi.index()));
    let _ = run::onward(&mut x, &tv, &s);
    let _ = card(&mut x, &tv, &s, Press::XpubOpen(0));
    let _ = seen(route::<MakeWallet>(
        &mut x,
        FlowMsg::Own(Own::Key(Key::Char('x'))),
        &c,
    ));
    AtLock::stick_arrived(&mut x);
    assert!(AtLock::holds(&x).typed, "the xpub typed stays");
}

/// Invariant: A key made here by adding a passphrase is held until its backup is written from the moment the session has it, also where its answer comes to boxes that have closed or to a creation since cancelled; a key the session held before is not.
/// Regression: The passphrase is written nowhere and nothing says so: the wallet shows addresses and the key signs with no backup, and the money is lost with the passphrase.
/// Owner: app
#[test]
fn a_key_made_with_a_passphrase_is_held_for_its_backup() {
    let (tv, s) = (view(), Session::of(&[0, 1, 2]));
    let c = cx(&tv, &s);
    let asked = |new: bool, then: &dyn Fn(&mut Run)| {
        let mut f = begun(&c);
        opened(&mut f, &c, &s, 0);
        typed(&mut f, &tv, &s);
        let reply = added(&mut f, &tv, &s);
        then(&mut f);
        made(&mut f, (&c, &s), reply, (1, new))
    };
    assert_eq!(asked(true, &|_| ()), [s.id(1)]);
    assert_eq!(asked(false, &|_| ()), [], "held before");
    let closed = |f: &mut Run| {
        let _ = card(f, &tv, &s, Press::SlotPick(0));
        let _ = card(f, &tv, &s, Press::SlotHere(0, s.fp(2)));
    };
    assert_eq!(asked(true, &closed), [s.id(1)], "the boxes closed");
    let cancelled = |f: &mut Run| {
        for msg in [FlowMsg::Cancel, FlowMsg::CancelSure] {
            let _ = seen(route::<MakeWallet>(f, msg, &c));
        }
    };
    assert_eq!(asked(true, &cancelled), [s.id(1)], "cancelled");
}
