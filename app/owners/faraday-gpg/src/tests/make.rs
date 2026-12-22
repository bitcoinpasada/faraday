//! **Make a key**: the form, the key made of the session's randomness and kept in a vault, the
//! refusals in Practice, the Demo and with a stick in the way, what a lock wipes, and the key made
//! waiting for its backup.

use faraday_app_test::{TestView, seen};
use faraday_kernel::shared::{AnyChange, Done, session};
use faraday_kernel::{AtLock, ChangeReply, Ctx, Feature, route, vaults};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, KeyBy, Typed};

use super::{THEN, checked_cx, fingerprint_of, held, held_in, made, put_answer};
use crate::{Fault, Gpg, Msg, Press, Refusal, State, YEAR};

/// The two seeds `made` gives `create`: the primary key's, then the subkey's.
fn seeds() -> Vec<u8> {
    let mut b = vec![0x31; 32];
    b.extend_from_slice(&[0x42; 32]);
    b
}

/// The keys of `text` typed with `press`, each by the field's own route.
fn type_in(state: &mut State, cx: &Ctx<'_>, press: fn(Typed) -> Press, text: &str) {
    for c in text.chars() {
        let typed = Typed {
            key: Key::Char(c),
            by: KeyBy::Hardware,
        };
        drop(route::<Gpg>(state, Msg::Press(press(typed)), cx));
    }
}

/// The form opened for vault `id` and the name and the email typed.
fn opened(state: &mut State, cx: &Ctx<'_>, id: faraday_keys::vault::VaultId) {
    drop(route::<Gpg>(
        state,
        Msg::Make(vec![(id, Text::of("a.kdbx"))]),
        cx,
    ));
    type_in(state, cx, Press::NameKey, "Ann");
    drop(route::<Gpg>(state, Msg::Press(Press::Email), cx));
    type_in(state, cx, Press::EmailKey, "ann@example.org");
}

/// Make the key pressed: the one change asked is the session's randomness, `n` bytes; its reply.
fn asked_to_draw(state: &mut State, cx: &Ctx<'_>) -> ChangeReply<Msg> {
    let mut fx = seen(route::<Gpg>(state, Press::MakeKey.into(), cx));
    assert!(fx.outs.is_empty(), "nothing goes up");
    assert_eq!(fx.changes.len(), 1, "the randomness is asked");
    let (change, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::Draw(draw)) = change else {
        panic!("the session's randomness")
    };
    assert_eq!(draw.n, 64, "two seeds of 32 bytes");
    reply
}

/// The session's answer to the draw, as the page hears it.
fn drawn(reply: ChangeReply<Msg>, bytes: Vec<u8>) -> Msg {
    reply(Done::Session(session::Done::Draw(Ok(Bytes::new(bytes))))).0
}

/// Invariant: Make a key and Make the key are refused in Practice and the Demo and with the self-test not passed, wait for a stick that is in, and randomness that comes once a stick is in makes no key.
/// Regression: a GPG key was made in Practice, which keeps no secret, or with a stick in the way.
/// Owner: app
#[test]
fn make_a_key_is_refused_in_practice_the_demo_and_with_a_stick_in() {
    let demo = held_in(TestView::demo(), None, None);
    let view = demo.view.ctx();
    assert!(view.view.mode.practice && view.view.mode.online);
    let state = State::new();
    assert_eq!(
        Gpg::refuses(&state, &Msg::Make(Vec::new()), &view.view),
        Some(Refusal::MakesNoKey)
    );
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::MakeKey), &view.view),
        Some(Refusal::MakesNoKey)
    );
    let mut refused = State::new();
    drop(route::<Gpg>(&mut refused, Msg::Make(Vec::new()), &view));
    assert!(!refused.is_making(), "the Demo opens no form");
    let untested = held_in(TestView::device(), None, None);
    assert_eq!(
        Gpg::refuses(&state, &Msg::Make(Vec::new()), &untested.view.ctx().view),
        Some(Refusal::SelfTest),
        "the self-test has not passed"
    );
    let stick = held_in(
        TestView::device()
            .with_selftest_passed()
            .with_stick_attached(),
        None,
        None,
    );
    let stuck = checked_cx(&stick, Some(THEN));
    assert!(crate::waits_for_the_stick(
        &state,
        &Msg::Make(Vec::new()),
        &stuck.view
    ));
    // The form opened, then a stick in: Make the key and Enter wait for it to go.
    let h = held(None, None);
    let cx = checked_cx(&h, Some(THEN));
    let mut state = State::new();
    opened(&mut state, &cx, h.id);
    assert!(crate::waits_for_the_stick(
        &state,
        &Msg::Press(Press::MakeKey),
        &stuck.view
    ));
    let enter = Typed {
        key: Key::Enter,
        by: KeyBy::Hardware,
    };
    assert!(crate::waits_for_the_stick(
        &state,
        &Msg::Press(Press::EmailKey(enter)),
        &stuck.view
    ));
    // The randomness asked before the stick came in: it comes, and no key is made of it.
    let reply = asked_to_draw(&mut state, &cx);
    let fx = seen(route::<Gpg>(&mut state, drawn(reply, seeds()), &stuck));
    assert!(fx.changes.is_empty(), "no key goes to a vault");
    assert_eq!(
        state.making.as_ref().and_then(|m| m.fault.as_ref()),
        Some(&Fault::RemoveFirst)
    );
}

/// Invariant: Make the key makes the key of the session's 64 bytes, with the user ID of the name and email typed and the term chosen counted from the checked clock, asks the vault owner to keep it, refuses an empty user ID, opens Set the time with the clock not checked, and keeps the form with why when the vault owner does not keep it.
/// Regression: a key made of other bytes than the ones drawn, with a wrong user ID or term, or made with no checked clock.
/// Owner: app
#[test]
fn make_the_key_keeps_the_key_of_the_randomness_drawn() {
    let h = held(None, None);
    let cx = checked_cx(&h, Some(THEN));
    let mut state = State::new();
    drop(route::<Gpg>(
        &mut state,
        Msg::Make(vec![(h.id, Text::of("a.kdbx"))]),
        &cx,
    ));
    assert!(state.is_making() && state.is_up());
    // Neither a name nor an email: refused, and nothing is asked.
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::MakeKey), &cx.view),
        Some(Refusal::NoName)
    );
    type_in(&mut state, &cx, Press::NameKey, "  ");
    assert_eq!(
        Gpg::refuses(&state, &Msg::Press(Press::MakeKey), &cx.view),
        Some(Refusal::NoName),
        "spaces alone are trimmed away"
    );
    let mut state = State::new();
    opened(&mut state, &cx, h.id);
    drop(route::<Gpg>(&mut state, Press::MakeTerm(2).into(), &cx));
    // The clock not checked this power-on: Set the time, and nothing drawn.
    let unchecked = super::cx_at(&h, Some(THEN));
    let fx = seen(route::<Gpg>(&mut state, Press::MakeKey.into(), &unchecked));
    assert!(fx.changes.is_empty());
    assert!(matches!(fx.outs.as_slice(), [crate::Out::SetTime]));
    assert!(state.is_making(), "the form stays");
    let reply = asked_to_draw(&mut state, &cx);
    // A second press while the randomness is asked asks nothing more.
    assert!(
        seen(route::<Gpg>(&mut state, Press::MakeKey.into(), &cx))
            .changes
            .is_empty()
    );
    let mut fx = seen(route::<Gpg>(&mut state, drawn(reply, seeds()), &cx));
    assert_eq!(fx.changes.len(), 1, "the key is asked to be kept");
    let (change, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let AnyChange::Vaults(vaults::Change::Put(put)) = &change else {
        panic!("a save of the key")
    };
    assert_eq!(put.vault, Some(h.id), "into the vault the form names");
    let facts = faraday_keys::vault::gpg_facts(faraday_keys::vault::RecordView::of(&put.record))
        .expect("a GPG record");
    let want = made("Ann <ann@example.org>", 0).facts;
    assert_eq!(
        (facts.fingerprint, facts.subkey_fingerprint),
        (want.fingerprint, want.subkey_fingerprint),
        "both keys are of the seeds drawn, made at the clock's time"
    );
    assert_eq!(facts.created, THEN);
    assert_eq!(facts.expiry, 2 * YEAR);
    assert_eq!(
        facts
            .user_ids
            .iter()
            .map(|u| u.as_str().to_owned())
            .collect::<Vec<_>>(),
        vec!["Ann <ann@example.org>".to_owned()]
    );
    assert!(
        put.record
            .field(faraday_keys::vault::gpg_field::REVOCATION)
            .is_some(),
        "the revocation certificate is kept with the key"
    );
    // Not kept: the form stays with why, and nothing of the key is held.
    let fx = seen(route::<Gpg>(
        &mut state,
        put_answer(reply, Err(vaults::PutRefusal::NoRoom)),
        &cx,
    ));
    assert!(fx.notes.is_empty());
    assert!(matches!(
        state.making.as_ref().and_then(|m| m.fault.as_ref()),
        Some(Fault::NotKept(vaults::PutRefusal::NoRoom, _))
    ));
    // Pressed again and kept: the form goes and the person is told where the key is kept.
    let reply = asked_to_draw(&mut state, &cx);
    let mut fx = seen(route::<Gpg>(&mut state, drawn(reply, seeds()), &cx));
    let (_, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let fx = seen(route::<Gpg>(&mut state, put_answer(reply, Ok(())), &cx));
    assert_eq!(fx.notes.len(), 1, "the person is told where it is kept");
    assert!(!state.is_making());
    // The randomness that is short makes nothing and says so.
    let mut state = State::new();
    opened(&mut state, &cx, h.id);
    let reply = asked_to_draw(&mut state, &cx);
    let fx = seen(route::<Gpg>(&mut state, drawn(reply, vec![7; 10]), &cx));
    assert!(fx.changes.is_empty());
    assert_eq!(
        state.making.as_ref().and_then(|m| m.fault.as_ref()),
        Some(&Fault::NoRandomness)
    );
}

/// Invariant: a lock takes Make a key's form and what was typed in it away, and the randomness asked before the lock, Cancel or the page left makes no key when it comes.
/// Regression: a late answer to a draw asked before a lock made a key nobody saw, or the form's typing stayed after Lock.
/// Owner: app
#[test]
fn a_lock_wipes_the_form_and_a_late_draw_makes_no_key() {
    let h = held(None, None);
    let cx = checked_cx(&h, Some(THEN));
    let mut state = State::new();
    opened(&mut state, &cx, h.id);
    assert!(state.holds().typed, "what is typed is held");
    let reply = asked_to_draw(&mut state, &cx);
    state.at_lock();
    assert!(!state.is_making());
    assert!(!state.holds().typed);
    let fx = seen(route::<Gpg>(&mut state, drawn(reply, seeds()), &cx));
    assert!(fx.changes.is_empty(), "no key is made after the lock");
    assert!(!state.is_making());
    // Cancel, and the page left with the form kept: the draw's answer makes nothing.
    for cancel in [true, false] {
        let mut state = State::new();
        opened(&mut state, &cx, h.id);
        let reply = asked_to_draw(&mut state, &cx);
        if cancel {
            drop(route::<Gpg>(&mut state, Press::MakeCancel.into(), &cx));
            assert!(!state.holds().typed);
        } else {
            super::state_left(&mut state, &cx);
        }
        assert_eq!(state.is_making(), !cancel);
        let fx = seen(route::<Gpg>(&mut state, drawn(reply, seeds()), &cx));
        assert!(fx.changes.is_empty());
    }
}

/// Invariant: a key made here waits for its backup: until a lock it is refused Sign a file, Renew and its paperkey's eye, and a key not made here is not.
/// Regression: a key made here signed before any backup held it, though it cannot be made again from words (F32).
/// Owner: app
#[test]
fn a_key_made_here_waits_for_its_backup() {
    let h = held(None, None);
    let cx = checked_cx(&h, Some(THEN));
    let mut state = State::new();
    opened(&mut state, &cx, h.id);
    let reply = asked_to_draw(&mut state, &cx);
    let mut fx = seen(route::<Gpg>(&mut state, drawn(reply, seeds()), &cx));
    let (_, reply) = faraday_app_test::changed(fx.changes.remove(0));
    drop(route::<Gpg>(&mut state, put_answer(reply, Ok(())), &cx));
    // The vault as it now holds the key made.
    let key = made("Ann <ann@example.org>", 0);
    let with = held(Some(&key), None);
    let at = checked_cx(&with, Some(THEN + 60));
    drop(route::<Gpg>(&mut state, Msg::Show(with.id, with.at), &at));
    for press in [Press::Sign, Press::Eye, Press::Renew] {
        assert_eq!(
            Gpg::refuses(&state, &Msg::Press(press), &at.view),
            Some(Refusal::WaitsForBackup)
        );
    }
    // A key that was not made here signs.
    let mut other = State::new();
    drop(route::<Gpg>(&mut other, Msg::Show(with.id, with.at), &at));
    assert_eq!(
        Gpg::refuses(&other, &Msg::Press(Press::Sign), &at.view),
        None
    );
}

/// Invariant: a key whose backup flow has a place not yet written neither signs nor renews, and once every place is written it does; another key's backup holds nothing up.
/// Regression: a key signed while its backup was still half written, or every key waited for the backup of one (F32).
/// Owner: app
#[test]
fn a_key_with_a_backup_not_written_everywhere_waits() {
    let key = made("Ann <ann@example.org>", 0);
    let h = held(Some(&key), None);
    let cx = checked_cx(&h, Some(THEN + 60));
    let mut state = State::new();
    drop(route::<Gpg>(&mut state, Msg::Show(h.id, h.at), &cx));
    drop(route::<Gpg>(&mut state, Press::Term(1).into(), &cx));
    let mine = fingerprint_of(&key);
    for (fingerprint, all, waits) in [
        (mine, false, true),
        (mine, true, false),
        ([9; 20], false, false),
    ] {
        let backup = vaults::GpgBackup {
            fingerprint,
            written: if all { 2 } else { 1 },
            places: 2,
            all,
        };
        drop(route::<Gpg>(&mut state, Msg::Backups(vec![backup]), &cx));
        for press in [Press::Sign, Press::Renew] {
            assert_eq!(
                Gpg::refuses(&state, &Msg::Press(press), &cx.view),
                waits.then_some(Refusal::WaitsForBackup)
            );
        }
    }
}
