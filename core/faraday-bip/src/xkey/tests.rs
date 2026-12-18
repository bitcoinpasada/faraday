use alloc::string::String;
use alloc::vec::Vec;

use bitcoin::base58;

use super::{Error, decode_check, payload};

fn same_as_bitcoin(text: &str) {
    let ours = decode_check(text);
    let theirs = base58::decode_check(text).ok();
    assert_eq!(
        ours.as_deref().map(Vec::as_slice),
        theirs.as_deref(),
        "{text}"
    );
}

/// Invariant: A base58check text whose payload is not an extended key's length is refused as a wrong length.
/// Regression: the length check after decoding was dropped, so a short payload is read as a key's fields.
/// Owner: domain
#[test]
fn a_payload_of_the_wrong_length_is_refused() {
    let short = base58::encode_check(&[7u8; 20]);
    assert_eq!(payload(&short).err(), Some(Error::Length(20)));
}

/// Invariant: Faraday's wiping base58check decoder answers as the bitcoin crate's for any text: the bytes it wrote, or a refusal.
/// Regression: the carry, the leading ones or the checksum split changed, so a key text decodes to other bytes than every other wallet reads.
/// Owner: domain
///
/// Ten texts at each length of 0 to 89 bytes, each with a changed
/// character and a free text beside it.
#[test]
fn random_texts_decode_or_fail_as_the_bitcoin_crate_does() {
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for round in 0..900usize {
        let len = round % 90;
        let mut data: Vec<u8> = (0..len).map(|_| next() as u8).collect();
        // Leading zero bytes are leading ones in the text.
        let zeros = (next() % 4) as usize;
        for b in data.iter_mut().take(zeros) {
            *b = 0;
        }
        let text = base58::encode_check(&data);
        same_as_bitcoin(&text);
        assert_eq!(
            decode_check(&text).as_deref().map(Vec::as_slice),
            Some(&data[..])
        );
        // The same text with one character changed.
        let mut chars: Vec<char> = text.chars().collect();
        let at = (next() as usize) % chars.len();
        let alphabet = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz0Ol";
        let pick = alphabet
            .chars()
            .nth((next() as usize) % alphabet.len())
            .unwrap();
        chars[at] = pick;
        same_as_bitcoin(&chars.iter().collect::<String>());
        // Arbitrary text from the alphabet.
        let free: String = (0..(next() % 120) as usize)
            .map(|_| alphabet.chars().nth((next() as usize) % 58).unwrap())
            .collect();
        same_as_bitcoin(&free);
    }
}
