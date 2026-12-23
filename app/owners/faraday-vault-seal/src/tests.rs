//! The seal at a lock: the steps before and after the kernel's draw and Outbox changes, the job on
//! the worker's own `Compute`, and what is carried.

use faraday_app_test::{TestView, test_compute};
use faraday_crypto::Zeroizing;
use faraday_kernel::session::NoRandomness;
use faraday_kernel::vaults::{Known, KnownRecord, Name, Unread};
use faraday_kernel::{Carried, ChangeId, Feature};
use faraday_keys::job::StretchJob;
use faraday_keys::vault::{OpenVaults, SEAL_RANDOM_LEN};
use faraday_port::bytes::Bytes;
use faraday_text::{Text, secret::SecretText};

use crate::outcome::{How, Outcomes, Why};
use crate::run::{self, Next};
use crate::{SEALED, State, Target, VaultSeal};

fn close() -> ChangeId {
    ChangeId {
        generation: 0,
        n: 1,
    }
}

/// A vault file sealed at the least cost the format takes.
fn made_file(id: u8) -> Vec<u8> {
    StretchJob::make(
        [id; 16],
        Text::of("t"),
        faraday_vault::Cost {
            memory_kib: *faraday_vault::kdbx::MEMORY_KIB.start(),
            passes: 1,
            lanes: 1,
        },
        SecretText::of("abc"),
        Zeroizing::new([9; SEAL_RANDOM_LEN]),
        None,
    )
    .run(test_compute())
    .into_made()
    .unwrap_or_default()
}

/// A vault open in `store`, changed when `changed` (a new passphrase counts as an edit).
fn open(store: &mut OpenVaults, file: &[u8], changed: bool) -> Target {
    let stretched = StretchJob::open(file.to_vec(), SecretText::of("abc")).run(test_compute());
    let (id, _) = store
        .adopt(stretched)
        .ok()
        .unwrap_or_else(|| unreachable!());
    if changed {
        assert!(store.set_passphrase(id, SecretText::of("new")));
    }
    Target {
        id,
        name: Text::of("a.kdbx"),
        edits: usize::from(changed),
        named: false,
        waits_for: Vec::new(),
    }
}

fn fresh() -> Bytes {
    Bytes::new((0..SEAL_RANDOM_LEN).map(|i| i as u8).collect())
}

/// Invariant: a lock writes nothing for a vault nobody changed, asks the session for nothing and answers the runtime's Close at once; the vault is left to the wipe, not closed ahead of it.
/// Regression: every lock drew randomness and rewrote every vault, so a file's bytes changed with nothing to keep and a lock with no seed refused for a vault it had nothing to write for.
/// Owner: app
#[test]
fn an_unchanged_vault_closes_unwritten_and_the_close_is_answered() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut store = OpenVaults::default();
    let file = made_file(7);
    let target = open(&mut store, &file, false);
    let mut state = State::new(Outcomes::default());
    let next = run::begin_lock(
        &mut state,
        &mut store,
        vec![target.clone()],
        true,
        false,
        close(),
        &cx,
    );
    assert!(matches!(next, Next::Finish(id) if id == close()));
    assert!(store.vault_id(target.id).is_some());
    assert_eq!(state.outcomes()[0].how, How::Closed);
    assert!(!state.sealing());
}

/// Invariant: a changed vault asks for randomness before anything else, and the run waits for the answer: the Close is not answered, the vault stays open and marked as changed.
/// Regression: a lock answered Close while a changed vault was still open, so the session's keys were wiped under a seal that never ran.
/// Owner: app
#[test]
fn a_changed_vault_asks_for_randomness_and_waits() {
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut store = OpenVaults::default();
    let target = open(&mut store, &made_file(7), true);
    let mut state = State::new(Outcomes::default());
    let next = run::begin_lock(
        &mut state,
        &mut store,
        vec![target.clone()],
        true,
        false,
        close(),
        &cx,
    );
    assert!(matches!(next, Next::Draw(n) if n == SEAL_RANDOM_LEN));
    assert!(state.sealing());
    assert!(store.vault_id(target.id).is_some());
    // A second Close while it runs only joins the run: nothing is drawn twice.
    let again = run::begin_lock(
        &mut state,
        &mut store,
        vec![target.clone()],
        true,
        false,
        close(),
        &cx,
    );
    assert!(matches!(again, Next::Nothing));
}

/// Invariant: a seed that has not arrived refuses; no job is made and nothing is sealed with zeros. A lock the person asked for stops with the vault open and its changes (the owner's call of 2026-11-30); an idle lock lets it go and goes on.
/// Regression: the session's seed was 32 zero bytes until the shell's first answer, and a seal nonce was drawn from it (main a3c29e5c9).
/// Owner: app
#[test]
fn no_seed_refuses_and_seals_nothing() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut store = OpenVaults::default();
    let target = open(&mut store, &made_file(7), true);
    let mut state = State::new(Outcomes::default());
    let next = run::begin_lock(
        &mut state,
        &mut store,
        vec![target.clone()],
        true,
        false,
        close(),
        &cx,
    );
    assert!(matches!(next, Next::Stop(id, s) if id == close() && s.why == Why::NoSeed));
    assert_eq!(state.outcomes()[0].how, How::Kept(Why::NoSeed));
    assert!(store.vault_id(target.id).is_some() && store.rekeyed(target.id));
    assert!(!state.sealing());

    let mut store = OpenVaults::default();
    let target = open(&mut store, &made_file(7), true);
    let mut state = State::new(Outcomes::default());
    let next = run::begin_lock(
        &mut state,
        &mut store,
        vec![target.clone()],
        true,
        true,
        close(),
        &cx,
    );
    assert!(matches!(next, Next::Finish(_)));
    assert_eq!(state.outcomes()[0].how, How::Lost(Why::NoSeed));
}

/// Invariant: a draw the session cannot answer, or answers short of the seal's randomness, makes no job and leaves the vault not marked as sealing; the lock the person asked for stops with the vault open and its changes.
/// Regression: a failed draw fell back to a zeroed buffer.
/// Owner: app
#[test]
fn a_draw_with_no_bytes_makes_no_job() {
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    for answer in [
        Err(NoRandomness::System),
        Ok(Bytes::new(vec![1; SEAL_RANDOM_LEN - 1])),
    ] {
        let mut store = OpenVaults::default();
        let target = open(&mut store, &made_file(7), true);
        let mut state = State::new(Outcomes::default());
        let _ = run::begin_lock(
            &mut state,
            &mut store,
            vec![target.clone()],
            true,
            false,
            close(),
            &cx,
        );
        let next = run::drawn(&mut state, &mut store, answer, &cx);
        assert!(matches!(next, Next::Stop(_, s) if s.why == Why::NoSeed));
        assert_eq!(state.outcomes()[0].how, How::Kept(Why::NoSeed));
        assert!(store.vault_id(target.id).is_some() && store.rekeyed(target.id));
    }
}

/// Invariant: the answer to the draw becomes the seal job, run on the worker's `Compute`; the file it makes opens with the new passphrase, goes to the Outbox under a name, and the vault closes only when the Outbox has it, with the count one higher and the file's digest kept.
/// Regression: a vault was closed before its file was held, so a refused put lost the changes.
/// Owner: app
#[test]
fn a_changed_vault_is_sealed_put_and_closed() {
    let view = TestView::device()
        .with_seeded()
        .with_unix_secs(1_800_000_000);
    let cx = view.ctx();
    let mut store = OpenVaults::default();
    let target = open(&mut store, &made_file(7), true);
    let mut state = State::new(Outcomes::default());
    let _ = run::begin_lock(
        &mut state,
        &mut store,
        vec![target.clone()],
        true,
        false,
        close(),
        &cx,
    );
    let Next::Job(work) = run::drawn(&mut state, &mut store, Ok(fresh()), &cx) else {
        unreachable!("a job");
    };
    let done = crate::msg::Done {
        sealed: work.job.run(test_compute()),
        id: work.id,
        name: work.name,
    };
    let opened = store.opened_digest(target.id);
    let Next::Put {
        name,
        bytes,
        copies,
    } = run::sealed(&mut state, &mut store, done, &cx)
    else {
        unreachable!("a put");
    };
    assert_eq!(name.as_str(), "a.kdbx");
    // Only the file the vault was opened from may be replaced.
    assert_eq!(copies, opened.into_iter().collect::<Vec<_>>());
    // The vault is still open until the Outbox answers.
    assert!(store.vault_id(target.id).is_some());
    let file = bytes.expose().clone();
    let reopened = StretchJob::open(file.clone(), SecretText::of("new")).run(test_compute());
    assert!(OpenVaults::default().adopt(reopened).is_ok());
    let next = run::put(&mut state, &mut store, Some(Text::of("a.kdbx")), &cx);
    assert!(matches!(next, Next::Finish(_)));
    assert!(store.vault_id(target.id).is_none());
    assert_eq!(
        state.outcomes()[0].how,
        How::Sealed {
            count: 2,
            digest: faraday_crypto::sha256(&file),
            step_dropped: false,
        }
    );
}

/// Invariant: an Outbox that refuses the file leaves the vault open with its changes, in a lock of one vault and in the lock the person asked for, which stops and says why; an idle lock lets it go and goes on.
/// Regression: a refused put closed the vault anyway, or stopped the lock for ever.
/// Owner: app
#[test]
fn a_refused_put_lets_a_lock_go_on_and_keeps_a_vault_the_card_locked() {
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    for lock in [true, false] {
        let mut store = OpenVaults::default();
        let target = open(&mut store, &made_file(7), true);
        let mut state = State::new(Outcomes::default());
        let _ = if lock {
            run::begin_lock(
                &mut state,
                &mut store,
                vec![target.clone()],
                true,
                false,
                close(),
                &cx,
            )
        } else {
            run::begin_one(&mut state, &mut store, target.clone(), &cx).unwrap_or(Next::Nothing)
        };
        let Next::Job(work) = run::drawn(&mut state, &mut store, Ok(fresh()), &cx) else {
            unreachable!("a job");
        };
        let done = crate::msg::Done {
            sealed: work.job.run(test_compute()),
            id: work.id,
            name: work.name,
        };
        let _ = run::sealed(&mut state, &mut store, done, &cx);
        let next = run::put(&mut state, &mut store, None, &cx);
        if lock {
            assert!(matches!(next, Next::Stop(id, s) if id == close() && s.why == Why::Failed));
            assert!(store.vault_id(target.id).is_some() && store.rekeyed(target.id));
            assert_eq!(state.outcomes()[0].how, How::Kept(Why::Failed));
            assert!(!state.sealing());
        } else {
            assert!(matches!(next, Next::Nothing));
            assert!(store.vault_id(target.id).is_some());
            assert_eq!(state.outcomes()[0].how, How::Kept(Why::Failed));
            assert!(!state.sealing());
            // And it can be sealed again: the store marks it free.
            assert!(run::begin_one(&mut state, &mut store, target, &cx).is_some());
        }
    }
}

/// Invariant: a Lock pressed while one vault is sealed alone waits for that seal and is answered when it ends: it goes on where the file is put; where the put is refused, a Lock stops with the vault open and its changes, and a Lock without saving that named the vault lets it go and locks.
/// Regression: the Lock was lost with the seal, or the Lock without saving stopped at the vault its sheet had named (main 320ab235d).
/// Owner: app
#[test]
fn a_lock_pressed_while_one_vault_is_sealed_is_done_when_the_seal_ends() {
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    for (put, saving) in [(true, true), (false, true), (false, false)] {
        let mut store = OpenVaults::default();
        let mut target = open(&mut store, &made_file(7), true);
        let mut state = State::new(Outcomes::default());
        assert!(run::begin_one(&mut state, &mut store, target.clone(), &cx).is_some());
        let Next::Job(work) = run::drawn(&mut state, &mut store, Ok(fresh()), &cx) else {
            unreachable!("a job");
        };
        target.named = !saving;
        let begun = run::begin_lock(
            &mut state,
            &mut store,
            vec![target.clone()],
            saving,
            false,
            close(),
            &cx,
        );
        assert!(matches!(begun, Next::Nothing), "the seal ends first");
        let done = crate::msg::Done {
            sealed: work.job.run(test_compute()),
            id: work.id,
            name: work.name,
        };
        let _ = run::sealed(&mut state, &mut store, done, &cx);
        let taken = put.then(|| Text::of("a.kdbx"));
        let next = run::put(&mut state, &mut store, taken, &cx);
        let how = &state.outcomes()[0].how;
        match (put, saving) {
            (true, _) => {
                assert!(matches!(next, Next::Finish(id) if id == close()));
                assert!(matches!(how, How::Sealed { .. }));
            }
            (false, true) => {
                assert!(matches!(next, Next::Stop(id, _) if id == close()));
                assert!(store.rekeyed(target.id));
            }
            (false, false) => {
                assert!(matches!(next, Next::Finish(id) if id == close()));
                assert_eq!(*how, How::Lost(Why::Failed));
            }
        }
    }
}

/// Invariant: what a lock did with each vault is carried and read back once in the next build; an entry that does not read (a count of 0, a cut name) is dropped, never half read.
/// Regression: the Locked sheet told nothing of a vault whose changes a lock lost.
/// Owner: app
#[test]
fn what_the_lock_did_is_carried_once() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = State::new(Outcomes::default());
    let kept = || crate::Kept {
        vault: [7; 32],
        holds: vec![
            KnownRecord {
                name: Name::string("73c5da0a", 2, *b"cash", b'c'),
                known: Known::Unknown(Unread::NoKey),
                loaded: true,
                beside: true,
                wallets: vec![Text::of("ab"), Text::of("cd")],
            },
            KnownRecord {
                name: Name::wallet("ab"),
                known: Known::Plans,
                loaded: false,
                beside: false,
                wallets: Vec::new(),
            },
        ],
    };
    state.outcomes.push(crate::Outcome {
        id: None,
        name: Text::of("a.kdbx"),
        how: How::Sealed {
            count: 3,
            digest: [4; 32],
            step_dropped: true,
        },
        kept: Some(kept()),
    });
    state.outcomes.push(crate::Outcome {
        id: None,
        name: Text::of("b.kdbx"),
        how: How::Lost(Why::Full(12)),
        kept: None,
    });
    let mut carried = Carried::empty();
    VaultSeal::carry(&mut state, &mut carried);
    let (next, _) = VaultSeal::start(&mut carried, &cx);
    assert_eq!(next.last().0.len(), 2);
    assert_eq!(next.last().0[0].kept, Some(kept()));
    assert!(next.last().lost());
    assert_eq!(next.last().0[1].how, How::Lost(Why::Full(12)));
    assert!(matches!(
        next.last().0[0].how,
        How::Sealed {
            step_dropped: true,
            ..
        }
    ));
    // Once: the entry is gone after the start.
    assert!(carried.take::<Outcomes>(SEALED).is_none());
    use faraday_kernel::CarryValue;
    let good = next.last().encode();
    let bytes = good.expose();
    assert!(Outcomes::decode(&bytes[..bytes.len() - 1]).is_none());
    let sealed = |count| {
        Outcomes(vec![crate::Outcome {
            id: None,
            name: Text::of("a.kdbx"),
            how: How::Sealed {
                count,
                digest: [7; 32],
                step_dropped: false,
            },
            kept: None,
        }])
    };
    assert!(Outcomes::decode(sealed(1).encode().expose()).is_some());
    assert!(Outcomes::decode(sealed(0).encode().expose()).is_none());
}

/// Invariant: an edit taken back leaves a vault unchanged: a key file made and unmade is closed unwritten, with no draw and no new file.
/// Regression: the predicate read the store's edit version, which never falls, so a vault whose edit was taken back was sealed and written with a seal count one higher.
/// Owner: app
#[test]
fn an_edit_taken_back_is_not_a_change() {
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut store = OpenVaults::default();
    let target = open(&mut store, &made_file(7), false);
    assert!(store.make_key_file(target.id, &[3; 32]));
    assert!(store.unmake_key_file(target.id));
    assert!(!store.rekeyed(target.id));
    let mut state = State::new(Outcomes::default());
    let next = run::begin_lock(
        &mut state,
        &mut store,
        vec![target.clone()],
        true,
        false,
        close(),
        &cx,
    );
    assert!(matches!(next, Next::Finish(_)));
    assert_eq!(state.outcomes()[0].how, How::Closed);
}

/// A changed vault met by a lock the person asked for, then its failure `why`: the state, the store and the target after.
fn failed_in_a_lock(why: Why, idle: bool) -> (State, OpenVaults, Vec<Target>, Option<Next>) {
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut store = OpenVaults::default();
    let first = open(&mut store, &made_file(1), true);
    let mut second = open(&mut store, &made_file(2), true);
    second.name = Text::of("b.kdbx");
    let mut state = State::new(Outcomes::default());
    let _ = run::begin_lock(
        &mut state,
        &mut store,
        vec![first.clone(), second.clone()],
        true,
        idle,
        close(),
        &cx,
    );
    let met = state.run.as_mut().and_then(|r| r.running.take());
    let next = met.map(|t| run::fail(&mut state, t, why));
    (state, store, vec![first, second], next.flatten())
}

/// Invariant: in a lock the person asked for, a vault whose seal fails for any reason, want of memory included, stays open with its changes, the lock stops with the vault named, and the vaults after it are not met.
/// Regression: the port let the vault go and closed it, so a Lock pressed once lost the changes with no word on screen, where `main` kept it open and stopped.
/// Owner: app
#[test]
fn a_failed_seal_stops_the_lock_with_the_vault_open() {
    for why in [Why::NoSeed, Why::Memory(900)] {
        let (state, store, targets, next) = failed_in_a_lock(why, false);
        assert!(
            matches!(next, Some(Next::Stop(id, ref s)) if id == close() && s.why == why && s.name.as_str() == "a.kdbx"),
            "{why:?}"
        );
        assert!(!state.sealing());
        assert_eq!(state.outcomes().len(), 1);
        assert_eq!(state.outcomes()[0].how, How::Kept(why));
        // Both are open, with their new passphrase: the first failed and the second was not met.
        assert!(
            targets
                .iter()
                .all(|t| store.vault_id(t.id).is_some() && store.rekeyed(t.id))
        );
    }
}

/// Invariant: an idle lock has no one to ask: a vault whose seal fails is let go and the lock goes on, except that one short of memory stops the lock with the vault open.
/// Regression: an idle lock stopped for every failure, so a device with no seed never locked, or it let a vault that ran out of memory go and lost its changes.
/// Owner: app
#[test]
fn an_idle_lock_lets_a_vault_go_unless_it_ran_out_of_memory() {
    let (state, _, _, next) = failed_in_a_lock(Why::NoSeed, true);
    assert!(next.is_none());
    assert_eq!(state.outcomes()[0].how, How::Lost(Why::NoSeed));
    assert!(state.sealing());
    let (state, store, targets, next) = failed_in_a_lock(Why::Memory(900), true);
    assert!(matches!(next, Some(Next::Stop(_, s)) if s.why == Why::Memory(900)));
    assert!(!state.sealing());
    assert!(targets.iter().all(|t| store.vault_id(t.id).is_some()));
}

/// Invariant: an original whose item was moved to a vault the lock lets go unsealed is let go with it, in an idle lock and in a Lock without saving, so its last sealed file still holds the item; with no move the next vault is sealed as before.
/// Regression: the target was let go and the original sealed without the item, which was then in neither file.
/// Owner: app
#[test]
fn an_original_is_let_go_with_the_target_its_item_moved_to() {
    for (seal, idle, named, why) in [
        (true, true, false, Why::Failed),
        (false, false, true, Why::Memory(900)),
    ] {
        for moved in [true, false] {
            let view = TestView::device().with_seeded();
            let cx = view.ctx();
            let mut store = OpenVaults::default();
            let mut original = open(&mut store, &made_file(1), true);
            let mut target = open(&mut store, &made_file(2), true);
            target.name = Text::of("b.kdbx");
            target.named = named;
            original.named = named;
            if moved {
                original.waits_for = vec![target.id];
            }
            let mut state = State::new(Outcomes::default());
            let first = run::begin_lock(
                &mut state,
                &mut store,
                vec![target.clone(), original.clone()],
                seal,
                idle,
                close(),
                &cx,
            );
            assert!(matches!(first, Next::Draw(_)));
            let met = state.run.as_mut().and_then(|r| r.running.take());
            let Some(met) = met.filter(|t| t.id == target.id) else {
                unreachable!("the target is met first");
            };
            assert!(run::fail(&mut state, met, why).is_none());
            let next = run::advance(&mut state, &mut store, &cx);
            if moved {
                assert!(matches!(next, Next::Finish(_)), "{why:?}");
                assert_eq!(
                    state.outcomes().last().map(|o| o.how),
                    Some(How::Lost(Why::Declined))
                );
                assert!(store.vault_id(original.id).is_some());
            } else {
                assert!(matches!(next, Next::Draw(_)), "{why:?}");
            }
        }
    }
}

/// Invariant: a lock the person asked for stops before it seals anything when a vault's changes are past the ceiling: nothing is drawn, no vault is closed, and the vault is named with its overflow.
/// Regression: the lock sealed the vaults before the one that did not fit, closed them, and only then lost the one that did not (main 61c38a066).
/// Owner: app
#[test]
fn a_vault_that_will_not_fit_stops_the_lock_before_any_seal() {
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut store = OpenVaults::default();
    let first = open(&mut store, &made_file(1), true);
    let mut second = open(&mut store, &made_file(2), true);
    second.name = Text::of("b.kdbx");
    store.lower_limit(1);
    let mut state = State::new(Outcomes::default());
    let next = run::begin_lock(
        &mut state,
        &mut store,
        vec![first.clone(), second.clone()],
        true,
        false,
        close(),
        &cx,
    );
    assert!(
        matches!(next, Next::Stop(id, s) if id == close() && matches!(s.why, Why::Full(n) if n > 0) && s.name.as_str() == "a.kdbx")
    );
    assert!(!state.sealing());
    assert!(store.vault_id(first.id).is_some() && store.vault_id(second.id).is_some());
    // Lock without sealing is the way out: it goes on to seal, and lets go what cannot be.
    let again = run::begin_lock(
        &mut state,
        &mut store,
        vec![
            Target {
                named: true,
                ..first
            },
            Target {
                named: true,
                ..second
            },
        ],
        false,
        false,
        close(),
        &cx,
    );
    assert!(matches!(again, Next::Draw(_)));
}

/// Invariant: when a lock stops, the vault sealed before the failing one is closed with its file put in the Outbox and recorded as sealed, the failing vault stays open with its changes, and the vaults not yet met are not touched.
/// Regression: a lock that stopped at the second vault closed neither, or left the first open and already written, so the next Lock sealed it a second time.
/// Owner: app
#[test]
fn a_vault_sealed_before_the_failing_one_is_closed_and_the_failing_one_stays_open() {
    let view = TestView::device()
        .with_seeded()
        .with_unix_secs(1_800_000_000);
    let cx = view.ctx();
    let mut store = OpenVaults::default();
    let first = open(&mut store, &made_file(1), true);
    let mut second = open(&mut store, &made_file(2), true);
    second.name = Text::of("b.kdbx");
    let mut state = State::new(Outcomes::default());
    let _ = run::begin_lock(
        &mut state,
        &mut store,
        vec![first.clone(), second.clone()],
        true,
        false,
        close(),
        &cx,
    );
    let Next::Job(work) = run::drawn(&mut state, &mut store, Ok(fresh()), &cx) else {
        unreachable!("a job");
    };
    let done = crate::msg::Done {
        sealed: work.job.run(test_compute()),
        id: work.id,
        name: work.name,
    };
    assert!(matches!(
        run::sealed(&mut state, &mut store, done, &cx),
        Next::Put { .. }
    ));
    // The Outbox has the first file: the second vault is next, and its seal fails.
    assert!(matches!(
        run::put(&mut state, &mut store, Some(Text::of("a.kdbx")), &cx),
        Next::Draw(_)
    ));
    let next = run::drawn(&mut state, &mut store, Err(NoRandomness::System), &cx);
    assert!(matches!(next, Next::Stop(id, ref s) if id == close() && s.name.as_str() == "b.kdbx"));
    assert!(store.vault_id(first.id).is_none());
    assert!(store.vault_id(second.id).is_some() && store.rekeyed(second.id));
    assert!(matches!(state.outcomes()[0].how, How::Sealed { .. }));
    assert_eq!(state.outcomes()[1].how, How::Kept(Why::NoSeed));
}

/// Invariant: a person's lock that stops for want of memory leaves the vault and what it needs to be named by the Lock sheet, once; an idle lock that stops for memory leaves nothing, since no sheet follows it.
/// Regression: the sheet after a memory stop named nothing and offered only the Lock that failed again.
/// Owner: app
#[test]
fn a_persons_lock_that_ran_short_of_memory_leaves_the_vault_to_be_named() {
    let (mut state, _, targets, _) = failed_in_a_lock(Why::Memory(900), false);
    assert_eq!(state.take_short(), Some((targets[0].id, 900)));
    assert_eq!(state.take_short(), None);
    let (mut state, ..) = failed_in_a_lock(Why::Memory(900), true);
    assert_eq!(state.take_short(), None);
    let (mut state, ..) = failed_in_a_lock(Why::Full(3), false);
    assert_eq!(state.take_short(), None);
}

/// Invariant: a seal that gave no file stops a person's lock with the vault open and the reason (past the ceiling, short of memory); an idle lock that ran out of memory with a new memory step waiting drops the step and seals the vault again, and without one stops.
/// Regression: the job's own errors were never exercised: an idle lock gave up a vault's changes for a memory step nobody needed, or a person's lock let the vault go.
/// Owner: app
#[test]
fn a_seal_that_gave_no_file_stops_the_lock_or_is_tried_again_without_the_memory_step() {
    use faraday_vault::file::Error;
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let begin = |idle: bool, step: bool| {
        let mut store = OpenVaults::default();
        let target = open(&mut store, &made_file(1), true);
        if step {
            assert_eq!(store.set_step(target.id, 131_072), Some(true));
        }
        let mut state = State::new(Outcomes::default());
        let _ = run::begin_lock(
            &mut state,
            &mut store,
            vec![target.clone()],
            true,
            idle,
            close(),
            &cx,
        );
        let running = state.run.as_mut().and_then(|r| r.running.take());
        assert_eq!(running.as_ref().map(|t| t.id), Some(target.id));
        (state, store, target)
    };

    // A person's lock: past the ceiling and short of memory both stop it, the vault open.
    for (e, why) in [
        (Error::Full { over: 7 }, Why::Full(7)),
        (Error::Memory(900), Why::Memory(900)),
    ] {
        let (mut state, mut store, target) = begin(false, false);
        let next = run::job_failed(&mut state, &mut store, target.clone(), e, &cx);
        assert!(matches!(next, Next::Stop(_, ref s) if s.why == why));
        assert!(store.vault_id(target.id).is_some() && store.rekeyed(target.id));
    }

    // An idle lock whose new step could not be allocated: the vault is met again with the step
    // still waiting, and sealed without it once what is free holds the file's own.
    let (mut state, mut store, target) = begin(true, true);
    let next = run::job_failed(
        &mut state,
        &mut store,
        target.clone(),
        Error::Memory(900),
        &cx,
    );
    assert!(matches!(next, Next::Draw(_)) && store.has_step(target.id));
    let next = run::free(&mut state, &mut store, 1, Some(4000), &cx);
    assert!(matches!(next, Next::Take(1)));
    assert!(!store.has_step(target.id) && store.rekeyed(target.id));
    // That seal runs out of memory too: the lock stops, the step waiting again.
    let next = run::job_failed(
        &mut state,
        &mut store,
        target.clone(),
        Error::Memory(900),
        &cx,
    );
    assert!(matches!(next, Next::Stop(..)) && store.has_step(target.id));

    // Without a step there is nothing to drop: the idle lock stops.
    let (mut state, mut store, target) = begin(true, false);
    let next = run::job_failed(&mut state, &mut store, target, Error::Memory(900), &cx);
    assert!(matches!(next, Next::Stop(_, s) if s.why == Why::Memory(900)));
}

/// Invariant: a Lock without saving seals every vault whose seal can be made, named or not, and lets a named vault go only where its seal cannot be made; an unnamed vault past the ceiling still stops it before any seal.
/// Regression: Lock without saving closed every named vault unsealed, so while the pool covered only some vaults the rest lost changes `main` sealed.
/// Owner: app
#[test]
fn a_lock_without_saving_lets_a_named_vault_go_only_where_its_seal_fails() {
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut store = OpenVaults::default();
    let mut first = open(&mut store, &made_file(1), true);
    first.named = true;
    let mut second = open(&mut store, &made_file(2), true);
    second.name = Text::of("b.kdbx");
    second.named = true;
    let mut state = State::new(Outcomes::default());
    let next = run::begin_lock(
        &mut state,
        &mut store,
        vec![first.clone(), second.clone()],
        false,
        false,
        close(),
        &cx,
    );
    assert!(matches!(next, Next::Draw(_)));
    // The pool covers the first vault: it is sealed and put.
    let Next::Job(work) = run::drawn(&mut state, &mut store, Ok(fresh()), &cx) else {
        unreachable!("a job");
    };
    let done = crate::msg::Done {
        sealed: work.job.run(test_compute()),
        id: work.id,
        name: work.name,
    };
    assert!(matches!(
        run::sealed(&mut state, &mut store, done, &cx),
        Next::Put { .. }
    ));
    assert!(matches!(
        run::put(&mut state, &mut store, Some(Text::of("a.kdbx")), &cx),
        Next::Draw(_)
    ));
    // It does not cover the second: that one goes, and the lock goes on.
    let next = run::drawn(&mut state, &mut store, Err(NoRandomness::System), &cx);
    assert!(matches!(next, Next::Finish(_)));
    assert!(store.vault_id(first.id).is_none());
    assert!(matches!(state.outcomes()[0].how, How::Sealed { .. }));
    assert_eq!(state.outcomes()[1].how, How::Lost(Why::NoSeed));

    // An unnamed vault past the ceiling stops the lock before anything is let go or sealed.
    let mut store = OpenVaults::default();
    let mut named = open(&mut store, &made_file(1), true);
    named.named = true;
    let other = open(&mut store, &made_file(2), true);
    store.lower_limit(1);
    let mut state = State::new(Outcomes::default());
    let next = run::begin_lock(
        &mut state,
        &mut store,
        vec![named.clone(), other],
        false,
        false,
        close(),
        &cx,
    );
    assert!(matches!(next, Next::Stop(..)));
    assert!(store.vault_id(named.id).is_some());
}

/// The time a sealing lock of a changed vault writes into its file, on a device whose clock reads
/// 1 800 000 000 and is checked (`checked`) or not.
fn sealed_time(checked: bool) -> Option<u64> {
    let view = if checked {
        TestView::device()
            .with_seeded()
            .with_checked_clock(1_800_000_000)
    } else {
        TestView::device()
            .with_seeded()
            .with_unix_secs(1_800_000_000)
    };
    let cx = view.ctx();
    let mut store = OpenVaults::default();
    let target = open(&mut store, &made_file(7), true);
    let mut state = State::new(Outcomes::default());
    let _ = run::begin_lock(
        &mut state,
        &mut store,
        vec![target.clone()],
        true,
        false,
        close(),
        &cx,
    );
    let Next::Job(work) = run::drawn(&mut state, &mut store, Ok(fresh()), &cx) else {
        unreachable!("a job");
    };
    let done = crate::msg::Done {
        sealed: work.job.run(test_compute()),
        id: work.id,
        name: work.name,
    };
    let Next::Put { bytes, .. } = run::sealed(&mut state, &mut store, done, &cx) else {
        unreachable!("a put");
    };
    let reopened =
        StretchJob::open(bytes.expose().clone(), SecretText::of("new")).run(test_compute());
    let mut again = OpenVaults::default();
    let Ok((id, _)) = again.adopt(reopened) else {
        unreachable!("the sealed file opens")
    };
    again.seal_state(id).and_then(|(_, seals)| seals.last)
}

/// Invariant: a seal records its time only from a clock the person checked this power-on; with the clock not checked the file states no time.
/// Regression: seals recorded the time of a clock nobody had checked, so a vault's last seal could carry any date (main c3083b919).
/// Owner: app
#[test]
fn a_seal_records_its_time_only_from_a_checked_clock() {
    assert_eq!(sealed_time(true), Some(1_800_000_000));
    assert_eq!(sealed_time(false), None);
}

/// The vault being met drawn for, sealed and its file taken by the Outbox: what comes next.
fn seal_it(state: &mut State, store: &mut OpenVaults, cx: &faraday_kernel::Ctx<'_>) -> Next {
    let Next::Job(work) = run::drawn(state, store, Ok(fresh()), cx) else {
        unreachable!("a job");
    };
    let done = crate::msg::Done {
        sealed: work.job.run(test_compute()),
        id: work.id,
        name: work.name,
    };
    assert!(matches!(
        run::sealed(state, store, done, cx),
        Next::Put { .. }
    ));
    run::put(state, store, Some(Text::of("a.kdbx")), cx)
}

/// Invariant: a lock given while one vault is being sealed alone (a new passphrase) seals every other changed vault after it, that one once, and answers the Close only then.
/// Regression: the lock joined the seal under way without its own vaults, so the Close was answered after the first and the changes of the others were wiped unsealed.
/// Owner: app
#[test]
fn a_lock_that_joins_a_vaults_own_seal_seals_the_others_too() {
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut store = OpenVaults::default();
    let alone = open(&mut store, &made_file(1), true);
    let other = open(&mut store, &made_file(2), true);
    let mut state = State::new(Outcomes::default());
    let first = run::begin_one(&mut state, &mut store, alone.clone(), &cx);
    assert!(matches!(first, Some(Next::Draw(_))));
    let joined = run::begin_lock(
        &mut state,
        &mut store,
        vec![alone.clone(), other.clone()],
        true,
        false,
        close(),
        &cx,
    );
    assert!(matches!(joined, Next::Nothing));
    assert!(matches!(
        seal_it(&mut state, &mut store, &cx),
        Next::Draw(_)
    ));
    assert!(store.vault_id(other.id).is_some());
    let last = seal_it(&mut state, &mut store, &cx);
    assert!(matches!(last, Next::Finish(id) if id == close()));
    let met: Vec<_> = state.outcomes().iter().map(|o| o.id).collect();
    assert_eq!(met, [Some(alone.id), Some(other.id)]);
    assert!(store.vault_id(other.id).is_none());
}

/// Invariant: the UUIDs of a vault's new entries, drawn from one answer however many there are, all differ, and another answer gives others.
/// Regression: the counter stood still from block to block, so every second new entry had the UUID of the first and another KeePass app took one for a copy of the other.
/// Owner: app
#[test]
fn new_entries_uuids_all_differ() {
    let of = |answer: u8| run::uuid_bytes_from(&[answer; 32], 16 * 9);
    let (one, two) = (of(1), of(2));
    let all: std::collections::BTreeSet<&[u8]> = one.chunks(16).chain(two.chunks(16)).collect();
    assert_eq!(all.len(), 18);
}

/// Invariant: a lock whose seal never returned is answered: the vault being sealed and each changed one after it are recorded as lost and an unchanged one as closed, and the seal's answer, should it still come, writes nothing.
/// Regression: a seal that hung left the lock waiting for ever, or the Locked sheet named one vault lost where two were.
/// Owner: app
#[test]
fn a_seal_that_never_returns_is_given_up_with_every_loss_said() {
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut store = OpenVaults::default();
    let targets: Vec<Target> = [(1, true), (2, true), (3, false)]
        .map(|(n, changed)| open(&mut store, &made_file(n), changed))
        .into();
    let mut state = State::new(Outcomes::default());
    let _ = run::begin_lock(
        &mut state,
        &mut store,
        targets.clone(),
        true,
        false,
        close(),
        &cx,
    );
    let Next::Job(work) = run::drawn(&mut state, &mut store, Ok(fresh()), &cx) else {
        unreachable!("a job");
    };
    assert!(matches!(run::give_up(&mut state, close()), Next::Finish(id) if id == close()));
    let lost = How::Lost(Why::Failed);
    let how: Vec<How> = state.outcomes().iter().map(|o| o.how).collect();
    assert_eq!(how, [lost, lost, How::Closed]);
    let late = crate::msg::Done {
        sealed: work.job.run(test_compute()),
        id: work.id,
        name: work.name,
    };
    assert!(matches!(
        run::sealed(&mut state, &mut store, late, &cx),
        Next::Nothing
    ));
}
