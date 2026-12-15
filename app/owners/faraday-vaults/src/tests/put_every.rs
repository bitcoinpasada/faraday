//! A backup flow's **Make** (`docs/BACKUP-FLOW.md` §4.4): the key made written into every vault
//! given in one action, or into none.

use faraday_app_test::{Seen, TestView, seen};
use faraday_crypto::Zeroizing;
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{
    self, Change, Close, EveryKey, PutEvery, PutEveryRefused, PutRefusal,
};
use faraday_kernel::{AnyChange, ChangeId, Ctx, Done, Feature, Top};
use faraday_keys::gpg::create;
use faraday_keys::vault::{MadeKey, VaultId};
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::tests::{kept_open_for_tests, start};
use crate::{Msg, Out, State, Vaults};

/// A GPG key made for the test: what the flow's Make hands the vault owner.
fn made() -> MadeKey {
    create(
        &Zeroizing::new([3; 32]),
        &Zeroizing::new([4; 32]),
        1_700_000_000,
        Text::of("Test key <test@example.org>"),
        0,
    )
    .key
}

fn put_every(
    state: &mut State,
    cx: &Ctx<'_>,
    n: u32,
    vaults: Vec<VaultId>,
) -> (Result<(), PutEveryRefused>, Seen<Msg, Out>) {
    let mut fx = seen(Vaults::update(
        state,
        Msg::Given(
            ChangeId { generation: 0, n },
            AnyChange::Vaults(Change::PutEvery(PutEvery {
                vaults,
                key: EveryKey::Made(made()),
            })),
        ),
        cx,
    ));
    let Some((_, Done::Vaults(vaults::Done::PutEvery(answer)))) = fx.dones.drain(..).next() else {
        panic!("every PutEvery is answered once")
    };
    (answer, fx)
}

fn keys_in(state: &State, v: VaultId) -> usize {
    state.open.store.records(v).of(kind::GPG).count()
}

fn told(fx: &Seen<Msg, Out>, v: VaultId) -> bool {
    fx.outs
        .iter()
        .any(|o| matches!(o, Top::Shared(Changed::Vaults(vaults::Changed::Edited(w))) if *w == v))
}

/// Invariant: Make's key goes into every open vault given, each told changed, in one action.
/// Regression: the backup flow had no way to write a key made into more than one vault at once.
/// Owner: app
#[test]
fn the_key_made_goes_into_every_vault_given() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let a = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let b = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
    let (answer, fx) = put_every(&mut state, &cx, 1, vec![a, b, a]);
    assert_eq!(answer, Ok(()));
    assert_eq!((keys_in(&state, a), keys_in(&state, b)), (1, 1));
    assert!(state.open.changed(a) && state.open.changed(b));
    assert!(told(&fx, a) && told(&fx, b));
}

/// Invariant: where the last vault given has no room, the copy each vault before it took is taken back: the key is in none, no vault is left changed or told changed, and the refusal names the vault that had no room.
/// Regression: a Make whose write failed in one vault left the key in the vaults written before it.
/// Owner: app
#[test]
fn a_vault_with_no_room_leaves_the_key_in_none() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let a = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let b = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
    // Vault b holds forty notes; the ceiling of both is lowered to just above what b holds, above
    // a with the key, so b as it is can still be written, a takes the key and b has no room
    // for it.
    for _ in 0..40 {
        let note = vec![b'x'; 1024];
        assert!(
            state
                .open
                .store
                .insert(b, Record::new(kind::NOTE).with(field::NOTE, &note))
                .is_some()
        );
    }
    // Under a ceiling below its bound, b is counted exactly (the bound errs high).
    state.open.store.lower_limit(1);
    let held = state.open.store.records(b).counted(cx.compute);
    assert!(
        held.is_some_and(|n| n != usize::MAX),
        "b can be written as it is"
    );
    state.open.store.lower_limit(held.unwrap_or_default() + 16);
    let before = state.open.store.records(a).len();
    let (answer, fx) = put_every(&mut state, &cx, 1, vec![a, b]);
    assert_eq!(
        answer,
        Err(PutEveryRefused {
            vault: state.open.label_of(b).unwrap_or_default(),
            why: PutRefusal::NoRoom,
        })
    );
    assert_eq!(state.open.store.records(a).len(), before);
    assert_eq!((keys_in(&state, a), keys_in(&state, b)), (0, 0));
    assert!(!state.open.changed(a));
    assert!(!told(&fx, a) && !told(&fx, b));
}

/// Invariant: a vault given that is not open refuses as no vault, before any vault is written.
/// Regression: a Make whose plan named a vault no longer open wrote the key into the open ones.
/// Owner: app
#[test]
fn a_vault_not_open_leaves_the_key_in_none() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut other = start(&view);
    let _ = kept_open_for_tests(&mut other, "a.kdbx", 7, 1);
    let gone = kept_open_for_tests(&mut other, "b.kdbx", 8, 2);
    let mut state = start(&view);
    let a = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    assert!(!state.open.store.ids().any(|v| v == gone));
    let (answer, _) = put_every(&mut state, &cx, 1, vec![a, gone]);
    assert!(matches!(
        answer,
        Err(PutEveryRefused {
            why: PutRefusal::NoVault,
            ..
        })
    ));
    assert_eq!(keys_in(&state, a), 0);
    let (answer, _) = put_every(&mut state, &cx, 2, Vec::new());
    assert!(matches!(
        answer,
        Err(PutEveryRefused {
            why: PutRefusal::NoVault,
            ..
        })
    ));
}

/// Invariant: a Make arriving while a lock is sealing is refused as unwritable, and no vault takes the key.
/// Regression: a key written while the lock sealed was answered saved and wiped unsealed.
/// Owner: app
#[test]
fn a_make_during_a_lock_leaves_the_key_in_none() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_seeded()
        .with_answers(faraday_kernel::session::ANSWER_POOL);
    let cx = view.ctx();
    let mut state = start(&view);
    let a = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let b = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
    state.open.edited(a);
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(Change::Close(Close {
                seal: true,
                idle: false,
            })),
        ),
        &cx,
    ));
    assert!(state.seal.sealing());
    let (answer, _) = put_every(&mut state, &cx, 2, vec![a, b]);
    assert!(matches!(
        answer,
        Err(PutEveryRefused {
            why: PutRefusal::Unwritable,
            ..
        })
    ));
    assert_eq!((keys_in(&state, a), keys_in(&state, b)), (0, 0));
}
