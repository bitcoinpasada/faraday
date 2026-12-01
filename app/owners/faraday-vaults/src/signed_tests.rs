//! The vault owner's signed amounts (03 §7.7).

use faraday_app_test::{TestView, seen};
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{self, Before, Change, Close, NoteAmounts, SignedAmounts};
use faraday_kernel::{AnyChange, AtLock, ChangeId, Feature, Top};
use faraday_keys::vault::VaultId;
use faraday_vault::records::kind;
use faraday_vault_seal::amounts;

use crate::tests::{opened_of, start};
use crate::{Msg, State, Vaults};

type Seen = faraday_app_test::Seen<Msg, Top>;

fn settings(on: bool) -> faraday_kernel::settings::Settings {
    faraday_kernel::settings::Settings {
        seal_amounts: on,
        ..Default::default()
    }
}

fn given(state: &mut State, cx: &faraday_kernel::Ctx<'_>, change: Change) -> Seen {
    seen(Vaults::update(
        state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(change),
        ),
        cx,
    ))
}

/// A transaction noted as signed with these amounts; the answer is `()` whatever came of it.
fn note(state: &mut State, cx: &faraday_kernel::Ctx<'_>, tx: u8, amounts: &[u64]) {
    let fx = given(
        state,
        cx,
        Change::NoteAmounts(NoteAmounts {
            tx: [tx; 32],
            amounts: amounts.to_vec(),
        }),
    );
    assert_eq!(fx.dones.len(), 1);
}

fn open(
    state: &mut State,
    cx: &faraday_kernel::Ctx<'_>,
    name: &str,
    vault: u8,
    file: u32,
) -> VaultId {
    let _ = seen(Vaults::update(
        state,
        Msg::Opened(Box::new(opened_of(name, vault, file))),
        cx,
    ));
    state
        .open
        .each()
        .last()
        .map(|o| o.id)
        .unwrap_or_else(|| unreachable!())
}

fn written(state: &State, id: VaultId) -> Vec<SignedAmounts> {
    amounts::read(&state.open.store, id)
}

fn sealing_close(state: &mut State, cx: &faraday_kernel::Ctx<'_>) {
    let _ = given(
        state,
        cx,
        Change::Close(Close {
            seal: true,
            idle: false,
        }),
    );
}

fn choices(state: &mut State, cx: &faraday_kernel::Ctx<'_>) {
    let _ = seen(Vaults::notice(
        state,
        &faraday_kernel::Notice::Shared(&Changed::Settings(
            faraday_kernel::settings::Changed::Choices,
        )),
        cx,
    ));
}

fn refused(state: &State, tx: u8, amounts: &[u64]) -> Option<Before> {
    vaults::Read::amounts(state).refused(&[tx; 32], amounts)
}

/// Invariant: a transaction signed here is read back, with the amounts it stated, after a sealing lock and the vault opened again, and the same transaction stating other amounts is then refused.
/// Regression: the amounts lived only in memory, so a transaction shown with other amounts after a lock was signed twice (the two-round attack).
/// Owner: app
#[test]
fn a_noted_transaction_is_refused_with_other_amounts_after_a_seal_and_a_reopen() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    note(&mut state, &cx, 9, &[5000, 700]);
    // Refused here, with the same amounts and another transaction let through.
    assert_eq!(refused(&state, 9, &[5000, 701]), Some(Before::Here));
    assert_eq!(refused(&state, 9, &[5000, 700]), None);
    assert_eq!(refused(&state, 8, &[1]), None);
    // The vault is changed by the note alone: the Lock sheet asks about it.
    assert!(state.open.changed(id));
    sealing_close(&mut state, &cx);
    let kept = written(&state, id);
    assert_eq!(kept.len(), 1);
    // A later session: the same vault read again from its records.
    let mut later = start(&view);
    assert!(crate::update::keep(&mut later, opened_of("a.kdbx", 7, 1)).is_ok());
    let id = later
        .open
        .each()
        .last()
        .map(|o| o.id)
        .unwrap_or_else(|| unreachable!());
    for e in &kept {
        later.open.store.insert(id, amounts::record_of(e));
    }
    crate::signed::opened(&mut later, true, id);
    assert_eq!(refused(&later, 9, &[5000, 701]), Some(Before::Vault(id)));
    assert_eq!(refused(&later, 9, &[5000, 700]), None);
    assert_eq!(
        vaults::Read::amounts(&later).signed(&[9; 32]),
        Some((vec![5000, 700], Before::Vault(id)))
    );
}

/// Invariant: with the setting off nothing is read, noted, compared or written, and what waited before it was turned off is written at the next seal once it is on again.
/// Regression: the memory compared and wrote with the setting off, so a person who turned it off still had amounts written into their vault, or refused for a record they chose not to keep.
/// Owner: app
#[test]
fn with_the_setting_off_nothing_is_compared_or_written_and_what_waited_is_kept() {
    let (on, off) = (settings(true), settings(false));
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &on;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    note(&mut state, &cx, 9, &[10]);
    cx.view.settings = &off;
    choices(&mut state, &cx);
    assert_eq!(refused(&state, 9, &[11]), None);
    assert_eq!(vaults::Read::amounts(&state).signed(&[9; 32]), None);
    // Nothing more is noted, and a sealing lock writes nothing of what waits.
    note(&mut state, &cx, 8, &[20]);
    sealing_close(&mut state, &cx);
    assert!(written(&state, id).is_empty());
    assert_eq!(vaults::Read::amounts(&state).remembered(), 1);
    // On again: compared again, and written at the next seal.
    cx.view.settings = &on;
    choices(&mut state, &cx);
    assert_eq!(refused(&state, 9, &[11]), Some(Before::Here));
    assert_eq!(refused(&state, 8, &[21]), None);
    sealing_close(&mut state, &cx);
    assert_eq!(written(&state, id).len(), 1);
}

/// Invariant: a vault locked alone from its card is sealed holding the signed amounts noted before, so the next session finds them.
/// Regression: only the lock of every vault wrote what waited, so a vault locked alone from its card was sealed without the noted amounts and the next session signed the transaction again with other amounts.
/// Owner: app
#[test]
fn a_vault_locked_alone_gets_the_signed_amounts_that_wait() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    note(&mut state, &cx, 9, &[10]);
    assert!(written(&state, id).is_empty());
    let _ = crate::lock_one(&mut state, id, &cx);
    assert_eq!(written(&state, id).len(), 1);
}

/// Invariant: the first amounts a transaction was signed with stay: a second note of it, or a seal, never replaces what the memory or the vault holds, so the refusal keeps comparing against the first signature.
/// Regression: a later note replaced the first, so a coordinator that got one signature then showed other amounts twice was refused only once.
/// Owner: app
#[test]
fn the_first_amounts_stay_and_a_vault_record_is_never_replaced() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    state.open.store.insert(
        id,
        amounts::record_of(&SignedAmounts {
            tx: [9; 32],
            amounts: vec![1],
        }),
    );
    note(&mut state, &cx, 9, &[2]);
    note(&mut state, &cx, 8, &[3]);
    note(&mut state, &cx, 8, &[4]);
    sealing_close(&mut state, &cx);
    let mut kept = written(&state, id);
    kept.sort_by_key(|e| e.tx);
    assert_eq!(
        kept,
        vec![
            SignedAmounts {
                tx: [8; 32],
                amounts: vec![3]
            },
            SignedAmounts {
                tx: [9; 32],
                amounts: vec![1]
            },
        ]
    );
    assert_eq!(state.open.store.records(id).of(kind::AMOUNTS).count(), 2);
}

/// Invariant: a vault closed lets go of what was read from it, and a lock leaves nothing held.
/// Regression: a closed vault's amounts stayed compared against, refusing a transaction for a vault no longer open, and a lock kept them in the session.
/// Owner: app
#[test]
fn a_closed_vault_and_a_lock_let_the_signed_amounts_go() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    state.open.store.insert(
        id,
        amounts::record_of(&SignedAmounts {
            tx: [9; 32],
            amounts: vec![1],
        }),
    );
    crate::signed::opened(&mut state, true, id);
    assert_eq!(refused(&state, 9, &[2]), Some(Before::Vault(id)));
    note(&mut state, &cx, 8, &[3]);
    // The seal ended the vault and closed it in the store.
    state.open.store.close(id);
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Seal(faraday_vault_seal::Msg::Put(Ok(
            faraday_kernel::FileId::minted(0),
        ))),
        &cx,
    ));
    assert_eq!(refused(&state, 9, &[2]), None);
    // What waits stays until the lock, which empties it.
    assert_eq!(refused(&state, 8, &[4]), Some(Before::Here));
    assert!(state.holds().session);
    state.at_lock();
    assert!(!state.holds().session);
    assert_eq!(refused(&state, 8, &[4]), None);
}
