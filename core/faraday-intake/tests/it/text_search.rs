//! A line of a text is told a mnemonic exactly where a parse reads one.

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_intake::is_mnemonic_in_text;

use crate::common::compute;

/// Invariant: A line of a text that is looked through for a seed is told a mnemonic of a list exactly where a parse of it reads one: every list's words, composed and decomposed, in capitals, in full-width letters, with ideographic and doubled spaces, with a word changed, one too few and one too many.
/// Regression: A quicker search of a text's lines read fewer writings of a word than the parse, so a seed in one of them beside a public key was public.
/// Owner: domain
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "compares the search of a text with the parse itself"
)]
fn a_line_is_a_mnemonic_where_a_parse_reads_one() {
    let c = compute();
    let mut read = 0;
    for lang in Language::ALL {
        for (n, byte) in [(16usize, 0x5Au8), (24, 0x00), (32, 0xC3)] {
            let entropy: Vec<u8> = (0..n)
                .map(|i| byte.wrapping_add((i as u8).wrapping_mul(29)))
                .collect();
            let seed =
                Mnemonic::from_entropy(lang, &entropy).expect("an entropy of a seed's length");
            let shown: Vec<&str> = seed
                .indices()
                .iter()
                .map(|&i| lang.word_display(i))
                .collect();
            let nfkd: Vec<&str> = seed.indices().iter().map(|&i| lang.word_nfkd(i)).collect();
            let plain = shown.join(" ");
            let wide: String = plain
                .chars()
                .map(|ch| match ch {
                    '!'..='~' => char::from_u32(u32::from(ch) + 0xFEE0).unwrap_or(ch),
                    other => other,
                })
                .collect();
            let mut changed = shown.clone();
            changed[3] = lang.word_display((seed.indices()[3] + 1) % 2048);
            let mut unknown = shown.clone();
            unknown[5] = "zzzz";
            for text in [
                plain.clone(),
                nfkd.join(" "),
                shown.join("\u{3000}"),
                format!("  {}\r\n", shown.join("  ")),
                shown.join(","),
                plain.to_uppercase(),
                wide,
                changed.join(" "),
                unknown.join(" "),
                shown[1..].join(" "),
                format!("{plain} {}", shown[0]),
                format!("{plain} {plain} {plain}"),
                String::new(),
            ] {
                for asked in Language::ALL {
                    let parsed = Mnemonic::parse(&c, asked, &text).is_ok();
                    assert_eq!(
                        is_mnemonic_in_text(&c, asked, &text),
                        parsed,
                        "{asked:?}: {text:?}"
                    );
                    read += usize::from(parsed);
                }
            }
        }
    }
    // Four writings of each seed are read at least.
    assert!(read >= Language::ALL.len() * 3 * 4, "{read}");
}
