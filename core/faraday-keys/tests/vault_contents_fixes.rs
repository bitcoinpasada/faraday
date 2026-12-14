//! Inside a vault: whether a vault's key record holds a session key as it is, and the
//! made-online mark a key takes from a held key of the same words.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples mint their own work token and keys; library code does not"
)]

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;
use faraday_keys::Keys;
use faraday_keys::vault::{self, Names, OpenVaults, SEAL_RANDOM_LEN};
use faraday_vault::records::{field, kind};
use faraday_vault::{Cost, Record};

const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// A token for the tests' key work, counting nothing (`docs/COMPUTE.md`
/// §3). Cheap.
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

/// A store that writes the names the app writes.
fn store() -> OpenVaults {
    let s = |t: &'static str| t;
    let mut store = OpenVaults::default();
    store.set_names(Names {
        group_keys: s("Seeds"),
        group_wallets: s("Wallets"),
        group_notes: s("Notes"),
        group_sheets: s("Sheets"),
        group_gpg: s("GPG keys"),
        group_secure_boot: s("Secure Boot"),
        group_wallet_shares: s("Wallet shares"),
        group_passphrases: s("Passphrases"),
        group_shares: s("Codex32 shares"),
        title_key: s("Key {fingerprint}"),
        title_note: s("Note"),
        title_passphrase: s("Passphrase for {for}"),
        title_share: s("Codex32 share for {for}"),
        title_secure_boot: s("Secure Boot keys"),
    });
    store
}

/// The cheapest cost a vault is made at: 8 MiB, one pass, one lane.
const COST: Cost = Cost {
    memory_kib: 8192,
    passes: 1,
    lanes: 1,
};

/// A vault with no record, of the smallest size, under `passphrase`.
fn empty(c: &Compute, passphrase: &str) -> Vec<u8> {
    vault::create(
        c,
        [7u8; 16],
        "Test",
        COST,
        passphrase,
        &[7u8; SEAL_RANDOM_LEN],
        None,
    )
    .expect("a vault")
}

/// Invariant: a vault's key record holds a session key as it is only where it has the key's words and the key's own passphrase, or no passphrase for a key loaded with none.
/// Regression: a record of the same words was taken to hold the key whatever passphrase either had, so the session pane marked a key In a vault that the vault held under another passphrase (main 8cb513597)
/// Owner: domain
#[test]
fn a_key_record_holds_a_key_only_under_the_keys_own_passphrase() {
    let c = compute();
    let m = Mnemonic::parse(&c, Language::English, ABANDON).expect("words");
    let words = faraday_vault::records::words_payload(&m);
    let mut store = store();
    let (id, _) = store.unlock(&c, empty(&c, "pass"), "pass").expect("opens");
    let bare = store
        .insert(id, Record::new(kind::KEY).with(field::KEY, &words))
        .expect("kept");
    let with = store
        .insert(
            id,
            Record::new(kind::KEY)
                .with(field::KEY, &words)
                .with(field::KEY_PASSPHRASE, b"other"),
        )
        .expect("kept");

    let mut keys = Keys::on(Network::Mainnet, true);
    let plain = keys
        .add_words_with(&c, ABANDON, "", "", None)
        .expect("a key");
    let other = keys
        .add_words_with(&c, ABANDON, "other", "", None)
        .expect("a key");
    assert_eq!(keys.info(0).map(|k| k.fingerprint), Some(plain));
    assert_eq!(keys.info(1).map(|k| k.fingerprint), Some(other));

    let holds = |at: usize, k: usize| {
        let r = store
            .records(id)
            .of(kind::KEY)
            .find(|(i, _)| *i == at)
            .expect("a key record");
        store.key_record_holds(&c, &keys, id, r, k, true)
    };
    assert!(holds(bare, 0), "no passphrase, as the key has none");
    assert!(holds(with, 1), "the key's own passphrase");
    assert!(!holds(bare, 1), "the same words with no passphrase");
    assert!(!holds(with, 0), "the same words under a passphrase");
}

/// Invariant: a key added beside a held key marked as written on an online computer, with the same words under another passphrase, is marked as written online as it joins.
/// Regression: the mark was given only to keys held when it came and to its own fingerprint, so the same words typed or loaded later under another passphrase went unmarked (main ce53af72b)
/// Owner: domain
#[test]
fn a_key_added_later_with_a_marked_keys_words_under_another_passphrase_is_marked() {
    let c = compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    let marked = keys
        .add_words_with(&c, ABANDON, "", "", None)
        .expect("a key");
    keys.note_made_online(marked);
    let later = keys
        .add_words_with(&c, ABANDON, "another", "", None)
        .expect("a key");
    assert_ne!(later, marked);
    assert!(keys.made_online(later));
}
