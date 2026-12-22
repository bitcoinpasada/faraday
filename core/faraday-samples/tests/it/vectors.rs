//! The samples that come from published vectors are those vectors, read
//! from `tools/vectors` when the test runs. That each loads as the
//! fingerprint it states is `keys`'.

use crate::common::{json, key, vector};
use unicode_normalization::UnicodeNormalization;

/// The texts of a JSON list.
fn texts(list: &serde_json::Value) -> Vec<String> {
    let all = list.as_array().expect("a list");
    all.iter()
        .map(|t| t.as_str().expect("text").to_owned())
        .collect()
}

/// The mnemonics of the case of `slip39/vectors.json` whose description
/// begins `number.`.
fn slip39_case(number: usize) -> Vec<String> {
    let case = &json("slip39/vectors.json")[number - 1];
    let said = case[0].as_str().expect("a description");
    assert!(said.starts_with(&format!("{number}. ")), "{said}");
    texts(&case[1])
}

/// Invariant: Every sample taken from a published vector is that vector, word for word: BIP-39's, its Japanese one, SLIP-39's, codex32's and the Seed XOR set.
/// Regression: A sample is replaced by a key made here, so what Practice offers as a published key is one nobody else can check.
/// Owner: domain
#[test]
fn the_samples_from_published_vectors_are_those_vectors() {
    let bip39 = &json("bip39/vectors.json")["english"][0][1];
    // Faraday reads a Japanese word in its published or its NFKD form; the
    // sample is the vector's words in the second, one space between them.
    let japanese = json("bip39/test_JP_BIP39.json")[0]["mnemonic"].clone();
    let japanese: String = japanese.as_str().expect("words").nfkd().collect();
    let codex32 = json("bip93/vectors.json");
    let xor = vector("xor/12-words-2-parts.txt");
    let line = |tag: &str| {
        let found = xor.lines().find_map(|l| l.strip_prefix(tag));
        found.expect("a line").trim().to_owned()
    };
    for (name, published) in [
        (
            "sample_abandon",
            vec![bip39.as_str().expect("words").to_owned()],
        ),
        ("sample_japanese", vec![japanese]),
        ("sample_slip39_one", slip39_case(1)),
        ("sample_slip39_two_of_three", slip39_case(4)),
        ("sample_slip39_groups", slip39_case(37)),
        (
            "sample_codex32_secret",
            vec![
                codex32["secrets"][0]["string"]
                    .as_str()
                    .expect("text")
                    .to_owned(),
            ],
        ),
        (
            "sample_codex32_shares",
            texts(&codex32["sets"][0]["shares"]),
        ),
        (
            "sample_xor",
            vec![line("part 1 words: "), line("part 2 words: ")],
        ),
    ] {
        assert_eq!(key(name).parts, published, "{name}");
    }
    assert_eq!(key("sample_xor").combined, line("seed words: "));
}
