//! The vault owner's nonce history and its label count (03 §7.5, §7.6).

use faraday_app_test::{TestView, seen};
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{
    self, Before, Change, Close, History, LabelsRefusal, NonceEntry, NoteNonces, RaiseLabels,
};
use faraday_kernel::{AnyChange, AtLock, ChangeId, Done, Feature, Top};
use faraday_keys::vault::VaultId;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::tests::{opened_of, start};
use crate::{Msg, State, Vaults};

fn settings(on: bool) -> faraday_kernel::settings::Settings {
    faraday_kernel::settings::Settings {
        nonce_history: on,
        ..Default::default()
    }
}

fn entry(msg: u8) -> NonceEntry {
    NonceEntry {
        key: [1; 32],
        r: [2; 32],
        msg: [msg; 32],
    }
}

fn given(state: &mut State, cx: &faraday_kernel::Ctx<'_>, n: u32, change: Change) -> Seen {
    seen(Vaults::update(
        state,
        Msg::Given(ChangeId { generation: 0, n }, AnyChange::Vaults(change)),
        cx,
    ))
}

type Seen = faraday_app_test::Seen<Msg, Top>;

fn note(state: &mut State, cx: &faraday_kernel::Ctx<'_>, tx: u8, entries: Vec<NonceEntry>) -> Seen {
    given(
        state,
        cx,
        1,
        Change::NoteNonces(NoteNonces {
            tx: [tx; 32],
            entries,
        }),
    )
}

fn told(fx: &Seen) -> bool {
    fx.outs
        .iter()
        .any(|o| matches!(o, Top::Shared(Changed::Vaults(vaults::Changed::Nonces))))
}

/// Unlock hands a vault over: the owner keeps it and reads its nonce records.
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

fn nonce_records(state: &State, id: VaultId) -> Vec<([u8; 32], Vec<NonceEntry>)> {
    state
        .open
        .store
        .records(id)
        .of(kind::NONCES)
        .filter_map(|(_, r)| {
            let tx = <[u8; 32]>::try_from(r.public(field::NONCES_TX)?).ok()?;
            let entries = r
                .public_all(field::NONCES_ENTRY)
                .filter_map(faraday_vault_seal::nonces::from_bytes)
                .collect();
            Some((tx, entries))
        })
        .collect()
}

fn close(state: &mut State, cx: &faraday_kernel::Ctx<'_>, seal: bool) -> Seen {
    given(state, cx, 2, Change::Close(Close { seal, idle: false }))
}

/// Invariant: a nonce noted while a vault is open is written into that vault at the sealing lock, so the next session, with the vault opened again, finds the signature used before; and a vault that only the history changes is one the lock asks about and seals.
/// Regression: the history lived only in memory, so a nonce reused after a lock and a reopen was never refused, which leaks the signing key.
/// Owner: app
#[test]
fn a_noted_nonce_is_found_used_before_after_a_seal_and_a_reopen() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    let fx = note(&mut state, &cx, 9, vec![entry(3)]);
    assert!(told(&fx));
    assert_eq!(fx.dones.len(), 1);
    assert_eq!(
        vaults::Read::nonces(&state).used_before(&entry(4), &[]),
        Some(Before::Here)
    );
    // The vault is not changed by an edit, yet the Lock sheet asks about it.
    assert!(!state.holds().asks_first.is_empty());
    assert!(state.open.changed(id));
    let fx = close(&mut state, &cx, true);
    assert!(fx.dones.len() + fx.changes.len() + fx.jobs.len() > 0);
    assert_eq!(nonce_records(&state, id).len(), 1);
    // A later session opens the sealed file through Unlock's answer.
    let mut later = start(&view);
    let _ = seen(Vaults::update(
        &mut later,
        Msg::Opened(Box::new(crate::tests::reopened(
            &mut state, id, "a.kdbx", 1,
        ))),
        &cx,
    ));
    let id = later
        .open
        .each()
        .last()
        .map(|o| o.id)
        .unwrap_or_else(|| unreachable!());
    let before = vaults::Read::nonces(&later);
    assert_eq!(before.history(), History::Clean { vaults: 1 });
    assert_eq!(before.used_before(&entry(4), &[]), Some(Before::Vault(id)));
    assert_eq!(before.used_before(&entry(3), &[]), None);
}

/// Invariant: with the setting off a vault's records are not read, nothing noted is compared or written, and what waited before it was turned off is written at the next seal once it is on again.
/// Regression: the history compared and wrote with the setting off, so a person who turned it off still had nonces written into their vault.
/// Owner: app
#[test]
fn with_the_setting_off_nothing_is_read_noted_or_written_and_what_waited_is_kept() {
    let (on, off) = (settings(true), settings(false));
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &on;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    assert!(told(&note(&mut state, &cx, 9, vec![entry(3)])));
    // Turned off: nothing is compared and nothing more is noted.
    cx.view.settings = &off;
    let _ = seen(Vaults::notice(
        &mut state,
        &faraday_kernel::Notice::Shared(&Changed::Settings(
            faraday_kernel::settings::Changed::Choices,
        )),
        &cx,
    ));
    let nonces = vaults::Read::nonces(&state);
    assert_eq!(nonces.history(), History::Off);
    assert_eq!(nonces.used_before(&entry(4), &[]), None);
    let fx = note(&mut state, &cx, 8, vec![entry(5)]);
    assert!(!told(&fx));
    assert_eq!(fx.dones.len(), 1);
    // A sealing lock that stops writes nothing of what waits.
    let _ = close(&mut state, &cx, true);
    assert!(nonce_records(&state, id).is_empty());
    // On again: the waiting entry is compared again and written at the next seal.
    cx.view.settings = &on;
    let fx = seen(Vaults::notice(
        &mut state,
        &faraday_kernel::Notice::Shared(&Changed::Settings(
            faraday_kernel::settings::Changed::Choices,
        )),
        &cx,
    ));
    assert!(told(&fx));
    assert_eq!(
        vaults::Read::nonces(&state).used_before(&entry(4), &[]),
        Some(Before::Here)
    );
    let _ = close(&mut state, &cx, true);
    let written = nonce_records(&state, id);
    assert_eq!(written.len(), 1);
}

/// Invariant: a vault closed lets go of the entries read from it, the last vault closed lets go of what waits, and a lock leaves the history holding nothing.
/// Regression: the entries of a closed vault stayed compared against after the seal closed it, so a check named a vault that was no longer open and nonces waited with no vault to write them to.
/// Owner: app
#[test]
fn closing_the_vaults_lets_their_entries_and_what_waits_go() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let (a, b) = (
        open(&mut state, &cx, "a.kdbx", 7, 1),
        open(&mut state, &cx, "b.kdbx", 8, 2),
    );
    let held = faraday_vault_seal::nonces::record_of(&[5; 32], &[entry(3)]);
    state.open.store.insert(a, held);
    crate::history::opened(&mut state, true, a);
    assert_eq!(
        vaults::Read::nonces(&state).used_before(&entry(4), &[]),
        Some(Before::Vault(a))
    );
    let _ = note(&mut state, &cx, 9, vec![entry(6)]);
    // The seal ended vault `a` and closed it in the store.
    state.open.store.close(a);
    let sealed = || {
        Msg::Seal(faraday_vault_seal::Msg::Put(Ok(
            faraday_kernel::session::Placed {
                file: faraday_kernel::FileId::minted(0),
                name: faraday_text::Text::of("a.kdbx"),
            },
        )))
    };
    let fx = seen(Vaults::update(&mut state, sealed(), &cx));
    assert!(told(&fx));
    let nonces = vaults::Read::nonces(&state);
    assert_eq!(nonces.history(), History::Clean { vaults: 1 });
    assert_eq!(nonces.pending().len(), 1);
    assert_eq!(nonces.used_before(&entry(7), &[entry(6)]), None);
    // The last vault closed: what waits has no vault to be written to and goes.
    state.open.store.close(b);
    let fx = seen(Vaults::update(&mut state, sealed(), &cx));
    assert!(told(&fx));
    let nonces = vaults::Read::nonces(&state);
    assert_eq!(nonces.history(), History::Off);
    assert!(nonces.pending().is_empty());
    assert!(!state.holds().session);
}

/// Invariant: after a lock the history holds nothing, so a session that starts again reads it from the vaults it opens.
/// Regression: the history survived the lock, and a second session compared against the first one's open vaults.
/// Owner: app
#[test]
fn a_lock_leaves_no_history() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let _ = open(&mut state, &cx, "a.kdbx", 7, 1);
    let _ = note(&mut state, &cx, 9, vec![entry(3)]);
    assert!(state.holds().session);
    state.at_lock();
    assert!(!state.holds().session);
    assert_eq!(vaults::Read::nonces(&state).history(), History::Off);
}

/// Invariant: what waits holds at most 10,000 entries, the oldest transaction going first.
/// Regression: the waiting entries grew without bound, so a long session kept every signature it checked in memory.
/// Owner: app
#[test]
fn what_waits_is_cut_to_the_cap_oldest_first() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let _ = open(&mut state, &cx, "a.kdbx", 7, 1);
    let many = |n: usize, tag: u8| -> Vec<NonceEntry> {
        (0..n)
            .map(|i| NonceEntry {
                key: [tag; 32],
                r: [(i % 251) as u8; 32],
                msg: {
                    let mut m = [0u8; 32];
                    m[..8].copy_from_slice(&(i as u64).to_le_bytes());
                    m
                },
            })
            .collect()
    };
    let _ = note(&mut state, &cx, 1, many(6000, 1));
    let _ = note(&mut state, &cx, 2, many(6000, 2));
    let waiting = vaults::Read::nonces(&state);
    let kept: usize = waiting.pending().iter().map(|(_, e)| e.len()).sum();
    assert_eq!(kept, 6000);
    assert_eq!(waiting.pending()[0].0, [2; 32]);
}

/// Silent payments wallet number `n` (0 or 1): its scan and spend keys are multiples of the generator, so no secret key is held here.
fn silent(labels: u32, n: usize) -> faraday_bip::silent_wallet::SilentWallet {
    use faraday_bip::bitcoin::secp256k1::PublicKey;
    const POINTS: [&str; 3] = [
        "0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798",
        "02c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5",
        "02f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9",
    ];
    let k = |i: usize| {
        let bytes = faraday_crypto::hex::decode_exact::<33>(POINTS[i]).unwrap_or([2; 33]);
        PublicKey::from_slice(&bytes).unwrap_or_else(|_| unreachable!())
    };
    faraday_bip::silent_wallet::SilentWallet {
        network: faraday_bip::keys::Network::Mainnet,
        fingerprint: faraday_bip::keys::Fingerprint([1, 2, 3, 4]),
        account: 0,
        scan: k(n),
        spend: k(n + 1),
        labels,
    }
}

fn wallet_record(w: &faraday_bip::silent_wallet::SilentWallet) -> Record {
    Record::new(kind::WALLET)
        .with(field::WALLET, w.to_text().as_bytes())
        .with(field::WALLET_NAME, b"Silent")
}

fn count_of(state: &State, id: VaultId) -> Vec<u32> {
    state
        .open
        .store
        .records(id)
        .of(kind::WALLET)
        .filter_map(|(_, r)| {
            faraday_bip::silent_wallet::SilentWallet::parse(r.public_text(field::WALLET)?)
        })
        .map(|w| w.labels)
        .collect()
}

fn raise(
    state: &mut State,
    cx: &faraday_kernel::Ctx<'_>,
    w: &faraday_bip::silent_wallet::SilentWallet,
    labels: u32,
) -> (Seen, Result<(), LabelsRefusal>) {
    let fx = given(
        state,
        cx,
        3,
        Change::RaiseLabels(Box::new(RaiseLabels {
            policy: faraday_bip::policy::WalletPolicy::of_silent(w.clone()),
            labels,
        })),
    );
    let answer = match fx.dones.first() {
        Some((_, Done::Vaults(vaults::Done::RaiseLabels(a)))) => a.clone(),
        _ => unreachable!(),
    };
    (fx, answer)
}

/// Invariant: a label count raised reaches every open vault's record of that wallet, is never lowered, leaves another wallet's record alone, and is refused where no open vault holds the wallet.
/// Regression: the count lived only in the session, so a restart handed out a label a second time, and a lower count written later took labels back (main 9be40529a).
/// Owner: app
#[test]
fn a_label_count_is_raised_never_lowered_and_only_for_its_own_wallet() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let (own, other) = (silent(2, 0), silent(2, 1));
    let id = crate::tests::kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    assert_eq!(
        raise(&mut state, &cx, &own, 3).1,
        Err(LabelsRefusal::NoVault)
    );
    state.open.store.insert(id, wallet_record(&own));
    state.open.store.insert(id, wallet_record(&other));
    let (fx, answer) = raise(&mut state, &cx, &own, 5);
    assert_eq!(answer, Ok(()));
    assert!(fx.outs.iter().any(
        |o| matches!(o, Top::Shared(Changed::Vaults(vaults::Changed::Edited(v))) if *v == id)
    ));
    assert!(state.open.changed(id));
    assert_eq!(count_of(&state, id), [5, 2]);
    let (fx, answer) = raise(&mut state, &cx, &own, 4);
    assert_eq!(answer, Ok(()));
    assert!(fx.outs.is_empty());
    assert_eq!(count_of(&state, id), [5, 2]);
}

/// Invariant: a transaction the vault already holds a nonce record of is written as the union of that record and what waits, so no entry the vault held is lost and a later reuse against it is still refused.
/// Regression: the seal wrote only the waiting entries in place of the vault's own record of the transaction, dropping what the vault held, so a nonce reused against a dropped entry was never found and leaked the signing key.
/// Owner: app
#[test]
fn a_sealed_record_is_the_union_of_the_vaults_own_and_what_waits() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    state.open.store.insert(
        id,
        faraday_vault_seal::nonces::record_of(&[9; 32], &[entry(3)]),
    );
    crate::history::opened(&mut state, true, id);
    let _ = note(&mut state, &cx, 9, vec![entry(4)]);
    let _ = close(&mut state, &cx, true);
    let written = nonce_records(&state, id);
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].0, [9; 32]);
    assert!(written[0].1.contains(&entry(3)) && written[0].1.contains(&entry(4)));
}

/// Invariant: a vault holds at most 10,000 nonce entries; a seal that adds more lets the vault's oldest record go and keeps what it just put in.
/// Regression: the vault's nonce records grew with every seal, so the vault passed its ceiling and could no longer be sealed.
/// Owner: app
#[test]
fn a_vault_past_the_cap_loses_its_oldest_record_and_keeps_the_new_one() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    let old: Vec<NonceEntry> = (0..10_000u32)
        .map(|i| {
            let mut m = [0u8; 32];
            m[..4].copy_from_slice(&i.to_le_bytes());
            NonceEntry {
                key: [1; 32],
                r: [2; 32],
                msg: m,
            }
        })
        .collect();
    state
        .open
        .store
        .insert(id, faraday_vault_seal::nonces::record_of(&[1; 32], &old));
    crate::history::opened(&mut state, true, id);
    let _ = note(&mut state, &cx, 2, vec![entry(7)]);
    let _ = close(&mut state, &cx, true);
    let written = nonce_records(&state, id);
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].0, [2; 32]);
}

/// Invariant: a nonce noted with no vault open is not kept and sends no notice, and is still answered once.
/// Regression: a note with no vault open waited for a vault that never came, so it was written into the next vault opened in another session's place.
/// Owner: app
#[test]
fn a_note_with_no_vault_open_is_answered_and_kept_nowhere() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let fx = note(&mut state, &cx, 9, vec![entry(3)]);
    assert!(!told(&fx));
    assert_eq!(fx.dones.len(), 1);
    assert!(vaults::Read::nonces(&state).pending().is_empty());
}

/// Invariant: a vault opened with the setting off is not read, and once the setting is turned on its records are read and compared.
/// Regression: a vault opened with the setting off was never read after the setting turned on, so a reuse against its records was missed.
/// Owner: app
#[test]
fn a_vault_opened_with_the_setting_off_is_read_when_it_is_turned_on() {
    let (on, off) = (settings(true), settings(false));
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &off;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    state.open.store.insert(
        id,
        faraday_vault_seal::nonces::record_of(&[9; 32], &[entry(3)]),
    );
    crate::history::opened(&mut state, false, id);
    let nonces = vaults::Read::nonces(&state);
    assert_eq!(nonces.history(), History::Off);
    assert_eq!(nonces.used_before(&entry(4), &[]), None);
    cx.view.settings = &on;
    let _ = seen(Vaults::notice(
        &mut state,
        &faraday_kernel::Notice::Shared(&Changed::Settings(
            faraday_kernel::settings::Changed::Choices,
        )),
        &cx,
    ));
    assert_eq!(
        vaults::Read::nonces(&state).used_before(&entry(4), &[]),
        Some(Before::Vault(id))
    );
}

/// Invariant: with the setting off Settings still counts what the open vaults held and what waits, as it did before.
/// Regression: the count fell to 0 when the setting was turned off, so the card said nothing was remembered while signatures still waited.
/// Owner: app
#[test]
fn the_count_remembered_stays_with_the_setting_off() {
    let (on, off) = (settings(true), settings(false));
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &on;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    state.open.store.insert(
        id,
        faraday_vault_seal::nonces::record_of(&[9; 32], &[entry(3), entry(4)]),
    );
    crate::history::opened(&mut state, true, id);
    let _ = note(&mut state, &cx, 8, vec![entry(5)]);
    assert_eq!(vaults::Read::nonces(&state).remembered(), 3);
    cx.view.settings = &off;
    let _ = seen(Vaults::notice(
        &mut state,
        &faraday_kernel::Notice::Shared(&Changed::Settings(
            faraday_kernel::settings::Changed::Choices,
        )),
        &cx,
    ));
    assert_eq!(vaults::Read::nonces(&state).remembered(), 3);
}

/// Invariant: the vault card's Lock writes what waits into the vault it locks, as every seal does.
/// Regression: only the lock of every vault wrote what waited, so a vault locked alone from its card was sealed without the noted nonces and the next session missed their reuse.
/// Owner: app
#[test]
fn a_vault_locked_alone_gets_what_waits() {
    let s = settings(true);
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &s;
    let mut state = start(&view);
    let id = open(&mut state, &cx, "a.kdbx", 7, 1);
    let _ = note(&mut state, &cx, 9, vec![entry(3)]);
    assert!(nonce_records(&state, id).is_empty());
    let _ = crate::lock_one(&mut state, id, &cx);
    let written = nonce_records(&state, id);
    assert_eq!(written.len(), 1);
}

/// Invariant: a vault the card's Lock closes at once (nothing to write into it) leaves the owner's list and the history, and the last one leaves nothing waiting.
/// Regression: `lock_one` returned the seal's effects without syncing the list or the history, so a closed vault stayed listed and what waited was kept with no vault open.
/// Owner: app
#[test]
fn a_vault_the_card_closes_at_once_leaves_the_list_and_the_history() {
    let (on, off) = (settings(true), settings(false));
    let view = TestView::device().with_selftest_passed();
    let mut cx = view.ctx();
    cx.view.settings = &on;
    let mut state = start(&view);
    let (a, b) = (
        open(&mut state, &cx, "a.kdbx", 7, 1),
        open(&mut state, &cx, "b.kdbx", 8, 2),
    );
    state.open.store.insert(
        a,
        faraday_vault_seal::nonces::record_of(&[5; 32], &[entry(3)]),
    );
    crate::history::opened(&mut state, true, a);
    // Nothing waits, so the card's Lock closes `a` inside the call.
    let _ = crate::lock_one(&mut state, a, &cx);
    assert_eq!(state.open.each().len(), 1);
    assert_eq!(
        vaults::Read::nonces(&state).used_before(&entry(3), &[]),
        None
    );
    // Off, what waits is not written into `b`, so its Lock closes it inside the call too.
    let _ = note(&mut state, &cx, 9, vec![entry(6)]);
    cx.view.settings = &off;
    let _ = seen(Vaults::notice(
        &mut state,
        &faraday_kernel::Notice::Shared(&Changed::Settings(
            faraday_kernel::settings::Changed::Choices,
        )),
        &cx,
    ));
    let _ = crate::lock_one(&mut state, b, &cx);
    assert!(state.open.each().is_empty());
    assert!(vaults::Read::nonces(&state).pending().is_empty());
}

/// Invariant: a label count past what the wallet's record holds is refused naming the vault as having no room, and the vault's count stays.
/// Regression: the refusal was folded into a silent success, so a count the record could not hold was believed saved.
/// Owner: app
#[test]
fn a_label_count_past_the_records_most_names_the_vault_as_full() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let own = silent(2, 0);
    let id = crate::tests::kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    state.open.store.insert(id, wallet_record(&own));
    let (fx, answer) = raise(&mut state, &cx, &own, 21);
    assert_eq!(
        answer,
        Err(LabelsRefusal::NotAll(vec![vaults::NotRaised {
            vault: id,
            why: vaults::Unraised::NoRoom
        }]))
    );
    assert!(fx.outs.is_empty());
    assert_eq!(count_of(&state, id), [2]);
}

fn opens_told(fx: &Seen, id: VaultId) -> usize {
    fx.outs
        .iter()
        .filter(
            |o| matches!(o, Top::Shared(Changed::Vaults(vaults::Changed::Opened(v))) if *v == id),
        )
        .count()
}

fn closes_told(fx: &Seen, id: VaultId) -> usize {
    fx.outs
        .iter()
        .filter(
            |o| matches!(o, Top::Shared(Changed::Vaults(vaults::Changed::Closed(v))) if *v == id),
        )
        .count()
}

/// Invariant: a vault Unlock hands over is announced as opened once it is kept, and a copy of an open vault that is refused is not.
/// Regression: no owner sent `Changed::Opened`, so silent payments never wrote the labels it raised before a vault opened into that vault's record.
/// Owner: app
#[test]
fn a_vault_kept_is_announced_as_opened() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let first = seen(Vaults::update(
        &mut state,
        Msg::Opened(Box::new(opened_of("a.kdbx", 7, 1))),
        &cx,
    ));
    let a = state.open.each()[0].id;
    assert_eq!(opens_told(&first, a), 1);
    let second = seen(Vaults::update(
        &mut state,
        Msg::Opened(Box::new(opened_of("b.kdbx", 8, 2))),
        &cx,
    ));
    let b = state.open.each()[1].id;
    assert_eq!(opens_told(&second, b), 1);
    assert_eq!(opens_told(&second, a), 0);
    let again = seen(Vaults::update(
        &mut state,
        Msg::Opened(Box::new(opened_of("c.kdbx", 7, 3))),
        &cx,
    ));
    assert!(
        again
            .outs
            .iter()
            .all(|o| !matches!(o, Top::Shared(Changed::Vaults(vaults::Changed::Opened(_)))))
    );
    assert_eq!(state.open.each().len(), 2);
}

/// Invariant: a Lock that goes on announces each open vault as closed once.
/// Regression: no owner sent `Changed::Closed`, so the owners that follow a vault kept its codes and counts after it was gone.
/// Owner: app
#[test]
fn a_lock_announces_each_vault_it_closes() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let a = open(&mut state, &cx, "a.kdbx", 7, 1);
    let b = open(&mut state, &cx, "b.kdbx", 8, 2);
    let fx = close(&mut state, &cx, false);
    // The lock goes on: the runtime wipes the vaults the seal met, and each is announced.
    assert_eq!(closes_told(&fx, a), 1);
    assert_eq!(closes_told(&fx, b), 1);
}

/// Invariant: the vault card's Lock announces the one vault it closes and no other.
/// Regression: `lock_one` closed a vault without telling the owners that follow it.
/// Owner: app
#[test]
fn a_vault_the_card_locks_is_announced_as_closed() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let a = open(&mut state, &cx, "a.kdbx", 7, 1);
    let b = open(&mut state, &cx, "b.kdbx", 8, 2);
    let fx = seen(crate::lock_one(&mut state, a, &cx).expect("a lock"));
    assert_eq!(closes_told(&fx, a), 1);
    assert_eq!(closes_told(&fx, b), 0);
    assert_eq!(state.open.each().len(), 1);
}
