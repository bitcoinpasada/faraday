//! What is remembered of a vault once it is locked (`docs/VAULT.md` §11): what its file holds, for
//! the Backups page to list its wallets by.

use faraday_app_test::{TestView, seen};
use faraday_kernel::vaults::{Change, Close, Read};
use faraday_kernel::{AnyChange, ChangeId, Ctx, Feature, FileId, route};
use faraday_keys::job::StretchJob;
use faraday_keys::vault::VaultId;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use super::plan_seals::lock;
use crate::tests::start;
use crate::{Msg, State, Vaults};

/// The testkit's vault of the Spending wallet, its seed and its plan, opened, and its seeds worked
/// out by the job the owner starts.
fn opened(cx: &Ctx<'_>, view: &TestView) -> (State, VaultId) {
    let mut state = start(view);
    let file = faraday_testkit::files_plan_vault().expect("the testkit's vault");
    let opened = faraday_vault_unlock::Opened {
        stretched: StretchJob::open(file.clone(), SecretText::of("test vault"))
            .run(faraday_app_test::test_compute()),
        file: FileId::minted(1),
        name: Text::of("v.kdbx"),
        key_file: None,
        sha: Some(faraday_crypto::sha256(&file)),
    };
    let fx = seen(Vaults::update(
        &mut state,
        Msg::Opened(Box::new(opened)),
        cx,
    ));
    for job in fx.jobs {
        let (_, done) = faraday_app_test::work(job);
        let _ = seen(route::<Vaults>(&mut state, done, cx));
    }
    let id = state.open.each()[0].id;
    (state, id)
}

/// The Savings wallet put in the vault, unsealed.
fn savings_added(state: &mut State, id: VaultId, cx: &Ctx<'_>) {
    let mut kits = faraday_testkit::kits().into_iter();
    let kit = kits.find(|k| k.id == "savings").expect("the wallet");
    let wallet = Record::new(kind::WALLET)
        .with(field::WALLET, kit.descriptor.as_bytes())
        .with(field::WALLET_NAME, b"Savings");
    assert!(state.open.store.insert(id, wallet).is_some());
    state.open.edited(id);
    // What a lock reads after an edit: a seal here waits for randomness, so the vault may be let go.
    state.open.warm(cx.compute);
    state.open.warm_kept(cx.compute, cx.view.session);
}

/// How many wallets each vault not open is remembered to hold.
fn remembered(state: &State) -> Vec<usize> {
    let all = state.remembered();
    all.iter().map(|r| r.contents.wallets.len()).collect()
}

/// The owner as it starts after the lock, from what it carried across.
fn after_the_lock(mut state: State, cx: &Ctx<'_>) -> State {
    let mut carried = faraday_kernel::Carried::empty();
    Vaults::carry(&mut state, &mut carried);
    Vaults::start(&mut carried, cx).0
}

/// Invariant: A vault locked is remembered by what its file holds: its wallets, their plans and its seeds by all 32 bytes of their ids; a wallet added is among them only once the vault was sealed with it; and it is said of that one file by its SHA-256, not of another copy seen.
/// Regression: What an open vault held was remembered as its file's, so a wallet lost with a vault let go unsealed was listed as kept in it.
/// Owner: app
/// Slow (over 0.1 s): it opens a vault and seals it.
#[test]
fn a_locked_vault_is_remembered_by_what_its_file_holds() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let (mut state, id) = opened(&cx, &view);
    assert!(
        remembered(&state).is_empty(),
        "an open vault is read itself"
    );
    let held = state.contents_of(id).expect("read as it opened");
    let keys = held.keys.as_ref().expect("the job answered");
    assert!(!keys.is_empty() && keys.iter().all(|k| k.id.is_some()));
    assert_eq!(held.plans, [held.wallets[0].id.clone()]);

    savings_added(&mut state, id, &cx);
    assert_eq!(state.contents_of(id).map(|h| h.wallets.len()), Some(2));
    let close = AnyChange::Vaults(Change::Close(Close {
        seal: false,
        idle: false,
    }));
    let ask = ChangeId {
        generation: 0,
        n: 1,
    };
    let _ = seen(route::<Vaults>(&mut state, Msg::Given(ask, close), &cx));
    let next = after_the_lock(state, &cx);
    assert_eq!(remembered(&next), [1], "let go: the file has the one");
    assert!(next.remembered()[0].contents.keys.is_some());
    let opened_file = faraday_testkit::files_plan_vault().expect("the testkit's vault");
    assert_eq!(
        next.remembered()[0].contents_file,
        Some(faraday_crypto::sha256(&opened_file)),
        "said of the file it was opened from"
    );

    // The same vault, with the randomness a seal needs.
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let (mut state, id) = opened(&cx, &view);
    savings_added(&mut state, id, &cx);
    let sealed = lock(&mut state, &cx);
    assert_eq!(sealed.len(), 1, "sealed");
    let next = after_the_lock(state, &cx);
    assert_eq!(remembered(&next), [2], "sealed: the file has both");
    let seen = next.remembered();
    assert_eq!(seen[0].contents_file, Some(sealed[0].1), "the new file");
    assert_eq!(
        seen[0].copies.len(),
        2,
        "the file it was opened from is a copy"
    );
}
