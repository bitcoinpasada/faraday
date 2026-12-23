//! What this computer has free, told to the open vaults (`docs/VAULT.md` §2): a count or a seal that
//! would take more is refused with what it needs, and nothing is half done.

use faraday_app_test::{Seen, TestView, answer, seen};
use faraday_kernel::vaults::{
    Change, Close, Closed, Done as VaultDone, Plan, PlanChange, PlanRefusal, Put, PutRefusal, Read,
};
use faraday_kernel::{
    AnyChange, Carried, ChangeId, Ctx, Done, FactsChanged, Feature, FileId, Notice, route, session,
};
use faraday_keys::vault::{OpenVaults, SEAL_RANDOM_LEN};
use faraday_port::Answer;
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};
use faraday_vault_seal::Msg as SealMsg;

use super::{opened_at, plan_save, plan_wallet, start};
use crate::{Msg, Out, State, Vaults};

/// A vault sealed at 64 MiB, whose need the figures below are, in one pass.
fn opened_of(name: &str, vault: u8, file: u32) -> faraday_vault_unlock::Opened {
    let cost = faraday_vault::Cost {
        memory_kib: 64 * 1024,
        passes: 1,
        lanes: 1,
    };
    opened_at(name, vault, file, cost)
}

/// Sends `msg` and all it leads to, each reading of what is free answered with what `by` says of
/// the state then; what every update gave, that of `msg` first.
fn send_by(
    state: &mut State,
    msg: Msg,
    by: &dyn Fn(&State) -> Option<u32>,
    cx: &Ctx<'_>,
) -> Vec<Seen<Msg, Out>> {
    let mut all = vec![seen(route::<Vaults>(state, msg, cx))];
    let mut at = 0;
    while at < all.len() {
        let mut next = core::mem::take(&mut all[at].thens);
        for ask in core::mem::take(&mut all[at].asks) {
            next.push(answer(ask, Answer::Memory(by(state))));
        }
        for m in next {
            all.push(seen(route::<Vaults>(state, m, cx)));
        }
        at += 1;
        assert!(at < 30, "an answer asks for no further reading");
    }
    all
}

/// [`send_by`] with `free` MiB free throughout.
fn send(state: &mut State, msg: Msg, free: Option<u32>, cx: &Ctx<'_>) -> Vec<Seen<Msg, Out>> {
    send_by(state, msg, &|_| free, cx)
}

/// Whether the lock's `Close` was answered, and as stopped.
fn closed(all: &[Seen<Msg, Out>]) -> Option<bool> {
    all.iter()
        .flat_map(|fx| &fx.dones)
        .find_map(|(_, d)| match d {
            Done::Vaults(VaultDone::Close(c)) => Some(matches!(c, Closed::Stopped)),
            _ => None,
        })
}

/// A sealing lock to its end, the session and the worker answering as they do: the vaults' files
/// it made, and whether it was stopped.
fn lock(
    state: &mut State,
    idle: bool,
    by: &dyn Fn(&State) -> Option<u32>,
    cx: &Ctx<'_>,
) -> (Vec<Vec<u8>>, bool) {
    let mut files = Vec::new();
    let close = given(90, Change::Close(Close { seal: true, idle }));
    let mut all = send_by(state, close, by, cx);
    loop {
        if let Some(stopped) = closed(&all) {
            return (files, stopped);
        }
        assert!(files.len() < 3, "the lock ends");
        let draw = Ok(Bytes::new(vec![9; SEAL_RANDOM_LEN + 64]));
        let drawn = send_by(state, Msg::Seal(SealMsg::Drawn(draw)), by, cx);
        for job in drawn.into_iter().flat_map(|fx| fx.jobs) {
            let (_, done) = faraday_app_test::work(job);
            for c in send_by(state, done, by, cx)
                .into_iter()
                .flat_map(|fx| fx.changes)
            {
                if let AnyChange::Session(session::Change::PutOutboxOver(p)) =
                    faraday_app_test::changed(c).0
                {
                    files.push(p.bytes.expose().to_vec());
                }
            }
        }
        let placed = session::Placed {
            file: FileId::minted(20),
            name: Text::of("a.kdbx"),
        };
        all = send_by(state, Msg::Seal(SealMsg::Put(Ok(placed))), by, cx);
    }
}

/// The step at place `k` of Memory, picked on the vault's page with plenty free.
fn pick_step(state: &mut State, k: usize, cx: &Ctx<'_>) {
    use faraday_vault_contents::{Msg as Contents, Press};
    for press in [Press::MemoryAsk, Press::MemoryStep(k)] {
        let _ = send(state, Msg::Contents(Contents::Press(press)), Some(4000), cx);
    }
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

/// Invariant: a backup plan whose room takes a count that this computer has no memory free to make is refused as short of memory, with the MiB needed and free, never as a full vault, and nothing is written.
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
    assert!(matches!(told, Some(Err(PlanRefusal::Short { need, free: Some(0) })) if *need > 0));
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

/// Invariant: an idle lock that finds too little memory free for the memory step picked in Memory seals the vault at the step its file has, whether or not anything else in it changed, and the Locked sheet is told.
/// Regression: the step was dropped before the vault was met again, so one with nothing else changed was closed unsealed and no one was told the step was not taken (main f65ef4ddc).
/// Owner: app
#[test]
fn an_idle_lock_short_of_memory_for_a_new_step_seals_at_the_files_own_and_says_so() {
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    for with_note in [false, true] {
        let mut state = start(&view);
        let opened = Msg::Opened(Box::new(opened_of("a.kdbx", 1, 1)));
        let _ = send(&mut state, opened, Some(4000), &cx);
        let id = state.open.each()[0].id;
        if with_note {
            let msg = note(&state, 9);
            let _ = send(&mut state, msg, Some(4000), &cx);
        }
        pick_step(&mut state, 4, &cx);
        assert!(state.open.store.has_step(id), "the step is picked");

        let (files, stopped) = lock(&mut state, true, &|_| Some(300), &cx);
        assert!(!stopped && files.len() == 1);
        let mut again = OpenVaults::default();
        let read = again.unlock(cx.compute, files[0].clone(), "abc");
        let (sealed, _) = read.expect("the file opens");
        let step = again.own_cost(sealed).map(|c| c.memory_kib);
        assert_eq!(step, Some(64 * 1024));
        let mut carried = Carried::empty();
        Vaults::carry(&mut state, &mut carried);
        assert!(Vaults::start(&mut carried, &cx).0.last_seal().step_dropped);
    }
}

/// Invariant: an idle lock with too little memory free for the step picked in Memory and for the file's own stops, the vault open and the step still waiting for its next seal.
/// Regression: the step was dropped before a seal without it was known to fit, so the lock stopped with the person's choice gone and no word of it.
/// Owner: app
#[test]
fn an_idle_lock_short_of_memory_for_either_step_keeps_the_one_picked() {
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let mut state = start(&view);
    let opened = Msg::Opened(Box::new(opened_of("a.kdbx", 1, 1)));
    let _ = send(&mut state, opened, Some(4000), &cx);
    let id = state.open.each()[0].id;
    pick_step(&mut state, 4, &cx);

    assert_eq!(
        lock(&mut state, true, &|_| Some(150), &cx),
        (Vec::new(), true)
    );
    assert!(state.open.store.vault_id(id).is_some());
    assert!(state.open.store.has_step(id));
}

/// Invariant: a lock of two vaults reads what is free for each: where it runs short at the second, the first is sealed and closed, and the second stays open with its changes and is named with what it needs.
/// Regression: what was free was read once for the lock, so the second vault's seal began on a figure the first had used up.
/// Owner: app
#[test]
fn a_lock_short_of_memory_at_the_second_vault_seals_the_first_and_keeps_the_second() {
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let mut state = start(&view);
    for (n, name) in [(1, "a.kdbx"), (2, "b.kdbx")] {
        let opened = Msg::Opened(Box::new(opened_of(name, n, u32::from(n))));
        let _ = send(&mut state, opened, Some(4000), &cx);
    }
    let [a, b] = [state.open.each()[0].id, state.open.each()[1].id];
    for (n, vault) in [(10, a), (11, b)] {
        let put = Change::Put(Put {
            vault: Some(vault),
            record: Record::new(kind::NOTE).with(field::NOTE, b"in the drawer"),
            also: false,
        });
        let _ = send(&mut state, given(n, put), Some(4000), &cx);
    }

    let by = |state: &State| match state.open.each().len() {
        2 => Some(4000),
        _ => Some(150),
    };
    let (files, stopped) = lock(&mut state, false, &by, &cx);
    assert!(stopped && files.len() == 1);
    assert!(state.open.store.vault_id(a).is_none());
    assert_eq!(state.open.store.records(b).of(kind::NOTE).count(), 1);
    let second = Notice::Facts(FactsChanged::Time);
    let _ = seen(Vaults::notice(&mut state, &second, &cx));
    let named: Vec<Option<u32>> = state.lock_blocks().iter().map(|b| b.short).collect();
    assert_eq!(named, [Some(164)]);
}

/// Invariant: a vault past its ceiling that memory was too short to count is named by the Lock sheet as soon as enough is free, with nothing changed in it.
/// Regression: the read made while memory was short was kept until the vault changed, so the sheet offered a Lock that could not seal it.
/// Owner: app
#[test]
fn the_lock_sheet_counts_again_once_more_is_free() {
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let mut state = start(&view);
    let opened = Msg::Opened(Box::new(opened_of("a.kdbx", 1, 1)));
    let _ = send(&mut state, opened, Some(0), &cx);
    let id = state.open.each()[0].id;
    state.open.edited(id);
    state.open.store.lower_limit(1);
    let second = |state: &mut State| {
        seen(Vaults::notice(
            state,
            &Notice::Facts(FactsChanged::Time),
            &cx,
        ))
    };
    let fx = second(&mut state);
    assert!(state.lock_blocks().is_empty(), "not counted, so not named");
    for ask in fx.asks {
        let told = answer(ask, Answer::Memory(Some(4000)));
        let _ = send(&mut state, told, Some(4000), &cx);
    }
    let _ = second(&mut state);
    let over: Vec<bool> = state
        .lock_blocks()
        .iter()
        .map(|b| b.over.is_some())
        .collect();
    assert_eq!(over, [true]);
}
