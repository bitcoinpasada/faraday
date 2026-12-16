//! The vaults a backup flow's plan let go of after its key was made (`docs/BACKUP-FLOW.md` §4,
//! "Removing a place"; `main`'s `flow_tidy`): the key is taken out of each, or a vault that held
//! nothing else is closed; never where a key or an item would be lost.

use faraday_app_test::{Seen, TestView, seen};
use faraday_crypto::Zeroizing;
use faraday_kernel::session::Change as SessionChange;
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{self, Change, LetGo, LetGoVault};
use faraday_kernel::{AnyChange, ChangeId, Ctx, Done, Feature, FileId, Top};
use faraday_keys::gpg::create;
use faraday_keys::vault::{IntoRecord, VaultId};
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::kind;

use crate::tests::{kept_open_for_tests, opened_of, start};
use crate::{Msg, Out, State, Vaults};

/// The flow's GPG key put into `v`, as its Make put it there; its place.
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

/// An entry of the person's own put into `v`.
fn holds_entry(state: &mut State, v: VaultId) {
    let entry = Record::new(kind::ENTRY).with(1, b"Mail");
    assert!(state.open.store.insert(v, entry).is_some());
}

/// The plan lets vault `v` go, the key still at `record` in `kept_in`.
fn let_go(
    state: &mut State,
    cx: &Ctx<'_>,
    v: VaultId,
    existing: bool,
    (kept_in, record): (VaultId, usize),
) -> Seen<Msg, Out> {
    let id = state.open.store.vault_id(v).expect("an open vault");
    let ask = LetGo {
        vaults: vec![LetGoVault { id, existing }],
        kept_in,
        record,
    };
    let given = Msg::Given(
        ChangeId {
            generation: 0,
            n: 1,
        },
        AnyChange::Vaults(Change::LetGo(ask)),
    );
    let fx = seen(Vaults::update(state, given, cx));
    assert!(matches!(
        fx.dones.first(),
        Some((_, Done::Vaults(vaults::Done::LetGo(()))))
    ));
    fx
}

fn keys_in(state: &State, v: VaultId) -> usize {
    state.open.store.records(v).of(kind::GPG).count()
}

fn is_open(state: &State, v: VaultId) -> bool {
    state.open.each().iter().any(|o| o.id == v)
}

fn told(fx: &Seen<Msg, Out>, is: impl Fn(&vaults::Changed) -> bool) -> bool {
    fx.outs
        .iter()
        .any(|o| matches!(o, Top::Shared(Changed::Vaults(c)) if is(c)))
}

/// Invariant: An existing vault the plan lets go of loses the key and nothing else, stays open, counts as changed and is told changed; so does the plan's own vault where the person keeps something else in it. The vault of the plan keeps the key.
/// Regression: The vault kept the key, so a lock sealed a copy of it into a vault the person had taken out of its backup.
/// Owner: app
#[test]
fn the_key_is_taken_out_and_the_rest_stays() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    for existing in [true, false] {
        let mut state = start(&view);
        let a = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
        let b = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
        let at = holds_key(&mut state, a);
        holds_key(&mut state, b);
        if !existing {
            holds_entry(&mut state, b);
        }
        let before = state.open.store.records(b).len();
        let fx = let_go(&mut state, &cx, b, existing, (a, at));
        assert!(is_open(&state, b));
        assert_eq!((keys_in(&state, a), keys_in(&state, b)), (1, 0));
        assert_eq!(state.open.store.records(b).len(), before - 1);
        assert!(state.open.changed(b) && !state.open.changed(a));
        assert!(told(
            &fx,
            |c| matches!(c, vaults::Changed::Edited(v) if *v == b)
        ));
    }
}

/// Invariant: The plan's own vault that holds only the key is closed, and the file of it in the Outbox goes; another vault's file stays.
/// Regression: A vault made for the plan and taken out of it stayed open, and its file with the key in it stayed in the Outbox.
/// Owner: app
#[test]
fn the_plans_own_vault_with_only_the_key_is_closed() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_outbox_vault("a.kdbx")
        .with_outbox_vault("b.kdbx");
    let cx = view.ctx();
    let mut state = start(&view);
    let files: Vec<FileId> = cx.view.session.outbox().iter().map(|f| f.id).collect();
    let mut open = Vec::new();
    for (n, vault) in [(0u8, 7u8), (1, 8)] {
        let mut opened = opened_of("x.kdbx", vault, u32::from(n));
        opened.sha = Some(faraday_crypto::sha256(&[n]));
        let _ = seen(Vaults::update(
            &mut state,
            Msg::Opened(Box::new(opened)),
            &cx,
        ));
        let read = Msg::FileHashed(files[usize::from(n)], Ok(Bytes::new(vec![n])));
        let _ = seen(Vaults::update(&mut state, read, &cx));
        open.push(state.open.each().last().expect("it is open").id);
    }
    let (a, b) = (open[0], open[1]);
    let at = holds_key(&mut state, a);
    holds_key(&mut state, b);
    let fx = let_go(&mut state, &cx, b, false, (a, at));
    assert!(!is_open(&state, b) && is_open(&state, a));
    assert!(told(
        &fx,
        |c| matches!(c, vaults::Changed::Closed(v) if *v == b)
    ));
    let removed: Vec<FileId> = fx
        .changes
        .into_iter()
        .filter_map(|c| match faraday_app_test::changed(c) {
            (AnyChange::Session(SessionChange::RemoveFile(r)), _) => Some(r.0),
            _ => None,
        })
        .collect();
    assert_eq!(removed, [files[1]]);
}

/// Invariant: Nothing is taken out or closed where the vault named as keeping the key does not hold it: the last copy stays.
/// Regression: A plan edit could take the key out of the only open vault that held it.
/// Owner: app
#[test]
fn the_last_vault_with_the_key_keeps_it() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let a = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let b = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
    let at = holds_key(&mut state, b);
    for kept in [(a, 0), (b, at)] {
        let _ = let_go(&mut state, &cx, b, false, kept);
        assert!(is_open(&state, b));
        assert_eq!(keys_in(&state, b), 1);
    }
}

/// Invariant: A key the person moved into the vault, and not sealed there yet, stays in it; with another item moved there the vault is not closed, and only the key leaves.
/// Regression: The vault was closed unsealed, and the item moved into it was in no file and no vault.
/// Owner: app
#[test]
fn an_item_moved_there_is_not_lost() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    for key_moved in [true, false] {
        let mut state = start(&view);
        let a = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
        let b = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
        let c = kept_open_for_tests(&mut state, "c.kdbx", 9, 3);
        let at = holds_key(&mut state, a);
        let moved = if key_moved {
            holds_key(&mut state, c)
        } else {
            holds_key(&mut state, b);
            holds_entry(&mut state, c);
            state.open.store.records(c).len() - 1
        };
        let record = state
            .open
            .store
            .stage(c, moved, &[], false)
            .expect("the item is copied");
        let edit = faraday_vault_contents::Edit::Move {
            to: b,
            at: moved,
            version: state.open.store.version(c),
            record,
        };
        let _ = seen(crate::update::edit_vault(&mut state, c, edit, &cx));
        let before = state.open.store.records(b).len();
        let _ = let_go(&mut state, &cx, b, false, (a, at));
        assert!(is_open(&state, b));
        assert_eq!(keys_in(&state, b), usize::from(key_moved));
        assert_eq!(
            state.open.store.records(b).len(),
            before - usize::from(!key_moved)
        );
    }
}
