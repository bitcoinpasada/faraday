//! The mark "made on an online computer" of an open vault's record, on a key the session has.

use faraday_app_test::work;
use faraday_vault::records::{MADE_ONLINE, field};

use super::vault_key_source::{place, vault_with, view_with};
use super::*;

/// What the runtime tells the session once a vault opened, and the job it began run to its end.
fn vault_opened(state: &mut State, cx: &Ctx<'_>) -> usize {
    let vault = cx.view.vaults.open().ids().next().expect("a vault is open");
    let told = Changed::Vaults(faraday_kernel::vaults::Changed::Opened(vault));
    let fx = seen(Session::notice(state, &Notice::Shared(&told), cx));
    let jobs = fx.jobs.len();
    for job in fx.jobs {
        let (_, msg) = work(job);
        let _ = Session::update(state, msg, cx);
    }
    jobs
}

fn marks(state: &State) -> Vec<bool> {
    let ids = state.key_ids();
    ids.iter()
        .map(|id| state.key(*id).is_some_and(|k| k.made_online))
        .collect()
}

/// Adds a key, the jobs it began run to their end. How many there were.
fn add(state: &mut State, cx: &Ctx<'_>, n: u32, key: KeyInput, passphrase: Option<&str>) -> usize {
    let passphrase = passphrase.map(SecretText::of);
    let fx = give(state, cx, n, Change::AddKey(AddKey { key, passphrase }));
    let jobs = fx.jobs.len();
    for job in fx.jobs {
        let (_, msg) = work(job);
        let _ = Session::update(state, msg, cx);
    }
    jobs
}

fn words(of: &str) -> KeyInput {
    KeyInput::Words(SecretText::of(of))
}

/// A view with a vault open whose record of [`WORDS`] was written on an online computer.
fn online_vault() -> TestView {
    let (mut store, vault) = vault_with(None);
    let at = place(&store, vault);
    assert!(store.set_public(vault, at, field::KEY_FLAGS, &[MADE_ONLINE]));
    view_with(store)
}

/// Invariant: A vault's record of words written on an online computer marks the keys of those words, with a passphrase or none, that were in the session before the vault opened and those added while it is open, and no other key.
/// Regression: Only a key loaded from the record took the mark.
/// Owner: app
#[test]
fn a_vaults_online_mark_reaches_the_keys_already_here() {
    let none = TestView::device().with_selftest_passed();
    let open = online_vault();
    let mut state = started(&none);
    let other = faraday_testkit::test_seeds()[1].words;
    let _ = add(&mut state, &none.ctx(), 1, words(WORDS), None);
    let _ = add(&mut state, &none.ctx(), 2, words(other), None);
    assert_eq!(marks(&state), [false, false]);
    assert_eq!(vault_opened(&mut state, &open.ctx()), 0, "by words alone");
    assert_eq!(marks(&state), [true, false]);
    let jobs = add(&mut state, &open.ctx(), 3, words(WORDS), Some("one"));
    assert_eq!((marks(&state), jobs), (vec![true, false, true], 0));
}

/// Invariant: A key with no words, the master seed that the words of a record written on an online computer make, is marked when it is added while that vault is open, by one job for the open vaults.
/// Regression: Its words were compared, and it has none, so it was never marked.
/// Owner: app
#[test]
fn a_seed_of_a_vaults_online_words_is_marked_by_a_job() {
    // The BIP-39 seed of `WORDS` with no passphrase, worked out by Python's `hashlib.pbkdf2_hmac`.
    let seed = hex(
        "5eb00bbddcf069084889a8ab9155568165f5c453ccb85e70811aaed6f6da5fc1\
         9a5ac40b389cd370d086206dec8aa6c43daea6690f20ad3d8d48b2d2ce9e38e4",
    );
    let open = online_vault();
    let mut state = started(&open);
    let _ = vault_opened(&mut state, &open.ctx());
    let key = KeyInput::Seed(faraday_crypto::Secret::new(seed));
    assert_eq!(add(&mut state, &open.ctx(), 1, key, None), 1);
    assert_eq!(marks(&state), [true]);
    assert_eq!(vault_opened(&mut state, &open.ctx()), 0, "once");
}
