//! Which keys wait for their backup: what an open vault says of them, what a copy written ends,
//! and what a backup flow keeps (`main`'s `backup_hold_passphrases`).

use faraday_keys::vault::OpenVaults;
use faraday_vault::Record;
use faraday_vault::records::{BACKUP_PENDING, field, kind};

use super::vault_key_source::{place, vault_with, view_with};
use super::*;

/// An open vault that keeps [`WORDS`] with `passphrase`, its record saying the backup is pending.
fn pending(passphrase: Option<&str>) -> OpenVaults {
    let (mut store, vault) = vault_with(passphrase);
    let at = place(&store, vault);
    assert!(store.set_public(vault, at, field::KEY_FLAGS, &[BACKUP_PENDING]));
    store
}

fn add_with(state: &mut State, cx: &Ctx<'_>, n: u32, passphrase: &str) -> KeyId {
    let add = AddKey {
        key: KeyInput::Words(SecretText::of(WORDS)),
        passphrase: Some(SecretText::of(passphrase)),
    };
    match give(state, cx, n, Change::AddKey(add))
        .dones
        .into_iter()
        .next()
    {
        Some((_, Done::Session(session::Done::AddKey(Ok(key))))) => key,
        _ => panic!("the key was refused"),
    }
}

fn is_held(state: &State, key: KeyId) -> bool {
    state.key(key).is_some_and(|k| k.held)
}

/// What the runtime tells the session once a vault opened, was edited or closed.
fn told(state: &mut State, cx: &Ctx<'_>) {
    let gone = faraday_kernel::vaults::Changed::Nonces;
    let _ = Session::notice(state, &Notice::Shared(&Changed::Vaults(gone)), cx);
}

fn after_a_lock(state: &mut State, view: &TestView) -> State {
    let mut carried = Lockbox::empty();
    carry(state, &mut carried);
    state.at_lock();
    start(&mut carried, &view.ctx()).0
}

/// Invariant: A vault's record that says its backup is pending holds every key of its words, whichever passphrase the record stores and whether the key or the vault came first, and the keys stay held once the vault is closed.
/// Regression: Nothing reads the mark, so a key made here and saved in a vault before its backup was written signs after a restart (main 1f9ca48db).
/// Owner: app
#[test]
fn a_key_whose_vault_says_its_backup_is_pending_is_held() {
    let none = TestView::device().with_selftest_passed();
    let marked = view_with(pending(Some("one")));

    let mut state = started(&none);
    let early = add_words(&mut state, &none.ctx(), 1);
    assert!(!is_held(&state, early));
    told(&mut state, &marked.ctx());
    assert!(is_held(&state, early), "the key came before the vault");
    let late = add_with(&mut state, &marked.ctx(), 2, "two");
    let other = add_seed(&mut state, &marked.ctx(), 3, 7);
    assert!(is_held(&state, late), "the key came after the vault");
    assert!(!is_held(&state, other), "a key of other words");

    told(&mut state, &none.ctx());
    assert!(is_held(&state, early) && is_held(&state, late), "closed");
}

/// Invariant: A key a vault's plan names as waiting for its backup is held.
/// Regression: The plan's line is read by nothing, and the key signs before its backup is written.
/// Owner: app
#[test]
fn a_key_a_vaults_plan_names_as_held_is_held() {
    let (mut store, vault) = vault_with(None);
    let mut state = started(&TestView::device().with_selftest_passed());
    let none = TestView::device().with_selftest_passed();
    let key = add_words(&mut state, &none.ctx(), 1);
    let fp = faraday_bip::keys::Fingerprint(loaded_fingerprint(&state));
    let line = format!("held {fp}\n");
    store.insert(
        vault,
        Record::new(kind::PLAN).with(field::PLAN_ANSWERS, line.as_bytes()),
    );
    told(&mut state, &view_with(store).ctx());
    assert!(is_held(&state, key));
}

/// Invariant: A copy of a key with one passphrase releases it and the words alone, and no other passphrase of the same words; a vault's old mark does not hold a released key again, across a lock too.
/// Regression: Backing up one passphrase releases every key of its words, or the mark an open vault keeps for another passphrase holds the key whose copy is written (main 1f9ca48db).
/// Owner: app
#[test]
fn a_copy_of_one_passphrase_releases_it_and_the_words_alone_only() {
    let view = view_with(pending(None));
    let cx = view.ctx();
    let mut state = started(&view);
    let bare = add_words(&mut state, &cx, 1);
    let (one, two) = (
        add_with(&mut state, &cx, 2, "one"),
        add_with(&mut state, &cx, 3, "two"),
    );
    let _ = give(&mut state, &cx, 4, Change::Release(session::Release(one)));
    assert!(!is_held(&state, one) && !is_held(&state, bare));
    assert!(is_held(&state, two));

    let mut next = after_a_lock(&mut state, &view);
    let (one, two) = (
        add_with(&mut next, &cx, 5, "one"),
        add_with(&mut next, &cx, 6, "two"),
    );
    assert!(!is_held(&next, one) && is_held(&next, two));

    // Made here again: held until this key's own backup is done.
    let _ = give(&mut next, &cx, 7, Change::Hold(session::Hold(one)));
    assert!(is_held(&next, one));
}

/// Invariant: A key whose hold a backup flow keeps signs nothing until the flow releases it, across a lock too, and a vault's copy of it does not say its backup is pending.
/// Regression: The vaults a finished backup sealed say its key waits, and the restored key never signs; or a lock before the last stick makes the hold an ordinary one and the next seal writes the mark.
/// Owner: app
#[test]
fn a_hold_a_flow_keeps_is_not_one_a_copy_says() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let key = add_words(&mut state, &cx, 1);
    let free = add_seed(&mut state, &cx, 2, 7);
    let _ = give(&mut state, &cx, 3, Change::Hold(session::Hold(key)));
    assert!(state.hold_is_stored(key));
    let to_flow = Change::HoldToFlow(session::HoldToFlow(vec![key, free]));
    let _ = give(&mut state, &cx, 4, to_flow);
    assert!(is_held(&state, key) && !state.hold_is_stored(key));
    assert!(!is_held(&state, free), "a key not held is not held by it");

    let mut next = after_a_lock(&mut state, &view);
    let key = add_words(&mut next, &cx, 5);
    assert!(is_held(&next, key) && !next.hold_is_stored(key));
    let _ = give(&mut next, &cx, 6, Change::Release(session::Release(key)));
    assert!(!is_held(&next, key));
    let id = next.keys().all().next().map(|k| k.id).expect("the key");
    assert!(next.hold_of(id).copied);
}

/// Invariant: A backup whose every stick is written ends the hold it kept of a key that is not here: the key typed in after, a lock later too, is not held, nor by a vault's old mark; a hold no backup keeps, and one of another key, stay.
/// Regression: Only a key in the session was released, so one typed back after the last stick was written signed nothing until power-off.
/// Owner: app
#[test]
fn a_written_backup_releases_a_key_that_is_not_here() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    for by_flow in [true, false] {
        let mut state = started(&view);
        let key = add_words(&mut state, &cx, 1);
        let other = add_seed(&mut state, &cx, 2, 7);
        for held in [key, other] {
            let _ = give(&mut state, &cx, 3, Change::Hold(session::Hold(held)));
        }
        let to = if by_flow {
            vec![key, other]
        } else {
            vec![other]
        };
        let to_flow = Change::HoldToFlow(session::HoldToFlow(to));
        let _ = give(&mut state, &cx, 4, to_flow);
        let fp = state.key(key).expect("the key").fingerprint;

        let mut away = after_a_lock(&mut state, &view);
        let release = Change::ReleaseAway(session::ReleaseAway(vec![fp]));
        let _ = give(&mut away, &cx, 5, release);
        let marked = view_with(pending(None));
        let mut next = after_a_lock(&mut away, &marked);
        let key = add_words(&mut next, &marked.ctx(), 6);
        let other = add_seed(&mut next, &marked.ctx(), 7, 7);
        assert_eq!(is_held(&next, key), !by_flow);
        assert!(is_held(&next, other));
    }
}

/// Invariant: A backup flow that takes the holds again before its next lock has the vaults told of a key whose copy is written already, so that a vault opened since says no more that it waits; the key is not held by it, and a key that never waited is not told.
/// Regression: Only a key held then was told, so a vault added to the backup after its sticks were written kept an old mark, and a key restored from it signed nothing.
/// Owner: app
#[test]
fn holds_taken_again_reach_a_key_whose_copy_is_written() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let key = add_words(&mut state, &cx, 1);
    let free = add_seed(&mut state, &cx, 2, 7);
    let _ = give(&mut state, &cx, 3, Change::Hold(session::Hold(key)));
    let _ = give(&mut state, &cx, 4, Change::Release(session::Release(key)));
    let again = Change::HoldToFlow(session::HoldToFlow(vec![key, free]));
    let fx = give(&mut state, &cx, 5, again);
    let told: Vec<KeyId> = fx
        .outs
        .iter()
        .filter_map(|o| match o {
            crate::Out::Shared(Changed::Session(session::Changed::HeldByFlow(k))) => Some(*k),
            _ => None,
        })
        .collect();
    assert_eq!(told, [key]);
    assert!(!is_held(&state, key));
}
