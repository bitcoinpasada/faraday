//! The self-test's gate on the ways a key or secret comes in that are not an
//! ordinary load: a private key swept, an aezeed read as a Lightning node or
//! held for Convert, and a SLIP-39 set held, given a share or rotated. Each is
//! refused while the app says the self-test has not passed, as a load is, and
//! taken again once it says it has. A store is made with the self-test's answer, and
//! one made before it passed, or handed to a job while it has not, takes no key.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples mint their own work token and keys; library code does not"
)]

use faraday_bip::bip39::Language;
use faraday_bip::keys::Network;
use faraday_bip::slip39::{GroupSpec, Share};
use faraday_crypto::work::Compute;
use faraday_keys::lightning::AEZEED_WORDS;
use faraday_keys::slip39_set::SetRefused;
use faraday_keys::sweep::Refusal as SweepRefused;
use faraday_keys::{Keys, Reveal};
use faraday_text::Text;
use faraday_text::secret::SecretText;
use serde_json::Value;

const SLIP39: &str = include_str!("../../../tools/vectors/slip39/vectors.json");

/// LND's published cipher seed (`cipherseed_test.go`), held on the test
/// network, where a sample is taken.
const AEZEED: &str = "above judge emerge veteran reform crunch system all snap please \
    shoulder vault hurt city quarter cover enlist swear success suggest drink wagon enrich body";

/// The WIF of private key 1, compressed, on Mainnet.
const WIF: &str = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";

/// A token for the tests' key work (`docs/COMPUTE.md` §3), counting
/// nothing: faraday-core's `testkit::compute` is out of this crate's
/// reach.
#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-keys' tests, which cannot reach faraday-core's testkit"
)]
fn compute() -> Compute {
    Compute::new(faraday_crypto::work::Hooks {
        count: |_| {},
        stop: || false,
        progress: |_, _| {},
    })
}

fn refused_words() -> Text {
    Text::of(faraday_strings::EN.vault_load_after_selftest)
}

fn indices(words: &str) -> [u16; AEZEED_WORDS] {
    let mut out = [0u16; AEZEED_WORDS];
    for (slot, w) in out.iter_mut().zip(words.split_whitespace()) {
        *slot = Language::English.index_of(w).unwrap();
    }
    out
}

/// SLIP-39's published vector 4 (0-based 3): a set of 2 of 3 shares.
fn slip39_shares() -> Vec<String> {
    let v: Value = serde_json::from_str(SLIP39).unwrap();
    v[3][1]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

/// Invariant: A private key is not swept before the self-test has passed.
/// Regression: The sweep asked the stick alone, so a failed self-test let a WIF in.
/// Owner: domain
#[test]
fn a_failed_self_test_sweeps_no_key() {
    let c = compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    keys.set_self_test_passed(false);
    assert_eq!(keys.sweep_read(&c, WIF), Err(SweepRefused::SelfTest));
    assert!(keys.sweep().is_none());
    assert!(!keys.holds_secret());

    keys.set_self_test_passed(true);
    assert_eq!(keys.sweep_read(&c, WIF), Ok(()));
    assert!(keys.sweep().is_some());
}

/// Invariant: An aezeed is not read as a Lightning node before the self-test has passed.
/// Regression: The node read asked neither the self-test nor the stick.
/// Owner: domain
#[test]
fn a_failed_self_test_reads_no_node() {
    let c = compute();
    let mut keys = Keys::on(Network::Testnet, true);
    keys.set_self_test_passed(false);
    let read = keys
        .aezeed_job(&indices(AEZEED), SecretText::of(""))
        .run(&c);
    assert_eq!(keys.aezeed_node(read).err(), Some(refused_words()));

    keys.set_self_test_passed(true);
    let read = keys
        .aezeed_job(&indices(AEZEED), SecretText::of(""))
        .run(&c);
    assert!(keys.aezeed_node(read).is_ok());
}

/// Invariant: A stick attached refuses an aezeed read as a Lightning node, as it refuses a load.
/// Regression: The node read asked neither the self-test nor the stick.
/// Owner: domain
#[test]
fn a_stick_attached_reads_no_node() {
    let c = compute();
    let mut keys = Keys::on(Network::Testnet, true);
    keys.set_stick_attached(Some("stick"));
    let read = keys
        .aezeed_job(&indices(AEZEED), SecretText::of(""))
        .run(&c);
    assert_eq!(
        keys.aezeed_node(read).err(),
        Some(Text::fill(
            faraday_strings::EN.stick_keys_keys_load,
            &["stick"]
        ))
    );
}

/// Invariant: An aezeed is not held for Convert before the self-test has passed.
/// Regression: Holding an aezeed asked the stick alone, so a failed self-test let it in.
/// Owner: domain
#[test]
fn a_failed_self_test_holds_no_aezeed() {
    let c = compute();
    let mut keys = Keys::on(Network::Testnet, true);
    keys.set_self_test_passed(false);
    let read = keys
        .aezeed_seed_job(&indices(AEZEED), SecretText::of(""))
        .run(&c);
    assert_eq!(keys.aezeed_hold(read).err(), Some(refused_words()));
    assert!(keys.aezeed_birthday().is_none());
    assert!(!keys.holds_secret());

    keys.set_self_test_passed(true);
    let read = keys
        .aezeed_seed_job(&indices(AEZEED), SecretText::of(""))
        .run(&c);
    assert!(keys.aezeed_hold(read).is_ok());
    assert!(keys.aezeed_birthday().is_some());
}

/// Invariant: No SLIP-39 share is held before the self-test has passed.
/// Regression: Holding a share asked the stick alone, so a failed self-test let it in.
/// Owner: domain
#[test]
fn a_failed_self_test_holds_no_share() {
    let shares = slip39_shares();
    let mut keys = Keys::on(Network::Testnet, true);
    keys.set_self_test_passed(false);
    assert_eq!(
        keys.slip39_set_hold(&shares[0]).err(),
        Some(SetRefused::SelfTest)
    );
    assert!(keys.slip39_set_facts().is_none());
    assert!(!keys.holds_secret());

    keys.set_self_test_passed(true);
    assert!(keys.slip39_set_hold(&shares[0]).is_ok());
    assert!(keys.slip39_set_facts().is_some());
}

/// Invariant: A held SLIP-39 set gives no share and no new set while the self-test has not passed.
/// Regression: Making a share and rotating a set asked the stick alone.
/// Owner: domain
#[test]
fn a_failed_self_test_makes_no_share_and_no_new_set() {
    let shares = slip39_shares();
    let mut keys = Keys::on(Network::Testnet, true);
    for s in &shares {
        keys.slip39_set_hold(s).unwrap();
    }
    let typed: Vec<u8> = shares
        .iter()
        .map(|s| Share::parse(s).unwrap().member_index())
        .collect();
    let free = (0..16u8).find(|i| !typed.contains(i)).unwrap();
    let groups = [GroupSpec {
        threshold: 2,
        count: 3,
    }];
    let random = vec![5u8; faraday_keys::slip39_random_len(16, 1, &groups)];
    let share = |keys: &Keys| {
        keys.slip39_set_share(0, free, Reveal::PaperForm)
            .map(|h| h.release().as_str().to_string())
    };
    let rotated = |keys: &Keys| {
        keys.slip39_set_rotated(1, &groups, &random, Reveal::PaperForm)
            .map(|h| h.release().len())
    };

    keys.set_self_test_passed(false);
    assert_eq!(share(&keys), Err(SetRefused::SelfTest));
    assert_eq!(rotated(&keys), Err(SetRefused::SelfTest));
    assert!(keys.slip39_set_facts().is_some());

    keys.set_self_test_passed(true);
    assert!(share(&keys).is_ok());
    assert_eq!(rotated(&keys), Ok(3));
}

/// BIP-39's first published vector (Trezor's list): twelve words.
const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
    abandon abandon about";

/// Invariant: A store is made with the self-test's answer, and one made without a pass takes no
/// key until it is told the self-test passed.
/// Regression: A store started as if the self-test had passed, so one nobody told let a key in.
/// Owner: domain
#[test]
fn a_store_made_before_the_self_test_passed_takes_no_key() {
    let c = compute();
    let mut keys = Keys::on(Network::Mainnet, false);
    assert_eq!(
        keys.add_words(&c, WORDS, "", None),
        Err(faraday_keys::Refusal::SelfTest)
    );
    assert!(keys.is_empty());
    assert!(!keys.holds_secret());

    keys.set_self_test_passed(true);
    assert!(keys.add_words(&c, WORDS, "", None).is_ok());
    assert_eq!(keys.len(), 1);
}

/// Invariant: The store a job is handed keeps the session store's answer: before the self-test
/// has passed it takes no key either.
/// Regression: A job's store was made as if the self-test had passed, whatever the session's said.
/// Owner: domain
#[test]
fn a_jobs_store_keeps_the_self_tests_answer() {
    let c = compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    keys.add_words(&c, WORDS, "", None).unwrap();
    keys.set_self_test_passed(false);

    let mut view = keys.job_view();
    assert!(!view.self_test_passed());
    assert_eq!(
        view.add_words_with(&c, WORDS, "another", "", None),
        Err(faraday_keys::Refusal::SelfTest)
    );
    assert_eq!(view.len(), 1);
}
