//! Electrum's seed words against Electrum's own test cases
//! (`tools/vectors/electrum`, taken from Electrum's `tests/test_mnemonic.py`
//! and `tests/test_wallet_vertical.py`): the seed type of a text, and the
//! 64-byte seed of words and an extension in five languages. The wallet
//! a seed makes is held where its path and script are chosen
//! (`faraday-keys`, `faraday-wallets`).

use crate::common::unhex;
use faraday_bip::electrum::{self, Error, SeedType};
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
