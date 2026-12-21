//! The vanity grinder against EntropyLab, which is the other
//! implementation of the same counter (`tools/reference/vanity/README.md`).
//!
//! The two vectors are EntropyLab's own output, from running its
//! `vanity-wasm` once over BIP-39's zero-entropy words: the passphrase
//! dial's first match at counter 8 and the account dial's at account 31,
//! for the prefix `bc1qq` on native SegWit.

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_bip::keys::{MasterKey, Network, ScriptType};
use faraday_bip::silent::Receiver;
use faraday_bip::vanity::{self, Key, Kind, Method};
use faraday_crypto::work::Compute;

/// BIP-39's zero entropy: "abandon … about".
fn words() -> Mnemonic {
    Mnemonic::from_entropy(Language::English, &[0u8; 16]).expect("twelve words")
}

fn master(passphrase: &[u8]) -> MasterKey {
    let c = Compute::unchecked();
    let seed = words().to_seed(&c, passphrase).expect("a seed");
    MasterKey::from_seed(&c, &seed, Network::Mainnet)
}

/// Invariant: The passphrase dial reaches, at the same counter and with the same passphrase, the address EntropyLab's grinder reaches over the same words and prefix.
/// Regression: The counter's odometer, the passphrase it writes or the account path the address is derived at differs from EntropyLab's.
/// Owner: domain
#[test]
fn the_passphrase_counter_reaches_the_address_entropylab_reaches() {
    let c = Compute::unchecked();
    let words = words();
    let out = vanity::grind(
        &c,
        &Key::Words(&words),
        &Method::Passphrase { base: b"" },
        ScriptType::NativeSegwit,
        "bc1qq",
        Network::Mainnet,
        0,
        62,
    );
    let find = out.find.expect("a find inside the first 62 candidates");
    assert_eq!(find.counter, 8);
    assert_eq!(find.suffix.as_str(), "i");
    assert_eq!(
        find.address.as_str(),
        "bc1qqv2kx2d9tv4d3epztk59dc5kymkl8pk8scu6xz"
    );
}

/// Invariant: The account dial reaches, at the same account, the address EntropyLab's grinder reaches, and it is the address of the wallet's own account there.
/// Regression: The grinder's own `purpose'/coin'` node is built with a wrong chain code or child number, or the account step is put at the wrong depth.
/// Owner: domain
#[test]
fn the_account_index_reaches_the_address_entropylab_reaches() {
    let c = Compute::unchecked();
    let master = master(b"");
    let out = vanity::grind(
        &c,
        &Key::Master(&master),
        &Method::Account,
        ScriptType::NativeSegwit,
        "bc1qq",
        Network::Mainnet,
        0,
        64,
    );
    let find = out.find.expect("a find inside the first 64 accounts");
    assert_eq!(find.account, 31);
    assert_eq!(find.suffix.as_str(), "");
    assert_eq!(
        find.address.as_str(),
        "bc1qqpat9khft6dnm9qp0nnrvpyvmyg2ytshn7gglv"
    );
    // The account the find names is the account that makes the address.
    let account = master
        .account_xpub(&c, ScriptType::NativeSegwit, find.account)
        .expect("an account");
    let address = account.address(false, 0).expect("the first address");
    assert_eq!(alloc_string(&address), find.address.as_str());
}

/// Invariant: A grind run in slices, each starting where the last one stopped, finds the same candidate and counter as one run.
/// Regression: The count of tested candidates or the counter of a find is off by one, so a sliced grind skips or repeats a candidate.
/// Owner: domain
#[test]
fn a_grind_that_stops_and_goes_on_reaches_the_same_candidate() {
    let c = Compute::unchecked();
    let words = words();
    let mut from = 0;
    let mut find = None;
    while from < 62 && find.is_none() {
        let out = vanity::grind(
            &c,
            &Key::Words(&words),
            &Method::Passphrase { base: b"" },
            ScriptType::NativeSegwit,
            "bc1qq",
            Network::Mainnet,
            from,
            3,
        );
        from += out.tested;
        find = out.find;
    }
    let find = find.expect("a find");
    assert_eq!(find.counter, 8);
    assert_eq!(find.suffix.as_str(), "i");
}

/// Invariant: A prefix is taken only if it begins with the kind's fixed prefix and then holds only the kind's characters, either case for bech32 and exactly for base58.
/// Regression: The fixed part is compared with case, or a bech32 prefix is checked against base58's characters.
/// Owner: domain
#[test]
fn a_prefix_asks_only_for_characters_an_address_of_that_kind_can_carry() {
    let bech32 = [
        ("bc1qq", true),
        ("BC1QQ", true),
        ("bc1qb", false),
        ("bc1pq", false),
    ];
    for (prefix, allowed) in bech32 {
        assert_eq!(
            vanity::can_begin(prefix, ScriptType::NativeSegwit, Network::Mainnet),
            allowed,
            "{prefix}"
        );
    }
    let base58 = [("1A", true), ("10", false), ("3A", false)];
    for (prefix, allowed) in base58 {
        assert_eq!(
            vanity::can_begin(prefix, ScriptType::Legacy, Network::Mainnet),
            allowed,
            "{prefix}"
        );
    }
}

/// Invariant: A legacy address on a test network has no fixed prefix: its first character is `m` or `n`, and base58 after it.
/// Regression: The test network's legacy address is given mainnet's `1`, or its first place is checked against the whole alphabet.
/// Owner: domain
#[test]
fn a_legacy_address_on_a_test_network_begins_with_m_or_n() {
    for (prefix, allowed) in [("m", true), ("1", false), ("mA", true), ("m0", false)] {
        assert_eq!(
            vanity::can_begin(prefix, ScriptType::Legacy, Network::Testnet),
            allowed,
            "{prefix}"
        );
    }
}

/// Invariant: The expected count is one for a fixed prefix alone, and the character set's size for each free character, the first place counting only the characters that can stand there.
/// Regression: The first place's narrower set is counted as the whole alphabet, or the fixed prefix is counted as free characters.
/// Owner: domain
#[test]
fn the_expected_count_is_one_over_the_chance_of_an_address_beginning_that_way() {
    let cases = [
        ("bc1q", ScriptType::NativeSegwit, Network::Mainnet, 1),
        ("bc1qab", ScriptType::NativeSegwit, Network::Mainnet, 1024),
        ("1Ab", ScriptType::Legacy, Network::Mainnet, 3364),
        ("mA", ScriptType::Legacy, Network::Testnet, 116),
    ];
    for (prefix, script, network, expected) in cases {
        assert_eq!(
            vanity::expected_candidates(prefix, script, network),
            expected,
            "{prefix}"
        );
    }
}

const BIP352_VECTORS: &str =
    include_str!("../../../../tools/vectors/bip352/send_and_receive_test_vectors.json");

/// Every silent payment code BIP-352's vectors publish.
fn bip352_codes() -> Vec<String> {
    fn walk(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::String(t) if t.starts_with("sp1q") => out.push(t.clone()),
            serde_json::Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            serde_json::Value::Object(o) => o.values().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let v: serde_json::Value = serde_json::from_str(BIP352_VECTORS).expect("vectors");
    let mut out = Vec::new();
    walk(&v, &mut out);
    out
}

/// Invariant: Every silent payment code BIP-352's vectors publish begins with the fixed prefix and a second character the rule allows, and each of its beginnings, in either case, is a prefix a person may ask for.
/// Regression: The set of characters that can stand second (from the scan key's first byte) is narrowed or widened, or a silent code's prefix is checked with case.
/// Owner: domain
#[test]
fn every_silent_payment_code_in_bip_352s_vectors_begins_as_the_rule_says() {
    let codes = bip352_codes();
    assert!(codes.len() >= 10, "{}", codes.len());
    let fixed = vanity::fixed_prefix(Kind::Silent, Network::Mainnet);
    let free = vanity::first_free(Kind::Silent, Network::Mainnet).expect("a first place");
    for code in &codes {
        assert!(code.starts_with(fixed), "{code}");
        let second = code[fixed.len()..].chars().next().expect("a character");
        assert!(free.contains(second), "{code}");
        // Every length of its beginning is a prefix a person may ask for,
        // upper case included.
        for n in fixed.len()..=code.len() {
            assert!(vanity::can_begin(
                &code[..n],
                Kind::Silent,
                Network::Mainnet
            ));
            assert!(vanity::can_begin(
                &code[..n].to_ascii_uppercase(),
                Kind::Silent,
                Network::Mainnet
            ));
        }
    }
    assert!(!vanity::can_begin("sp1qqa", Kind::Silent, Network::Mainnet));
    assert!(!vanity::can_begin("sp1qp", Kind::Silent, Network::Mainnet));
}

/// Invariant: A silent payment code the account dial finds is the wallet's own code at the account it names, the first account whose code begins that way.
/// Regression: The silent account dial reports a counter or tested count off by one, or derives the code at another account than the one it names.
/// Owner: domain
#[test]
fn a_silent_payment_code_a_find_names_is_the_wallets_own_at_that_account() {
    let c = Compute::unchecked();
    let master = master(b"");
    let out = vanity::grind(
        &c,
        &Key::Master(&master),
        &Method::Account,
        Kind::Silent,
        "sp1qqgz",
        Network::Mainnet,
        0,
        100_000,
    );
    let find = out.find.expect("a find");
    assert_eq!(find.counter, u64::from(find.account));
    assert_eq!(out.tested, u64::from(find.account) + 1);
    let receiver = Receiver::derive(&c, &master, find.account);
    let code = receiver.address(master.secp()).expect("a code");
    assert_eq!(code.as_str(), find.address.as_str());
    assert!(code.as_str().to_ascii_lowercase().starts_with("sp1qqgz"));
    // No account before it began that way.
    for account in 0..find.account {
        let other = Receiver::derive(&c, &master, account);
        let other = other.address(master.secp()).expect("a code");
        assert!(!other.as_str().starts_with("sp1qqgz"), "{account}");
    }
}

/// Invariant: A silent payment code the passphrase dial finds is account 0's code of the key opened with the passphrase it names.
/// Regression: The passphrase dial's silent branch derives from the base passphrase or another account than 0.
/// Owner: domain
#[test]
fn a_silent_payment_code_on_the_passphrase_dial_is_the_wallet_of_the_key_with_that_passphrase() {
    let c = Compute::unchecked();
    let words = words();
    let find = vanity::grind(
        &c,
        &Key::Words(&words),
        &Method::Passphrase { base: b"" },
        Kind::Silent,
        "sp1qqgz",
        Network::Mainnet,
        0,
        100_000,
    )
    .find
    .expect("a find");
    let opened = master(find.suffix.as_bytes());
    let receiver = Receiver::derive(&c, &opened, 0);
    let code = receiver.address(opened.secp()).expect("a code");
    assert_eq!(code.as_str(), find.address.as_str());
    assert_eq!(find.account, 0);
}

/// An address as text. `Address` is public data and formats to a
/// `String`; the grinder's own buffer is compared against it.
fn alloc_string(address: &faraday_bip::bitcoin::Address) -> String {
    format!("{address}")
}
