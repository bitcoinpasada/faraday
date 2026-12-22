//! The `seals` lines of a backup plan (`docs/VAULT.md` §11): written into each plan as its vault is
//! sealed, and compared at every unlock, so an older copy is told after a power-off.

use faraday_app_test::{TestView, seen};
use faraday_kernel::vaults::{Change, Close};
use faraday_kernel::{AnyChange, ChangeId, Ctx, Feature, FileId, route};
use faraday_keys::job::StretchJob;
use faraday_keys::vault::{SEAL_RANDOM_LEN, VaultId};
use faraday_plan::text::seals_in;
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};
use faraday_vault_unlock::Older;

use crate::tests::start;
use crate::{Msg, State, Vaults};

/// `file`, a testkit vault, unlocked as Unlock hands it over, from file `n`.
fn unlock(state: &mut State, file: &[u8], n: u32, cx: &Ctx<'_>) {
    let opened = faraday_vault_unlock::Opened {
        stretched: StretchJob::open(file.to_vec(), SecretText::of("test vault"))
            .run(faraday_app_test::test_compute()),
        file: FileId::minted(n),
        name: Text::of("v.kdbx"),
        key_file: None,
        sha: Some(faraday_crypto::sha256(file)),
    };
    let _ = seen(Vaults::update(state, Msg::Opened(Box::new(opened)), cx));
}

fn kit() -> [Vec<u8>; 2] {
    faraday_testkit::older_copy_vaults().unwrap_or_else(|_| unreachable!("the testkit's vaults"))
}

/// The session locks with sealing; each vault sealed, with the SHA-256 of its file and the file.
pub(super) fn lock(state: &mut State, cx: &Ctx<'_>) -> Vec<(VaultId, [u8; 32], Vec<u8>)> {
    let close = AnyChange::Vaults(Change::Close(Close {
        seal: true,
        idle: false,
    }));
    let id = ChangeId {
        generation: 0,
        n: 1,
    };
    let mut fx = seen(route::<Vaults>(state, Msg::Given(id, close), cx));
    let mut out = Vec::new();
    while fx.dones.is_empty() {
        let sealing = state.open.each().iter().map(|o| o.id);
        let Some(vault) = sealing
            .clone()
            .find(|v| faraday_vault_seal::is_sealing(&state.seal, *v))
        else {
            unreachable!("a vault is sealing");
        };
        let draw = Ok(Bytes::new(vec![9; SEAL_RANDOM_LEN + 64 * 16]));
        let drawn = seen(route::<Vaults>(
            state,
            Msg::Seal(faraday_vault_seal::Msg::Drawn(draw)),
            cx,
        ));
        let mut file = Vec::new();
        for job in drawn.jobs {
            let (_, done) = faraday_app_test::work(job);
            for c in seen(route::<Vaults>(state, done, cx)).changes {
                if let AnyChange::Session(faraday_kernel::session::Change::PutOutboxOver(p)) =
                    faraday_app_test::changed(c).0
                {
                    file = p.bytes.expose().to_vec();
                }
            }
        }
        let placed = faraday_kernel::session::Placed {
            file: FileId::minted(20),
            name: Text::of("v.kdbx"),
        };
        fx = seen(route::<Vaults>(
            state,
            Msg::Seal(faraday_vault_seal::Msg::Put(Ok(placed))),
            cx,
        ));
        out.push((vault, faraday_crypto::sha256(&file), file));
    }
    out
}

/// Invariant: a copy of a vault that an open vault's backup plan records sealed more often is asked about at its unlock, naming that plan's vault; Keep locked closes it and it is asked about again; where the older copy is open already, the unlock of the plan's vault has the copy's head say so. A vault no plan names is opened with nothing said.
/// Regression: after a power-off an older copy put back opened with no word, though the plan in another vault recorded the newer one.
/// Owner: app
#[test]
fn an_older_copy_a_plan_records_is_told_whichever_vault_opens_first() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let [plan, copy] = kit();
    let mut state = start(&view);
    unlock(&mut state, &plan, 1, &cx);
    assert!(state.open.held.is_none() && state.open.each().len() == 1);
    for _ in 0..2 {
        unlock(&mut state, &copy, 2, &cx);
        let held = state.open.held.as_ref().map(|h| h.vault.id).expect("asked");
        let said = state.open.warned(held).cloned().expect("why");
        let mine = state
            .open
            .store
            .seal_state(held)
            .map_or(0, |(_, s)| s.count);
        let plan = Some(Text::of("Plan vault"));
        assert!(
            said == Older {
                mine,
                seen: 99,
                from: plan
            }
        );
        let _ = seen(Vaults::update(&mut state, Msg::OlderAnswered(false), &cx));
        assert!(state.open.held.is_none() && state.open.each().len() == 1);
        assert!(state.open.warned(held).is_none());
    }
    // The copy first: nothing is known of it, and the plan's vault then tells of it.
    let mut state = start(&view);
    unlock(&mut state, &copy, 2, &cx);
    let first = state.open.each()[0].id;
    assert!(state.open.held.is_none() && state.open.warned(first).is_none());
    unlock(&mut state, &plan, 1, &cx);
    assert!(state.open.held.is_none() && state.open.each().len() == 2);
    let said = state.open.warned(first).expect("the head says so");
    assert!(said.seen == 99 && said.from == Some(Text::of("Plan vault")));
    assert!(state.open.warned(state.open.each()[1].id).is_none());
}

/// Invariant: at a lock the plan in an unchanged vault takes the seal count and the hash of the file of each other vault of its wallet sealed before it, and that vault is sealed with it; a second lock with nothing changed writes nothing more.
/// Regression: no plan recorded a seal, so an older copy put back while the computer was off was never told.
/// Owner: app
#[test]
fn a_lock_records_each_vault_sealed_in_the_plans_of_its_wallets() {
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    // A plan with no line of the other vault yet.
    let plan = faraday_testkit::shares_plan_vault().unwrap_or_default();
    let [_, wallet] = kit();
    let mut state = start(&view);
    unlock(&mut state, &wallet, 2, &cx);
    unlock(&mut state, &plan, 1, &cx);
    let [w, p] = [state.open.each()[0].id, state.open.each()[1].id];
    let vault_id = state.open.each()[0].vault_id;
    let note = Record::new(kind::NOTE).with(field::NOTE, b"changed");
    assert!(state.open.store.insert(w, note).is_some());
    state.open.edited(w);
    let count = state.open.store.seal_state(w).map_or(0, |(_, s)| s.count);
    let sealed = lock(&mut state, &cx);
    let order: Vec<VaultId> = sealed.iter().map(|(id, ..)| *id).collect();
    assert_eq!(order, [w, p], "the plan's vault is sealed, after the other");

    // After a power-off: the plan's vault is opened from the file the lock wrote.
    let lines = |state: &State, id| {
        let mut plans = state.open.store.records(id).of(kind::PLAN);
        let (_, r) = plans.next().expect("a plan");
        seals_in(r.public_text(field::PLAN_ANSWERS).unwrap_or_default())
    };
    let mut later = start(&view);
    unlock(&mut later, &sealed[1].2, 1, &cx);
    let held = lines(&later, later.open.each()[0].id);
    assert_eq!(held.len(), 1);
    assert_eq!(
        (held[0].id, held[0].count, held[0].digest),
        (vault_id, count + 1, sealed[0].1)
    );
    // The copy sealed opens with nothing said; a lock then has nothing to write.
    unlock(&mut later, &sealed[0].2, 2, &cx);
    assert!(later.open.held.is_none() && later.open.each().len() == 2);
    assert!(lock(&mut later, &cx).is_empty());
    // The copy from before that seal is asked about.
    let mut again = start(&view);
    unlock(&mut again, &sealed[1].2, 1, &cx);
    unlock(&mut again, &wallet, 2, &cx);
    assert!(again.open.held.is_some());
}
