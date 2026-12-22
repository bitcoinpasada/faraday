//! What this computer has free, told to the open vaults (`docs/VAULT.md` §2): a count or a seal that
//! would take more is refused with what it needs, and nothing is half done.

use faraday_app_test::{Seen, TestView, answer, seen};
use faraday_kernel::vaults::{
    Change, Close, Closed, Done as VaultDone, Plan, PlanChange, PlanRefusal, Put, PutRefusal, Read,
};
use faraday_kernel::{AnyChange, ChangeId, Ctx, Done, FactsChanged, Feature, Notice, route};
use faraday_port::Answer;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use super::{opened_of, plan_save, plan_wallet, start};
use crate::{Msg, Out, State, Vaults};

/// Sends `msg`, and answers each reading of what is free it leads to with `free`; what the update
/// of `msg` itself gave, and what those of the answers did.
fn send(state: &mut State, msg: Msg, free: Option<u32>, cx: &Ctx<'_>) -> Vec<Seen<Msg, Out>> {
    let mut all = vec![seen(route::<Vaults>(state, msg, cx))];
    let mut at = 0;
    while at < all.len() {
        for ask in core::mem::take(&mut all[at].asks) {
            let told = answer(ask, Answer::Memory(free));
            all.push(seen(route::<Vaults>(state, told, cx)));
        }
        at += 1;
        assert!(at < 9, "an answer asks for no further reading");
    }
    all
}

fn given(n: u32, change: Change) -> Msg {
    Msg::Given(ChangeId { generation: 0, n }, AnyChange::Vaults(change))
}

fn note(state: &State, n: u32) -> Msg {
    given(
        n,
        Change::Put(Put {
            vault: Some(state.open.each()[0].id),
            record: Record::new(kind::NOTE).with(field::NOTE, b"in the drawer"),
            also: false,
        }),
    )
}

fn put_done(all: &[Seen<Msg, Out>]) -> Option<&Result<(), PutRefusal>> {
    all.iter()
        .flat_map(|fx| &fx.dones)
        .find_map(|(_, d)| match d {
            Done::Vaults(VaultDone::Put(r)) => Some(r),
            _ => None,
        })
}

/// Invariant: a record whose room takes a count that this computer has no memory free to make is refused as short of memory, with the MiB needed and the vault left as it was; the next try goes by what is free by then.
/// Regression: nothing told the store what is free, so the count was made whatever it took; or one short reading was kept, and the vault took nothing more.
/// Owner: app
#[test]
fn a_put_that_memory_is_too_short_to_count_is_refused_and_changes_nothing() {
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let mut state = start(&view);
    let opened = Msg::Opened(Box::new(opened_of("a.kdbx", 1, 1)));
    let _ = send(&mut state, opened, Some(0), &cx);
    let id = state.open.each()[0].id;
    // Past the ceiling by the bound, so that only a count can say.
    state.open.store.lower_limit(1);

    let msg = note(&state, 10);
    let all = send(&mut state, msg, Some(4000), &cx);
    assert!(matches!(put_done(&all), Some(Err(PutRefusal::Short(mib))) if *mib > 0));
    assert_eq!(state.open.store.records(id).of(kind::NOTE).count(), 0);
    assert!(state.unsealed().is_empty());

    let msg = note(&state, 11);
    let all = send(&mut state, msg, Some(4000), &cx);
    assert!(matches!(put_done(&all), Some(Err(PutRefusal::NoRoom))));
}

/// Invariant: a backup plan whose room takes a count that this computer has no memory free to make is refused as short of memory, with the MiB needed, never as a full vault, and nothing is written.
/// Regression: a plan save took every answer but "fits" as a full vault, and sent the person to make room in a vault that had it.
/// Owner: app
#[test]
fn a_plan_that_memory_is_too_short_to_count_is_not_said_to_find_the_vault_full() {
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let mut state = start(&view);
    let opened = Msg::Opened(Box::new(opened_of("a.kdbx", 1, 1)));
    let _ = send(&mut state, opened, Some(0), &cx);
    let id = state.open.each()[0].id;
    state.open.store.lower_limit(1);

    let (policy, shape) = plan_wallet();
    let save = PlanChange::Save(Box::new(plan_save(&policy, &shape, vec![id])));
    let all = send(
        &mut state,
        given(10, Change::Plan(Plan(Box::new(save)))),
        Some(0),
        &cx,
    );
    let told = all
        .iter()
        .flat_map(|fx| &fx.dones)
        .find_map(|(_, d)| match d {
            Done::Vaults(VaultDone::Plan(r)) => Some(r),
            _ => None,
        });
    assert!(matches!(told, Some(Err(PlanRefusal::Short(mib))) if *mib > 0));
    assert_eq!(state.open.store.records(id).of(kind::PLAN).count(), 0);
    assert!(state.unsealed().is_empty());
}

/// Invariant: a lock, the person's or the idle timer's, reads what is free as each vault's seal starts: where the seal needs more, nothing is drawn or sealed, the lock stops, and the vault stays open with its changes; a person's names it with what it needs. Where the computer does not say, the vault is sealed.
/// Regression: a seal began whatever was free, and one that ran out of memory half way ended the app and every open vault's changes with it.
/// Owner: app
#[test]
fn a_lock_seals_nothing_where_memory_is_too_short_and_keeps_the_changes() {
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    for (idle, free, stops) in [
        (false, Some(150), true),
        (true, Some(150), true),
        (false, None, false),
    ] {
        let mut state = start(&view);
        let opened = Msg::Opened(Box::new(opened_of("a.kdbx", 1, 1)));
        let _ = send(&mut state, opened, Some(4000), &cx);
        let id = state.open.each()[0].id;
        let msg = note(&state, 10);
        let all = send(&mut state, msg, Some(4000), &cx);
        assert!(matches!(put_done(&all), Some(Ok(()))));

        let close = given(11, Change::Close(Close { seal: true, idle }));
        let all = send(&mut state, close, free, &cx);
        let drawn: usize = all.iter().map(|fx| fx.changes.len()).sum();
        let stopped = all
            .iter()
            .flat_map(|fx| &fx.dones)
            .any(|(_, d)| matches!(d, Done::Vaults(VaultDone::Close(Closed::Stopped))));
        assert_eq!((stopped, drawn), (stops, usize::from(!stops)));
        assert_eq!(state.open.store.records(id).of(kind::NOTE).count(), 1);
        assert_eq!(state.unsealed().len(), 1);
        let _ = seen(Vaults::notice(
            &mut state,
            &Notice::Facts(FactsChanged::Time),
            &cx,
        ));
        // 64 MiB of Argon2id's and the app's 100.
        let named: Vec<Option<u32>> = state.lock_blocks().iter().map(|b| b.short).collect();
        let said = if stops && !idle {
            vec![Some(164)]
        } else {
            Vec::new()
        };
        assert_eq!(named, said);
    }
}

/// Invariant: an idle lock that finds too little memory free for a vault's newly chosen memory step seals the vault at the step its file has, and the lock goes on.
/// Regression: the reading of what is free stopped the idle lock before the step was dropped, and the vault stayed open with no one there.
/// Owner: app
#[test]
fn an_idle_lock_short_of_memory_for_a_new_step_seals_at_the_files_own() {
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let mut state = start(&view);
    let opened = Msg::Opened(Box::new(opened_of("a.kdbx", 1, 1)));
    let _ = send(&mut state, opened, Some(4000), &cx);
    let id = state.open.each()[0].id;
    let msg = note(&state, 9);
    let _ = send(&mut state, msg, Some(4000), &cx);
    assert_eq!(state.open.store.set_step(id, 1024 * 1024), Some(true));

    let close = Change::Close(Close {
        seal: true,
        idle: true,
    });
    let all = send(&mut state, given(10, close), Some(300), &cx);
    assert!(all.iter().all(|fx| fx.dones.is_empty()));
    assert_eq!(all.iter().map(|fx| fx.changes.len()).sum::<usize>(), 1);
    assert!(faraday_vault_seal::is_sealing(&state.seal, id));
    assert!(!state.open.store.has_step(id));
}
