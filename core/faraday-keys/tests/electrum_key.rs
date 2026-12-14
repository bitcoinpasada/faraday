//! What a person who kept an Electrum seed would notice when it is added
//! (`docs/KEY-FORMS.md` §8), against Electrum's own wallet tests
//! (`tools/vectors/electrum`, from Electrum's `tests/test_wallet_vertical.py`
//! and `tests/test_mnemonic.py`).
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples mint their own work token and keys; library code does not"
)]

use faraday_bip::bitcoin::base58;
use faraday_bip::electrum::{Error, SeedType};
use faraday_bip::keys::{Fingerprint, Network};
use faraday_crypto::work::Compute;
use faraday_keys::electrum::ElectrumError;
use faraday_keys::{CopyCheck, Keys, Reveal};
use serde_json::Value;

const VECTORS: &str = include_str!("../../../tools/vectors/electrum/vectors.json");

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

/// The master fingerprint an Electrum wallet's keystore key names: its own
/// at the master (standard), its parent's at `m/0h` (segwit).
fn master_fingerprint(key: &str, seed_type: SeedType) -> Fingerprint {
    let bytes = base58::decode_check(key).unwrap();
    match seed_type {
        SeedType::Standard => {
            let mut xpub = bytes.clone();
            xpub[..4].copy_from_slice(&[0x04, 0x88, 0xb2, 0x1e]);
            let xpub = faraday_bip::bitcoin::bip32::Xpub::decode(&xpub).unwrap();
            Fingerprint(xpub.fingerprint().to_bytes())
        }
        SeedType::Segwit => Fingerprint(bytes[5..9].try_into().unwrap()),
    }
}

/// Invariant: Electrum's standard and segwit seeds, with and without an extension, load as the key of Electrum's own wallet for them, keep their seed type, and lend their words and extension only for a paper form, never as BIP-39 words.
/// Regression: An Electrum seed loads as another key (its words read as BIP-39's, its extension dropped or taken unnormalised), so the wallet signed for is not the Electrum wallet, or its words leave as BIP-39 words.
/// Owner: domain
#[test]
fn an_electrum_seed_loads_as_electrums_wallet_key() {
    let c = compute();
    let v: Value = serde_json::from_str(VECTORS).unwrap();
    for case in v["wallets"].as_array().unwrap() {
        let words = case["words"].as_str().unwrap();
        let extension = case["passphrase"].as_str().unwrap();
        let seed_type = match case["type"].as_str().unwrap() {
            "standard" => SeedType::Standard,
            _ => SeedType::Segwit,
        };
        let mut keys = Keys::on(Network::Mainnet, true);
        let fp = keys.add_electrum(&c, words, extension, "").unwrap();
        assert_eq!(
            fp,
            master_fingerprint(case["xpub"].as_str().unwrap(), seed_type)
        );
        let info = keys.info(0).unwrap();
        assert_eq!(info.electrum, Some(seed_type));
        assert_eq!(info.word_count, None);
        assert!(!info.has_passphrase);
        assert_eq!(&*keys.electrum_words(0, Reveal::PaperForm), words);
        assert_eq!(&*keys.electrum_extension(0, Reveal::PaperForm), extension);
        assert_eq!(&*keys.electrum_words(0, Reveal::Words), "");
        assert_eq!(&*keys.reveal(0, Reveal::Words), "");
        assert_eq!(&*keys.reveal(0, Reveal::PaperForm), "");
    }
}

/// Invariant: Words on the English list that are a 2FA Electrum seed, no Electrum seed (a BIP-39 phrase among them), or not 12 or 13 words are refused with their reason, and nothing is loaded.
/// Regression: A 2FA seed or a BIP-39 phrase is loaded as an Electrum seed, giving a key whose wallet is not the one the paper belongs to.
/// Owner: domain
#[test]
fn a_2fa_seed_and_words_that_are_no_electrum_seed_are_refused() {
    let c = compute();
    let mut keys = Keys::on(Network::Mainnet, true);
    let two_fa = "science dawn member doll dutch real can brick knife deny drive list";
    let bip39 = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let segwit = "bitter grass shiver impose acquire brush forget axis eager alone wine silver";
    for (words, why) in [
        (two_fa, Error::TwoFactor),
        (bip39, Error::NotElectrum),
        (&segwit[..segwit.rfind(' ').unwrap()], Error::NotElectrum),
    ] {
        assert_eq!(
            keys.add_electrum(&c, words, "", ""),
            Err(ElectrumError::Seed(why)),
            "{words}"
        );
    }
    assert_eq!(
        keys.add_electrum(
            &c,
            "abandon ability able about above absent absorb abstract absurd abuse access zzzz",
            "",
            ""
        ),
        Err(ElectrumError::Seed(Error::NotElectrum))
    );
    assert_eq!(keys.len(), 0);
}

/// Invariant: A typed-back copy of an Electrum key's words, and of its extension, matches it when Electrum's normalisation makes them the same (capitals, accents, spaces); a word that differs, or one left out, is named by its place, and another extension does not match.
/// Regression: A correct copy written in capitals is said not to match, or a copy with another extension is said to match, so a paper copy is judged wrongly.
/// Owner: domain
#[test]
fn a_copy_in_capitals_matches_and_another_extension_does_not() {
    let c = compute();
    let words = "bitter grass shiver impose acquire brush forget axis eager alone wine silver";
    let mut keys = Keys::on(Network::Mainnet, true);
    keys.add_electrum(&c, words, "Électrum Pass", "").unwrap();
    let upper = words.to_uppercase();
    assert_eq!(
        keys.electrum_words_match(0, &upper),
        Some(CopyCheck::Matches)
    );
    assert_eq!(
        keys.electrum_extension_matches(0, "  electrum   pass "),
        Some(true)
    );
    assert_eq!(
        keys.electrum_extension_matches(0, "electrum pas"),
        Some(false)
    );
    assert_eq!(
        keys.electrum_words_match(0, &words.replace("silver", "gold")),
        Some(CopyCheck::WrongWord(12))
    );
    assert_eq!(
        keys.electrum_words_match(0, &words.replace("grass", "glass")),
        Some(CopyCheck::WrongWord(2))
    );
    // Eleven of the twelve: the twelfth is the one that differs.
    let short = &words[..words.rfind(' ').unwrap()];
    assert_eq!(
        keys.electrum_words_match(0, short),
        Some(CopyCheck::WrongWord(12))
    );
    assert_eq!(keys.electrum_word_count(0), Some(12));
}
