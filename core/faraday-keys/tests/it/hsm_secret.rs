//! Core Lightning's `hsm_secret` as a source of Lightning node key
//! (`docs/decisions/F228.md`).
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples mint their own work token and keys; library code does not"
)]

use faraday_bip::bip39::Language;
use faraday_crypto::work::Compute;
use faraday_keys::hsm_node::{WordsRefusal, node_from_words};
use faraday_keys::hsm_secret::{MNEMONIC_MAX_LEN, Refusal, needs_passphrase, node_from_file};
use faraday_text::secret::SecretText;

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

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

fn id_of(node: &faraday_keys::lightning::Node) -> String {
    String::from(&*faraday_crypto::hex::encode_string(node.public()))
}

/// A plain secret of 0x01 bytes, as Core Lightning's own test of
/// `lightning-hsmtool encrypt` writes it.
const ONES_ID: &str = "026f61d7ee82f937f9697f4f3e44bfaaa25849cc4f526b3a57326130eba6346002";
/// That secret sealed by libsodium under the passphrase `test_password`,
/// as `lightning-hsmtool encrypt` seals it.
const ONES_SEALED: &str = "2c9ac8c7092b7c78712ceb9178be048d98c4a5871ae4eea739d8aa473e0fd750242028ee9acd86ecc6131d72cbc725c6efda4fb84ff06ba6c9b8eba2bfad6001a618eab8d79b30b911";

/// Invariant: A plain 32-byte hsm_secret gives the node id Core Lightning's own test names for it.
/// Regression: The node key is derived with another salt or info than hsmd's HKDF, so the node is not the person's.
/// Owner: domain
#[test]
fn lightning_a_plain_hsm_secret_gives_its_node_id() {
    let c = compute();
    let node = node_from_file(&c, &[1u8; 32], &SecretText::new()).expect("plain");
    assert_eq!(id_of(&node), ONES_ID);
}

/// Invariant: An hsm_secret sealed by lightning-hsmtool opens under its passphrase to the node id Core Lightning names.
/// Regression: The Argon2 parameters or the secretstream's header and subkey are read differently from libsodium's, so a sealed secret does not open.
/// Owner: domain
///
/// At Core Lightning's own Argon2 cost (256 MiB, three passes): about a second in the debug build.
#[test]
fn lightning_an_encrypted_hsm_secret_opens_under_its_passphrase() {
    let c = compute();
    let node =
        node_from_file(&c, &hex(ONES_SEALED), &SecretText::of("test_password")).expect("opens");
    assert_eq!(id_of(&node), ONES_ID);
}

/// Invariant: A sealed hsm_secret opened under a wrong passphrase, or with a changed byte in its body or its tag, is refused as one opening refusal.
/// Regression: The tag is computed over less than the whole body, or a failed tag is not checked, so a damaged secret opens as another node.
/// Owner: domain
///
/// Three openings at Core Lightning's own Argon2 cost: a few seconds in the debug build.
#[test]
fn lightning_a_wrong_passphrase_or_a_changed_byte_is_one_refusal() {
    let c = compute();
    let sealed = hex(ONES_SEALED);
    let wrong = node_from_file(&c, &sealed, &SecretText::of("test_passwore"));
    assert_eq!(wrong.err(), Some(Refusal::Opening));
    for at in [40, 72] {
        let mut changed = sealed.clone();
        changed[at] ^= 0x01;
        let got = node_from_file(&c, &changed, &SecretText::of("test_password"));
        assert_eq!(got.err(), Some(Refusal::Opening), "byte {at}");
    }
}

/// Invariant: An hsm_secret file shorter than 32 bytes or longer than the longest mnemonic form is refused by its length.
/// Regression: A length bound is off by one, so a cut file reads as a mnemonic or a plain secret.
/// Owner: domain
#[test]
fn lightning_a_file_shorter_than_32_bytes_or_too_long_is_refused() {
    let c = compute();
    let pass = SecretText::of("test_password");
    for len in [31, MNEMONIC_MAX_LEN + 1] {
        let got = node_from_file(&c, &vec![1u8; len], &pass);
        assert_eq!(got.err(), Some(Refusal::Length), "{len} bytes");
    }
}

const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const RITUAL: &str = "ritual idle hat sunny universe pluck key alpha wing cake have wedding";
/// SHA-256 of the 64-byte BIP-39 seed of `RITUAL` under `test_passphrase`,
/// what Core Lightning writes before the words.
const RITUAL_HASH: &str = "61ce9e277eb9894701400a422e43ba27c7d9d10b72bad52c16a411d2dbaf82f1";

fn mnemonic_file(hash: &[u8], text: &str) -> Vec<u8> {
    let mut file = hash.to_vec();
    file.extend_from_slice(text.as_bytes());
    file
}

/// Invariant: An hsm_secret in mnemonic form, with and without a passphrase, gives the node ids Core Lightning's test suite names.
/// Regression: The secret is taken from the seed's other half, or the zero hash is not read as no passphrase.
/// Owner: domain
#[test]
fn lightning_a_mnemonic_hsm_secret_gives_the_node_id_core_lightning_has() {
    let c = compute();
    let none = mnemonic_file(&[0u8; 32], ABANDON);
    assert!(!needs_passphrase(&none));
    let node = node_from_file(&c, &none, &SecretText::new()).expect("no passphrase");
    assert_eq!(
        id_of(&node),
        "03653e90c1ce4660fd8505dd6d643356e93cfe202af109d382787639dd5890e87d"
    );

    let with = mnemonic_file(&hex(RITUAL_HASH), RITUAL);
    assert!(needs_passphrase(&with));
    let node = node_from_file(&c, &with, &SecretText::of("test_passphrase")).expect("passphrase");
    assert_eq!(
        id_of(&node),
        "039020371fb803cd4ce1e9a909b502d7b0a9e0f10cccc35c3e9be959c52d3ba6bd"
    );
}

/// Invariant: A mnemonic hsm_secret refuses a passphrase whose seed hashes to another value, and any passphrase for words written without one.
/// Regression: The stored hash is not compared, or a passphrase on words without one is used, so another node is given.
/// Owner: domain
#[test]
fn lightning_a_mnemonic_hsm_secret_with_the_wrong_passphrase_is_refused() {
    let c = compute();
    let with = mnemonic_file(&hex(RITUAL_HASH), RITUAL);
    for wrong in ["", "test_passphrasf"] {
        let got = node_from_file(&c, &with, &SecretText::of(wrong));
        assert_eq!(got.err(), Some(Refusal::Passphrase), "{wrong:?}");
    }
    // Core Lightning refuses a passphrase for words that have none.
    let none = mnemonic_file(&[0u8; 32], ABANDON);
    let got = node_from_file(&c, &none, &SecretText::of("test_passphrase"));
    assert_eq!(got.err(), Some(Refusal::PassphraseNotNeeded));
}

/// Invariant: A passphrase BIP-39 cannot take on a mnemonic hsm_secret, not printable ASCII or too long, has its own refusal, not the wrong-passphrase one.
/// Regression: The BIP-39 error is mapped to the wrong-passphrase refusal, so the person is told the passphrase is wrong when it cannot be typed.
/// Owner: domain
#[test]
fn lightning_a_mnemonic_hsm_secret_with_a_passphrase_bip39_cannot_take_has_its_own_refusal() {
    let c = compute();
    let with = mnemonic_file(&hex(RITUAL_HASH), RITUAL);
    let got = node_from_file(&c, &with, &SecretText::of("café"));
    assert_eq!(got.err(), Some(Refusal::PassphraseNotAscii));
    let long = SecretText::of(&"a".repeat(257));
    let got = node_from_file(&c, &with, &long);
    assert_eq!(got.err(), Some(Refusal::PassphraseTooLong));
}
/// Invariant: A mnemonic hsm_secret whose text is not English BIP-39 words with their checksum, not in single-space form, holds a NUL or is not UTF-8 is refused as words, and one too long by its length.
/// Regression: The single-space form or the NUL is not checked, so words Core Lightning would read otherwise give a node.
/// Owner: domain
#[test]
fn lightning_a_mnemonic_hsm_secret_with_broken_words_is_refused() {
    let c = compute();
    let zero = [0u8; 32];
    let none = SecretText::new();
    let bad_checksum = ABANDON.replace("about", "abandon");
    let nul = ABANDON.replace("about", "abo\0ut");
    let cases = [
        (
            "bad checksum",
            mnemonic_file(&zero, &bad_checksum),
            Refusal::Words,
        ),
        (
            "trailing space",
            mnemonic_file(&zero, &format!("{ABANDON} ")),
            Refusal::Words,
        ),
        ("a NUL", mnemonic_file(&zero, &nul), Refusal::Words),
        (
            "not UTF-8",
            {
                let mut f = mnemonic_file(&zero, ABANDON);
                f.push(0xff);
                f
            },
            Refusal::Words,
        ),
        (
            "too long",
            mnemonic_file(&zero, &"abandon ".repeat(40)),
            Refusal::Length,
        ),
    ];
    for (what, file, why) in cases {
        assert_eq!(node_from_file(&c, &file, &none).err(), Some(why), "{what}");
    }
}

/// Invariant: English words, with and without a passphrase, give the node ids Core Lightning's test suite names for them.
/// Regression: Words are turned into a node through another seed half or without their passphrase.
/// Owner: domain
#[test]
fn lightning_words_give_the_node_id_core_lightning_has_for_them() {
    let c = compute();
    let abandon = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let node = node_from_words(&c, Language::English, abandon, "").expect("words");
    assert_eq!(
        id_of(&node),
        "03653e90c1ce4660fd8505dd6d643356e93cfe202af109d382787639dd5890e87d"
    );
    let ritual = "ritual idle hat sunny universe pluck key alpha wing cake have wedding";
    let node = node_from_words(&c, Language::English, ritual, "test_passphrase").expect("words");
    assert_eq!(
        id_of(&node),
        "039020371fb803cd4ce1e9a909b502d7b0a9e0f10cccc35c3e9be959c52d3ba6bd"
    );
}
/// Invariant: Typed words are told by their list: English gives Core Lightning's node, another list is refused as not English, words of no list get English's refusal, and a loaded key gives its own words' node.
/// Regression: The list is not detected before the node is made, so Spanish words are read as English ones or refused as broken words.
/// Owner: domain
#[test]
fn lightning_typed_words_and_loaded_keys_give_core_lightnings_node() {
    use faraday_bip::keys::Network;
    use faraday_keys::Keys;
    use faraday_keys::hsm_node::NodeRefusal;
    let c = compute();
    let abandon = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let mut keys = Keys::on(Network::Testnet, true);
    let node = keys.hsm_words_node(&c, abandon, "").expect("English words");
    assert_eq!(
        id_of(&node),
        "03653e90c1ce4660fd8505dd6d643356e93cfe202af109d382787639dd5890e87d"
    );
    let spanish = "ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco ábaco abierto";
    assert_eq!(
        keys.hsm_words_node(&c, spanish, "").err(),
        Some(NodeRefusal::Words(WordsRefusal::NotEnglish))
    );
    assert!(matches!(
        keys.hsm_words_node(&c, "abandon abandon", "").err(),
        Some(NodeRefusal::Words(WordsRefusal::Words(_)))
    ));
    keys.add_words(&c, abandon, "", None).expect("loads");
    let node = keys.hsm_key_node(&c, 0).expect("has words").expect("node");
    assert_eq!(
        id_of(&node),
        "03653e90c1ce4660fd8505dd6d643356e93cfe202af109d382787639dd5890e87d"
    );
}

/// Invariant: Typed words that are a public sample's are refused as Core Lightning's node on Mainnet with no demo and taken on Testnet; in the demo a node it does not list is refused and a listed one taken.
/// Regression: The sample or demo check is skipped on the words' way in, so a published node is taken on Mainnet or the demo opens a real node.
/// Owner: domain
#[test]
fn lightning_a_sample_or_unlisted_node_from_words_is_refused() {
    use faraday_bip::keys::Network;
    use faraday_keys::Keys;
    use faraday_keys::hsm_node::NodeRefusal;
    let c = compute();
    let abandon = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let mainnet = Keys::on(Network::Mainnet, true);
    assert!(matches!(
        mainnet.hsm_words_node(&c, abandon, ""),
        Err(NodeRefusal::Demo(_))
    ));
    let node = Keys::on(Network::Testnet, true)
        .hsm_words_node(&c, abandon, "")
        .expect("a sample is taken on Testnet");
    let mut unlisted = Keys::on(Network::Testnet, true);
    unlisted.set_demo(&[], &[], &[]);
    assert!(matches!(
        unlisted.hsm_words_node(&c, abandon, ""),
        Err(NodeRefusal::Demo(_))
    ));
    let mut listed = Keys::on(Network::Testnet, true);
    listed.set_demo(&[], &[], &[*node.public()]);
    assert!(listed.hsm_words_node(&c, abandon, "").is_ok());
}
