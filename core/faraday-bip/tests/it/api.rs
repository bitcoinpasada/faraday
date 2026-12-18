//! The `bip39` API's final-word candidates, its checksum check, how a
//! typed sentence is split and refused, and the passphrases it takes.

use crate::common::XorShift;
use faraday_bip::bip39::{Error, Language, MAX_PASSPHRASE_BYTES, Mnemonic, last_word_candidates};
use faraday_crypto::work::Compute;

const EN: Language = Language::English;

/// Invariant: The candidates for a mnemonic's last word are exactly the words that complete a valid mnemonic, in order, at every length.
/// Regression: The free bits are placed at another offset in the last word, or the checksum is not worked out again for each candidate.
/// Owner: domain
#[test]
fn last_word_candidates_count_and_validity() {
    let mut rng = XorShift::new(7);
    for (entropy_len, expected) in [(16, 128), (20, 64), (24, 32), (28, 16), (32, 8)] {
        let mut entropy = vec![0u8; entropy_len];
        rng.fill(&mut entropy);
        let m = Mnemonic::from_entropy(EN, &entropy).unwrap();
        let n = m.word_count();
        let first = &m.indices()[..n - 1];

        let iter = last_word_candidates(first).unwrap();
        assert_eq!(iter.len(), expected);
        let candidates: Vec<u16> = iter.collect();
        assert_eq!(candidates.len(), expected);
        assert!(
            candidates.windows(2).all(|w| w[0] < w[1]),
            "sorted and unique"
        );
        assert!(candidates.contains(&m.indices()[n - 1]));

        let mut full = first.to_vec();
        full.push(0);
        let mut valid = 0;
        for last in 0..2048u16 {
            full[n - 1] = last;
            let ok = Mnemonic::from_indices(EN, &full).is_ok();
            assert_eq!(ok, candidates.contains(&last), "{n} words, last={last}");
            valid += usize::from(ok);
        }
        assert_eq!(valid, expected);
    }
}

/// Invariant: A sentence whose last word's checksum bits do not match its entropy is refused, at 12 and at 24 words.
/// Regression: The checksum is compared over other bits than the word count's (the shift by 8 minus its bit count), or from_indices stops checking it.
/// Owner: domain
#[test]
fn bad_checksum_is_detected() {
    let c = Compute::unchecked();
    let good = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    assert!(Mnemonic::parse(&c, EN, good).is_ok());
    let bad = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon";
    assert_eq!(Mnemonic::parse(&c, EN, bad).err(), Some(Error::BadChecksum));

    // Flipping any single word of a valid mnemonic to a neighbour must be
    // caught unless the flip lands on another valid checksum.
    let m = Mnemonic::from_entropy(EN, &[0x42u8; 32]).unwrap();
    let mut words = m.indices().to_vec();
    words[0] ^= 1;
    assert_eq!(
        Mnemonic::from_indices(EN, &words).err(),
        Some(Error::BadChecksum)
    );
}

/// Invariant: A sentence is split on any white space, a word not on the list is refused at its position, and a sentence of no words or of more than twenty-four is refused by its count.
/// Regression: The position counts empty words between spaces, or parse's own limit of twenty-four words is dropped so a longer sentence overruns its buffer.
/// Owner: domain
#[test]
fn parse_locates_unknown_words() {
    let c = Compute::unchecked();
    let typo = "abandon abandon abandon abandon abandom abandon abandon abandon abandon abandon abandon about";
    assert_eq!(
        Mnemonic::parse(&c, EN, typo).err(),
        Some(Error::UnknownWord { position: 4 })
    );
    // Mixed and repeated whitespace, including the ideographic space, is fine.
    let spaced = "  abandon\tabandon abandon\u{3000}abandon abandon abandon\nabandon abandon abandon abandon abandon   about ";
    assert!(Mnemonic::parse(&c, EN, spaced).is_ok());
    assert_eq!(
        Mnemonic::parse(&c, EN, "").err(),
        Some(Error::InvalidWordCount)
    );
    let too_many = std::iter::repeat_n("abandon", 25)
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(
        Mnemonic::parse(&c, EN, &too_many).err(),
        Some(Error::InvalidWordCount)
    );
}

/// Invariant: A passphrase is taken only as printable ASCII of at most MAX_PASSPHRASE_BYTES bytes: a control character, DEL or one byte more is refused.
/// Regression: The printable range is widened to any ASCII (taking tab, newline or DEL), or the bound that sizes the salt's buffer moves by one.
/// Owner: domain
#[test]
fn passphrase_rules() {
    let c = Compute::unchecked();
    let m = Mnemonic::from_entropy(EN, &[0u8; 16]).unwrap();
    assert!(m.to_seed(&c, b" ~").is_ok());
    let refused: [&[u8]; 3] = [b"tab\there", b"nl\n", &[0x7f]];
    for bad in refused {
        assert_eq!(
            m.to_seed(&c, bad).err(),
            Some(Error::PassphraseNotAscii),
            "{bad:?}"
        );
    }
    assert!(m.to_seed(&c, &[b'a'; MAX_PASSPHRASE_BYTES]).is_ok());
    assert_eq!(
        m.to_seed(&c, &[b'a'; MAX_PASSPHRASE_BYTES + 1]).err(),
        Some(Error::PassphraseTooLong)
    );
}
