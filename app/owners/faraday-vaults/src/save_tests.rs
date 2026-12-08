//! Vaults' Save under a wallet's row: what it writes, and a refused put said in the note.

use faraday_app_test::{TestView, seen, with_show};
use faraday_kernel::vaults::{Change, Close};
use faraday_kernel::{AnyChange, ChangeId, Feature, Line};
use faraday_strings::EN;
use faraday_vault::records::kind;

use crate::tests::{kept_open_for_tests, start};
use crate::{Msg, State, Vaults};

/// The words of each note `fx` gave.
fn said(fx: &faraday_app_test::Seen<Msg, crate::Out>) -> Vec<String> {
    with_show(|show| {
        fx.notes
            .iter()
            .map(|n| match n.words(show) {
                Line::Fixed(t) => t.to_owned(),
                Line::Filled(t) => t.as_str().to_owned(),
            })
            .collect()
    })
}

fn wallets_in(state: &State, id: faraday_keys::vault::VaultId) -> usize {
    state.open.store.records(id).of(kind::WALLET).count()
}

/// Invariant: Save under a wallet's row writes the wallet into the one open vault once: a second Save of a wallet the vault holds already writes no second record.
/// Regression: Save had no check of its own for a wallet held (the store refuses only a key held), so two presses before the marks were read again wrote the wallet twice.
/// Owner: app
#[test]
fn a_wallet_saved_twice_is_written_once() {
    let kit = faraday_testkit::kits()[0].clone();
    let view = TestView::device()
        .with_selftest_passed()
        .with_loaded_wallet(kit);
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    let wallet = cx.view.session.wallets()[0].id;
    let _ = seen(Vaults::update(&mut state, Msg::SaveWallet(wallet), &cx));
    assert_eq!(wallets_in(&state, id), 1);
    let fx = seen(Vaults::update(&mut state, Msg::SaveWallet(wallet), &cx));
    assert_eq!(wallets_in(&state, id), 1);
    assert!(fx.notes.is_empty());
}

/// Invariant: Save under a wallet's row into a vault with no room for it writes nothing and says so in the note, in the vault's words for a record too large.
/// Regression: A refused Save did nothing at all, so the person was not told the wallet was not saved.
/// Owner: app
#[test]
fn a_wallet_save_into_a_full_vault_says_so() {
    let kit = faraday_testkit::kits()[0].clone();
    let view = TestView::device()
        .with_selftest_passed()
        .with_loaded_wallet(kit);
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    state.open.store.lower_limit(1);
    let wallet = cx.view.session.wallets()[0].id;
    let fx = seen(Vaults::update(&mut state, Msg::SaveWallet(wallet), &cx));
    assert_eq!(wallets_in(&state, id), 0);
    assert_eq!(said(&fx), vec![EN.vaults_slot_too_small.to_owned()]);
}

/// Invariant: Save under a wallet's row that arrives while a lock seals the vault writes nothing and says the vault is being sealed.
/// Regression: The Save arriving during the lock was written and wiped unsealed, or refused without a word.
/// Owner: app
#[test]
fn a_wallet_save_during_a_lock_says_the_vault_is_sealing() {
    let kit = faraday_testkit::kits()[0].clone();
    let view = TestView::device()
        .with_selftest_passed()
        .with_seeded()
        .with_answers(faraday_kernel::session::ANSWER_POOL)
        .with_loaded_wallet(kit);
    let cx = view.ctx();
    let mut state = start(&view);
    let id = kept_open_for_tests(&mut state, "a.kdbx", 7, 1);
    state.open.edited(id);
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
    let wallet = cx.view.session.wallets()[0].id;
    let fx = seen(Vaults::update(&mut state, Msg::SaveWallet(wallet), &cx));
    assert_eq!(wallets_in(&state, id), 0);
    assert_eq!(said(&fx), vec![EN.vault_save_sealing.to_owned()]);
}
