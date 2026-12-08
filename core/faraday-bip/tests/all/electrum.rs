//! Electrum's seed words against Electrum's own test cases
//! (`tools/vectors/electrum`, taken from Electrum's `tests/test_mnemonic.py`
//! and `tests/test_wallet_vertical.py`): the seed type of a text, the
//! 64-byte seed of words and an extension in five languages, and the
//! keystore key and first addresses of a standard and a segwit wallet.

use crate::common::unhex;
use faraday_bip::bitcoin::bip32::{ChildNumber, DerivationPath};
use faraday_bip::bitcoin::{Address, CompressedPublicKey, Network as BtcNetwork};
use faraday_bip::electrum::{self, Error, SeedType};
use faraday_bip::keys::{MasterKey, Network, ScriptType};
use faraday_bip::slip132;
use faraday_crypto::work::Compute;
use serde_json::Value;

fn vectors() -> Value {
    let full = format!(
        "{}/../../tools/vectors/electrum/vectors.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{full}: {e}"));
    serde_json::from_str(&text).expect("json")
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_else(|| panic!("{key}"))
}

/// The name Electrum's `calc_seed_type` gives what [`electrum::seed_type`] answers.
fn type_name(answer: Result<SeedType, Error>) -> &'static str {
    match answer {
        Ok(SeedType::Standard) => "standard",
        Ok(SeedType::Segwit) => "segwit",
        Err(Error::Old) => "old",
        Err(Error::TwoFactor) => "2fa",
        Err(Error::NotElectrum) => "",
    }
}

/// Invariant: Every text of Electrum's seed-type cases gets the type Electrum's `calc_seed_type` gives it: standard, segwit, a pre-2.0 seed or a 2FA seed refused, or no Electrum seed, in any case and spacing.
/// Regression: A 2FA, a pre-2.0 or a non-seed text is taken as a standard or segwit seed, or a seed typed in capitals or with extra spaces is refused, so a key is loaded that Electrum would not make.
/// Owner: domain
#[test]
fn each_text_gets_the_seed_type_electrum_gives_it() {
    let v = vectors();
    for case in v["types"].as_array().unwrap() {
        let words = text(case, "words");
        let want = match text(case, "type") {
            "2fa_segwit" => "2fa",
            t => t,
        };
        assert_eq!(type_name(electrum::seed_type(words)), want, "{words:?}");
    }
    for case in v["seeds"].as_array().unwrap() {
        let want = match text(case, "seed_version") {
            "01" => "standard",
            "100" => "segwit",
            other => panic!("{other}"),
        };
        assert_eq!(
            type_name(electrum::seed_type(text(case, "words"))),
            want,
            "{}",
            text(case, "name")
        );
    }
}

/// Invariant: Electrum's words and extension stretch to the 64-byte seed Electrum's `mnemonic_to_seed` makes, in five languages, with and without an extension in capitals, accents, CJK and combining marks.
/// Regression: The words or the extension are normalised otherwise than Electrum does (case, accents, spaces, CJK, a final sigma), so the key loaded is not the one Electrum makes from the same paper.
/// Owner: domain
#[test]
fn words_and_extension_stretch_to_electrums_seed() {
    let c = Compute::unchecked();
    let v = vectors();
    for case in v["seeds"].as_array().unwrap() {
        let seed = electrum::seed(&c, text(case, "words"), text(case, "passphrase"));
        assert_eq!(
            seed.expose().as_slice(),
            unhex(text(case, "bip32_seed")).as_slice(),
            "{}",
            text(case, "name")
        );
    }
    let basic = &v["basic"];
    let seed = electrum::seed(&c, text(basic, "words"), text(basic, "passphrase"));
    assert_eq!(
        seed.expose().as_slice(),
        unhex(text(basic, "bip32_seed")).as_slice()
    );
}

/// Invariant: An Electrum seed's wallet, standard at the master and segwit at m/0h, has the keystore key and first receive and change addresses Electrum's own wallet tests list, with and without an extension.
/// Regression: A standard or segwit Electrum seed's wallet is built at another path or script, so its addresses are not the Electrum wallet's and its coins are not seen.
/// Owner: domain
#[test]
fn an_electrum_seeds_wallet_is_electrums() {
    let c = Compute::unchecked();
    let v = vectors();
    for case in v["wallets"].as_array().unwrap() {
        let words = text(case, "words");
        let seed_type = electrum::seed_type(words).unwrap();
        let master = MasterKey::from_seed(
            &c,
            &electrum::seed(&c, words, text(case, "passphrase")),
            Network::Mainnet,
        );
        let hardened = |i| ChildNumber::from_hardened_idx(i).unwrap();
        let normal = |i| ChildNumber::from_normal_idx(i).unwrap();
        let (account, script) = match seed_type {
            SeedType::Standard => (DerivationPath::master(), ScriptType::Legacy),
            SeedType::Segwit => (
                DerivationPath::from(vec![hardened(0)]),
                ScriptType::NativeSegwit,
            ),
        };
        assert_eq!(text(case, "type"), type_name(Ok(seed_type)));
        let xpub = master.derive(&c, &account).to_xpub(&c);
        assert_eq!(
            slip132::encode_xpub(&xpub, script).as_str(),
            text(case, "xpub"),
            "{}",
            text(case, "name")
        );
        for (chain, key) in [(0, "receive"), (1, "change")] {
            let path = account.extend([normal(chain), normal(0)]);
            let pk = CompressedPublicKey(master.derive(&c, &path).to_xpub(&c).public_key);
            let address = match seed_type {
                SeedType::Standard => Address::p2pkh(pk, BtcNetwork::Bitcoin),
                SeedType::Segwit => Address::p2wpkh(&pk, BtcNetwork::Bitcoin),
            };
            assert_eq!(
                address.to_string(),
                text(case, key),
                "{}",
                text(case, "name")
            );
        }
    }
}

/// Invariant: Words of the English list are one sentence, one space between each, and a word not on the list gives no sentence.
/// Regression: A word not on the list is dropped, so the sentence stretched is another seed's and another key loads without a word.
/// Owner: domain
#[test]
fn a_word_not_on_the_list_gives_no_sentence() {
    assert_eq!(
        electrum::sentence("abandon  zoo\tability")
            .unwrap()
            .as_str(),
        "abandon zoo ability"
    );
    assert!(electrum::sentence("abandon zooo").is_none());
}
