//! Published BIP-39 test vectors, run through entropy → mnemonic,
//! mnemonic → entropy, and mnemonic + passphrase → seed.
//!
//! `tools/vectors/bip39/vectors.json`: Trezor's python-mnemonic vectors,
//! passphrase "TREZOR", for every language we support (the file also has
//! Russian and Turkish, which BIP-39 does not list; they are skipped).
//!
//! Every vector's sentence is also parsed as published, composed (NFC) as
//! most keyboards type it, and in NFKD: all three are the same words.

use crate::common::{hex, sentence, unhex};
use faraday_bip::bip39::{Language, Mnemonic};
use faraday_crypto::work::Compute;
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

const TREZOR: &str = include_str!("../../../../tools/vectors/bip39/vectors.json");

fn nfkd(s: &str) -> String {
    s.nfkd().collect()
}

fn check_vector(
    lang: Language,
    entropy_hex: &str,
    mnemonic: &str,
    seed_hex: &str,
    passphrase_nfkd: &[u8],
) {
    let c = Compute::unchecked();
    let entropy = unhex(entropy_hex);

    let from_entropy = Mnemonic::from_entropy(lang, &entropy).unwrap();
    let ours = sentence(lang, from_entropy.indices());
    // The vector files differ in composition form and separator; both
    // collapse under NFKD (which also maps U+3000 to U+0020).
    assert_eq!(
        nfkd(&ours),
        nfkd(mnemonic),
        "{}: entropy → mnemonic",
        lang.name()
    );
    if lang == Language::Japanese {
        assert!(ours.contains('\u{3000}'));
    } else {
        assert_eq!(ours, mnemonic);
    }

    let parsed = Mnemonic::parse(&c, lang, &nfkd(mnemonic)).unwrap();
    assert_eq!(parsed.indices(), from_entropy.indices());
    let parsed_display = Mnemonic::parse(&c, lang, &ours).unwrap();
    assert_eq!(parsed_display.indices(), from_entropy.indices());
    // As published, and composed as most keyboards type it: BIP-39 reads
    // the sentence in NFKD.
    for typed in [mnemonic.to_string(), mnemonic.nfc().collect::<String>()] {
        let p = Mnemonic::parse(&c, lang, &typed)
            .unwrap_or_else(|e| panic!("{}: {typed}: {e:?}", lang.name()));
        assert_eq!(p.indices(), from_entropy.indices(), "{}", lang.name());
    }
    assert_eq!(parsed.word_count(), entropy.len() * 3 / 4);
    assert_eq!(parsed.language(), lang);
    assert_eq!(
        hex(parsed.entropy().expose().as_bytes()),
        entropy_hex,
        "{}: mnemonic → entropy",
        lang.name()
    );

    let seed = parsed.to_seed_unchecked(&c, passphrase_nfkd).unwrap();
    assert_eq!(hex(seed.expose()), seed_hex, "{}: seed", lang.name());
}

/// Invariant: Words, entropy and seed agree with Trezor's published BIP-39 vectors in every language, whichever form the sentence is typed in.
/// Regression: The wordlist, the checksum bits, the NFKD reading of a sentence or the seed's salt or rounds are changed.
/// Owner: domain
///
/// Slow for a test (over a second in a debug build): every published
/// vector of every language runs, and each seed is a PBKDF2 of 2048
/// rounds.
#[test]
fn trezor_vectors_all_languages() {
    let json: Value = serde_json::from_str(TREZOR).unwrap();
    let mut count = 0;
    for lang in Language::ALL {
        let vectors = json[lang.name()]
            .as_array()
            .unwrap_or_else(|| panic!("no vectors for {}", lang.name()));
        assert!(!vectors.is_empty());
        for v in vectors {
            let v = v.as_array().unwrap();
            check_vector(
                lang,
                v[0].as_str().unwrap(),
                v[1].as_str().unwrap(),
                v[2].as_str().unwrap(),
                b"TREZOR",
            );
            count += 1;
        }
    }
    assert_eq!(count, 24 * Language::ALL.len());
}

/// Invariant: The seed of each published English mnemonic and passphrase, through the `to_seed` a wallet calls, is BIP-39's.
/// Regression: `to_seed` changes the passphrase before the derivation; the all-languages test goes through `to_seed_unchecked` and would not see it.
/// Owner: domain
#[test]
fn trezor_english_seed_through_public_api() {
    let c = Compute::unchecked();
    let json: Value = serde_json::from_str(TREZOR).unwrap();
    for v in json["english"].as_array().unwrap() {
        let m = Mnemonic::parse(&c, Language::English, v[1].as_str().unwrap()).unwrap();
        assert_eq!(
            hex(m.to_seed(&c, b"TREZOR").unwrap().expose()),
            v[2].as_str().unwrap()
        );
    }
}

/// Invariant: A sentence typed in full-width letters with no-break spaces reads as the same words, as BIP-39's NFKD makes it.
/// Regression: The sentence is normalised to NFD instead of NFKD, which every published vector still passes.
/// Owner: domain
#[test]
fn a_sentence_is_read_in_nfkd_whatever_form_it_is_typed_in() {
    let c = Compute::unchecked();
    let abandon = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let want = Mnemonic::parse(&c, Language::English, abandon).unwrap();
    // Full-width letters and no-break spaces are, in NFKD, the words and
    // spaces (python-mnemonic reads them so).
    let wide: String = abandon
        .chars()
        .map(|ch| match ch {
            ' ' => '\u{a0}',
            ch => char::from_u32(ch as u32 - 0x61 + 0xff41).unwrap(),
        })
        .collect();
    let got = Mnemonic::parse(&c, Language::English, &wide).unwrap();
    assert_eq!(got.indices(), want.indices());
}
