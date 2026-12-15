//! A backup flow's **Copy the key** (`docs/BACKUP-FLOW.md` §15.8): a key an open vault holds,
//! copied by the vault owner into every vault given in one action, or into none.

use faraday_app_test::{Seen, TestView, seen};
use faraday_crypto::Zeroizing;
use faraday_kernel::vaults::{self, Change, EveryKey, PutEvery, PutEveryRefused, PutRefusal};
use faraday_kernel::{AnyChange, ChangeId, Ctx, Done, Feature};
use faraday_keys::gpg::create;
use faraday_keys::vault::{IntoRecord, VaultId};
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::tests::{kept_open_for_tests, start};
use crate::{Msg, Out, State, Vaults};

/// The GPG key the test copies, put into `v` as Make would have put it; its place there.
fn holds_key(state: &mut State, v: VaultId) -> usize {
    let made = create(
        &Zeroizing::new([5; 32]),
        &Zeroizing::new([6; 32]),
        1_700_000_000,
        Text::of("Test key <test@example.org>"),
        0,
    );
    #[expect(
        clippy::disallowed_methods,
        reason = "the test's key made leaves its guard here, once, as Make's Put into the vault it is made in would (docs/GPG-PAPERKEY.md §6)"
    )]
    let record = (&made.key).into_record();
    state
        .open
        .store
        .insert(v, record)
        .unwrap_or_else(|| unreachable!())
}

fn copy_every(
    state: &mut State,
    cx: &Ctx<'_>,
    from: VaultId,
    record: usize,
    vaults: Vec<VaultId>,
) -> (Result<(), PutEveryRefused>, Seen<Msg, Out>) {
    let mut fx = seen(Vaults::update(
        state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(Change::PutEvery(PutEvery {
                vaults,
                key: EveryKey::From {
                    vault: from,
                    record,
                },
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

/// Invariant: Copy the key puts a copy of the key one open vault holds into every vault given, and the vault it came from keeps its own.
/// Regression: a vault added after the lock had no way to take the key from a vault that holds it.
/// Owner: app
#[test]
fn the_key_is_copied_into_every_vault_given() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let a = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let b = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
    let c = kept_open_for_tests(&mut state, "c.kdbx", 9, 3);
    let at = holds_key(&mut state, a);
    let (answer, _) = copy_every(&mut state, &cx, a, at, vec![b, c]);
    assert_eq!(answer, Ok(()));
    assert_eq!(
        (keys_in(&state, a), keys_in(&state, b), keys_in(&state, c)),
        (1, 1, 1)
    );
    assert!(state.open.changed(b) && state.open.changed(c));
}

/// Invariant: where the last vault given already holds the key, no vault given takes it: the vault before it is left as it was, the vault that held it keeps its one copy, and the refusal names that vault.
/// Regression: a vault that held the GPG key already took a second copy of it, and the vaults before it kept theirs.
/// Owner: app
#[test]
fn a_vault_that_refuses_the_copy_leaves_it_in_none() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let a = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let b = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
    let c = kept_open_for_tests(&mut state, "c.kdbx", 9, 3);
    let at = holds_key(&mut state, a);
    let _ = holds_key(&mut state, c);
    let (answer, _) = copy_every(&mut state, &cx, a, at, vec![b, c]);
    // Refused as a put of a key the vault holds is refused.
    let holds = crate::update::put_refusal(&state, c, faraday_vault_contents::EditRefused::Holds);
    assert_eq!(
        answer,
        Err(PutEveryRefused {
            vault: state.open.label_of(c).unwrap_or_default(),
            why: holds,
        })
    );
    assert_eq!(
        (keys_in(&state, a), keys_in(&state, b), keys_in(&state, c)),
        (1, 0, 1)
    );
    assert!(!state.open.changed(b));
}

/// Invariant: a copy named from a record that is not a GPG key or Secure Boot keys is refused as no vault, naming the vault it was to come from, and no vault takes anything.
/// Regression: Copy the key copied whatever record its place named, a seed or a note among them.
/// Owner: app
#[test]
fn a_copy_of_another_record_is_refused() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let a = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let b = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
    let note = state
        .open
        .store
        .insert(a, Record::new(kind::NOTE).with(field::NOTE, b"a note"))
        .unwrap_or_else(|| unreachable!());
    let before = state.open.store.records(b).len();
    let (answer, _) = copy_every(&mut state, &cx, a, note, vec![b]);
    assert_eq!(
        answer,
        Err(PutEveryRefused {
            vault: state.open.label_of(a).unwrap_or_default(),
            why: PutRefusal::NoVault,
        })
    );
    assert_eq!(state.open.store.records(b).len(), before);
}
