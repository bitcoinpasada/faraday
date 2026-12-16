//! A key's tick set or cleared by hand on a wallet's card, in the open vaults' wallet records
//! (03 §7, `main`'s `vault_toggle_tick`).

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{self, Change, NotKept, SetTick, TicksRefusal, Unkept};
use faraday_kernel::{AnyChange, ChangeId, Ctx, Done, Feature, Top};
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

/// A wallet record of `p` with the places `checked` (from 0) ticked.
fn record(p: &WalletPolicy, checked: &[usize]) -> Record {
    let mut r = Record::new(kind::WALLET)
        .with(field::WALLET, p.to_descriptor_checksummed().as_bytes())
        .with(field::WALLET_NAME, b"Savings");
    faraday_vault::records::set_keys_checked(&mut r, checked);
    r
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

/// Key `key` of `own` set (`on`) or cleared by hand: what the vault owner wrote, and its answer.
fn set(
    state: &mut State,
    cx: &Ctx<'_>,
    own: &WalletPolicy,
    key: usize,
    on: bool,
) -> (Seen, Result<(), TicksRefusal>) {
    let change = Change::SetTick(Box::new(SetTick {
        policy: own.clone(),
        key,
        on,
    }));
    let fx = seen(Vaults::update(
        state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 6,
            },
            AnyChange::Vaults(change),
        ),
        cx,
    ));
    let answer = match fx.dones.first() {
        Some((_, Done::Vaults(vaults::Done::SetTick(a)))) => a.clone(),
        _ => unreachable!(),
    };
    (fx, answer)
}

fn edited(fx: &Seen, id: VaultId) -> bool {
    fx.outs
        .iter()
        .any(|o| matches!(o, Top::Shared(Changed::Vaults(vaults::Changed::Edited(v))) if *v == id))
}

/// Invariant: a key ticked by hand is written into every open vault's record of that wallet as the place of the record's own key, matched by the key and not by its place; unticked, that key alone is cleared and the record's other ticks stay; a record of another wallet is left as it was, and a tick the record already shows writes nothing.
/// Regression: a tick toggled on the card was never written, so the vault forgot it at the lock; or an untick was never written, so the vault kept vouching for a key the person had unticked; or the tick went by place into a record listing its keys in another order and marked the wrong key (main b9a031e15).
/// Owner: app
#[test]
fn a_hand_tick_is_set_and_cleared_by_the_key_in_every_record_of_the_wallet() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let (written, swapped) = savings();
    let a = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let b = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
    // Vault a keeps the wallet in the written order with its second key ticked; vault b keeps it
    // with its keys swapped, and another wallet beside it.
    state.open.store.insert(a, record(&written, &[1]));
    state.open.store.insert(b, record(&swapped, &[]));
    state.open.store.insert(b, record(&other(), &[0]));
    // The third key ticked on the card: it is the swapped record's first.
    let (fx, answer) = set(&mut state, &cx, &written, 2, true);
    assert_eq!(answer, Ok(()));
    assert!(edited(&fx, a) && edited(&fx, b));
    assert_eq!(ticked_in(&state, a), [vec![1, 2]]);
    assert_eq!(ticked_in(&state, b), [vec![0], vec![0]]);
    // Ticked again: nothing changes, so nothing is written.
    let (fx, answer) = set(&mut state, &cx, &written, 2, true);
    assert_eq!(answer, Ok(()));
    assert!(fx.outs.is_empty());
    // Unticked: that key alone is cleared, the second key's tick stays, the other wallet's too.
    let (fx, answer) = set(&mut state, &cx, &written, 2, false);
    assert_eq!(answer, Ok(()));
    assert!(edited(&fx, a) && edited(&fx, b));
    assert_eq!(ticked_in(&state, a), [vec![1]]);
    assert_eq!(ticked_in(&state, b), [vec![], vec![0]]);
    // The second key unticked by the swapped order's own place: the same key, cleared in both.
    let (_, answer) = set(&mut state, &cx, &swapped, 1, false);
    assert_eq!(answer, Ok(()));
    assert_eq!(ticked_in(&state, a), [Vec::<usize>::new()]);
    assert_eq!(ticked_in(&state, b), [vec![], vec![0]]);
}

/// Invariant: where no open vault holds the wallet, a hand tick is answered as refused and nothing is written, with no vault open and with only another wallet's record open.
/// Regression: a hand tick was written into a vault that keeps only another wallet, marking a key of a wallet the person never checked.
/// Owner: app
#[test]
fn a_hand_tick_no_vault_holds_is_refused_and_writes_nothing() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let (own, _) = savings();
    let (fx, answer) = set(&mut state, &cx, &own, 1, true);
    assert_eq!(answer, Err(TicksRefusal::NoVault));
    assert!(fx.outs.is_empty());
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    state.open.store.insert(id, record(&other(), &[]));
    let (fx, answer) = set(&mut state, &cx, &own, 1, true);
    assert_eq!(answer, Err(TicksRefusal::NoVault));
    assert!(fx.outs.is_empty());
    assert_eq!(ticked_in(&state, id), [Vec::<usize>::new()]);
    assert!(!state.open.changed(id));
}

/// Invariant: where one of two open vaults holding the wallet is sealing, a hand untick clears the key in the other, only that one is counted changed, and the answer names the sealing vault alone.
/// Regression: a vault being sealed was written, so the seal wrote a file that did not hold the untick, or the other vault's untick was dropped with the refusal and it kept vouching for the key.
/// Owner: app
#[test]
fn a_hand_untick_names_a_sealing_vault_and_clears_the_other() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let (own, _) = savings();
    let a = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let b = kept_open_for_tests(&mut state, "b.kdbx", 8, 2);
    state.open.store.insert(a, record(&own, &[1]));
    state.open.store.insert(b, record(&own, &[1]));
    let job = state.open.store.seal_job(
        b,
        &[9; faraday_keys::vault::SEAL_RANDOM_LEN],
        &[0; 16 * 64],
        None,
    );
    assert!(job.is_some());
    let (fx, answer) = set(&mut state, &cx, &own, 1, false);
    assert_eq!(
        answer,
        Err(TicksRefusal::NotAll(vec![NotKept {
            vault: b,
            why: Unkept::Sealing
        }]))
    );
    assert!(edited(&fx, a) && !edited(&fx, b));
    assert!(state.open.changed(a) && !state.open.changed(b));
    assert_eq!(ticked_in(&state, a), [Vec::<usize>::new()]);
    assert_eq!(ticked_in(&state, b), [vec![1]]);
}

/// Invariant: a hand tick naming a place the wallet has no key at writes nothing and is not refused.
/// Regression: a tick past the wallet's keys was written as a place of the record, marking a key the wallet does not have.
/// Owner: app
#[test]
fn a_hand_tick_past_the_wallets_keys_writes_nothing() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let (own, _) = savings();
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    state.open.store.insert(id, record(&own, &[]));
    let (fx, answer) = set(&mut state, &cx, &own, 3, true);
    assert_eq!(answer, Ok(()));
    assert!(fx.outs.is_empty());
    assert_eq!(ticked_in(&state, id), [Vec::<usize>::new()]);
    assert!(!state.open.changed(id));
}
