//! The register sheet's key ticks in the open vaults' wallet records (03 §7).

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{self, Change, KeepTicks, TicksRefusal};
use faraday_kernel::{AnyChange, ChangeId, Done, Feature, Top};
use faraday_keys::vault::VaultId;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::tests::{kept_open_for_tests, start};
use crate::{Msg, State, Vaults};

type Seen = faraday_app_test::Seen<Msg, Top>;

fn policy(text: &str) -> WalletPolicy {
    let body = text.split('#').next().unwrap_or(text);
    WalletPolicy::parse_any(test_compute(), body).expect("a test wallet")
}

/// The testkit's 2 of 3 wallet with its keys in the written order, and with the first and last
/// swapped (a sorted multisig is the same wallet either way).
fn savings() -> (WalletPolicy, WalletPolicy) {
    let text = faraday_testkit::savings();
    let bare = text.split('#').next().unwrap_or_default().to_string();
    let inner = bare
        .strip_prefix("wsh(sortedmulti(2,")
        .and_then(|t| t.strip_suffix("))"))
        .unwrap_or_default();
    let keys: Vec<&str> = inner.split(',').collect();
    assert_eq!(keys.len(), 3);
    let swapped = format!("wsh(sortedmulti(2,{},{},{}))", keys[2], keys[1], keys[0]);
    (policy(&bare), policy(&swapped))
}

fn other() -> WalletPolicy {
    policy(&faraday_testkit::kits()[5].descriptor)
}

fn record(p: &WalletPolicy) -> Record {
    Record::new(kind::WALLET)
        .with(field::WALLET, p.to_descriptor_checksummed().as_bytes())
        .with(field::WALLET_NAME, b"Savings")
}

/// The places ticked in each wallet record of the vault, in record order.
fn ticked_in(state: &State, id: VaultId) -> Vec<Vec<usize>> {
    state
        .open
        .store
        .records(id)
        .of(kind::WALLET)
        .map(|(_, r)| r.keys_checked())
        .collect()
}

fn keep(
    state: &mut State,
    cx: &faraday_kernel::Ctx<'_>,
    own: &WalletPolicy,
    from: &WalletPolicy,
    ticks: &[bool],
) -> (Seen, Result<(), TicksRefusal>) {
    let change = Change::KeepTicks(Box::new(KeepTicks {
        policy: own.clone(),
        from: from.clone(),
        ticks: ticks.to_vec(),
    }));
    let fx = seen(Vaults::update(
        state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 5,
            },
            AnyChange::Vaults(change),
        ),
        cx,
    ));
    let answer = match fx.dones.first() {
        Some((_, Done::Vaults(vaults::Done::KeepTicks(a)))) => a.clone(),
        _ => unreachable!(),
    };
    (fx, answer)
}

fn edited(fx: &Seen, id: VaultId) -> bool {
    fx.outs
        .iter()
        .any(|o| matches!(o, Top::Shared(Changed::Vaults(vaults::Changed::Edited(v))) if *v == id))
}

/// Invariant: the keys a register sheet ticked are written into every open vault's record of that wallet as the places of the record's own keys, each key matched by itself and not by its place, never cleared, and a record of another wallet is left as it was.
/// Regression: the ticks lived only in the session, so a lock lost them; or they were written by place into a record that lists its keys in another order and ticked the wrong key (main 7274c60b3, 8cdb76848).
/// Owner: app
#[test]
fn a_sheets_ticks_are_written_by_the_key_into_the_record_of_the_wallet() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let (written, swapped) = savings();
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    // The vault keeps the wallet with its keys in the other order, and another wallet beside it.
    state.open.store.insert(id, record(&swapped));
    state.open.store.insert(id, record(&other()));
    // The sheet lists the keys in the written order and ticks the third.
    let (fx, answer) = keep(&mut state, &cx, &written, &written, &[false, false, true]);
    assert_eq!(answer, Ok(()));
    assert!(edited(&fx, id));
    assert!(state.open.changed(id));
    // The record lists that key first.
    assert_eq!(ticked_in(&state, id), [vec![0], vec![]]);
    // A later sheet ticking the first adds to it, and the second sheet's repeat writes nothing.
    let (_, answer) = keep(&mut state, &cx, &written, &written, &[true, false, false]);
    assert_eq!(answer, Ok(()));
    assert_eq!(ticked_in(&state, id), [vec![0, 2], vec![]]);
    let (fx, answer) = keep(&mut state, &cx, &written, &written, &[true, false, false]);
    assert_eq!(answer, Ok(()));
    assert!(fx.outs.is_empty());
    let (fx, _) = keep(&mut state, &cx, &written, &written, &[false; 3]);
    assert!(fx.outs.is_empty());
    assert_eq!(ticked_in(&state, id), [vec![0, 2], vec![]]);
}

/// Invariant: a tick for a key that is no key of the wallet is never written into a vault, and a sheet whose ticks are not one per key of its policy writes nothing.
/// Regression: a sheet's tick for a key of another wallet was written into this wallet's record, marking a key the person never checked.
/// Owner: app
#[test]
fn a_tick_for_a_key_the_wallet_lacks_is_never_written() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let (own, _) = savings();
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    state.open.store.insert(id, record(&own));
    let (fx, answer) = keep(&mut state, &cx, &own, &other(), &[true; 3]);
    assert_eq!(answer, Ok(()));
    assert!(fx.outs.is_empty());
    assert_eq!(ticked_in(&state, id), [Vec::<usize>::new()]);
    let (fx, _) = keep(&mut state, &cx, &own, &own, &[true, true]);
    assert!(fx.outs.is_empty());
    assert_eq!(ticked_in(&state, id), [Vec::<usize>::new()]);
    assert!(!state.open.changed(id));
}

/// Invariant: where no open vault holds the wallet the write is answered as refused and nothing is written, and the answer the feature gets is the same however many vaults are open.
/// Regression: a sheet's ticks were written into a vault that keeps only another wallet, or the write went nowhere and nothing said so.
/// Owner: app
#[test]
fn a_write_no_vault_can_take_is_told_and_writes_nothing() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let (own, _) = savings();
    let (fx, answer) = keep(&mut state, &cx, &own, &own, &[true, false, false]);
    assert_eq!(answer, Err(TicksRefusal::NoVault));
    assert!(fx.outs.is_empty());
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    state.open.store.insert(id, record(&other()));
    let (fx, answer) = keep(&mut state, &cx, &own, &own, &[true, false, false]);
    assert_eq!(answer, Err(TicksRefusal::NoVault));
    assert!(fx.outs.is_empty());
    assert_eq!(ticked_in(&state, id), [Vec::<usize>::new()]);
}

/// Invariant: where one of two open vaults is sealing, a sheet's ticks are written into the other, only that one is counted changed, and the answer names the sealing vault alone.
/// Regression: a vault being sealed was written, so the seal wrote a file that did not hold its ticks, or the ticks of the other vault were dropped with the refusal (main 8cdb76848).
/// Owner: app
#[test]
fn a_sealing_vault_is_named_and_the_other_is_written() {
    use faraday_kernel::vaults::{NotKept, Unkept};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let (own, _) = savings();
    let a = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let b = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
    state.open.store.insert(a, record(&own));
    state.open.store.insert(b, record(&own));
    let job = state.open.store.seal_job(
        b,
        &[9; faraday_keys::vault::SEAL_RANDOM_LEN],
        &[0; 16 * 64],
        None,
    );
    assert!(job.is_some());
    let (fx, answer) = keep(&mut state, &cx, &own, &own, &[true, false, false]);
    assert_eq!(
        answer,
        Err(TicksRefusal::NotAll(vec![NotKept {
            vault: b,
            why: Unkept::Sealing
        }]))
    );
    assert!(edited(&fx, a) && !edited(&fx, b));
    assert!(state.open.changed(a) && !state.open.changed(b));
    assert_eq!(ticked_in(&state, a), [vec![0]]);
    assert_eq!(ticked_in(&state, b), [Vec::<usize>::new()]);
}
