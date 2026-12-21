//! URKit's encoder vectors as foundation-ur-py states them
//! (`tools/vectors/ur`): the single-part `ur:bytes` of a 50-byte message
//! and the first twenty parts of a 256-byte message in fragments of at
//! most 30 bytes, written by Faraday's encoder and read back by its decoder.

use bitcoin::hashes::{Hash, sha256};
use faraday_codec::ur::{Decoder, Encoder, Message, decode_single, encode_bytes};

const VECTORS: &str = include_str!("../../../../tools/vectors/ur/vectors.json");

/// The message the vector file's `source` names: `make_message(length,
/// "Wolf")`, xoshiro256** seeded with the four big-endian words of
/// SHA-256 of `Wolf`, one byte per draw (the top byte of the 64 bits).
fn make_message(length: usize) -> Vec<u8> {
    let digest = sha256::Hash::hash(b"Wolf").to_byte_array();
    let mut s = [0u64; 4];
    for (w, c) in s.iter_mut().zip(digest.chunks_exact(8)) {
        *w = u64::from_be_bytes(c.try_into().unwrap());
    }
    (0..length)
        .map(|_| {
            let r = s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
            let t = s[1] << 17;
            s[2] ^= s[0];
            s[3] ^= s[1];
            s[1] ^= s[2];
            s[0] ^= s[3];
            s[2] ^= t;
            s[3] = s[3].rotate_left(45);
            (r >> 56) as u8
        })
        .collect()
}

/// A vector file of the keys read here and no others: a key added when the file is refreshed
/// would go unread.
fn expect_keys(v: &serde_json::Value) {
    let mut top: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    top.sort_unstable();
    assert_eq!(top, ["multipart", "single_part", "source"]);
    for (part, keys) in [
        ("single_part", &["message_length", "ur"][..]),
        (
            "multipart",
            &["max_fragment_len", "message_length", "parts"][..],
        ),
    ] {
        let mut found: Vec<&str> = v[part]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        found.sort_unstable();
        assert_eq!(found, keys, "{part}");
    }
}

/// Invariant: the single-part `ur:bytes` of the vector's 50-byte message is the published string, and reading it back gives the message.
/// Regression: a wrong CBOR framing, byteword or checksum in the single-part writer or reader would make every `ur:bytes` Faraday shows unreadable by other wallets.
/// Owner: domain
#[test]
fn the_single_part_ur_is_the_published_one() {
    let v: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
    expect_keys(&v);
    let single = &v["single_part"];
    let message = make_message(single["message_length"].as_u64().unwrap() as usize);
    let ur = single["ur"].as_str().unwrap();
    assert_eq!(encode_bytes(&message).as_str(), ur);
    let Ok(Message::Bytes(back)) = decode_single(ur) else {
        panic!("not a bytes message");
    };
    assert_eq!(&back[..], &message[..]);
}

/// Invariant: the first parts of the vector's 256-byte message are the published strings, one for one, and the published parts rebuild the message.
/// Regression: a different fragment split, degree choice or mix of fragments in the fountain encoder would show animations other wallets cannot finish.
/// Owner: domain
#[test]
fn the_animation_parts_are_the_published_ones() {
    let v: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
    expect_keys(&v);
    let multi = &v["multipart"];
    let message = make_message(multi["message_length"].as_u64().unwrap() as usize);
    let max = multi["max_fragment_len"].as_u64().unwrap() as usize;
    let parts: Vec<&str> = multi["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect();
    assert!(!parts.is_empty());

    let mut encoder = Encoder::bytes(&message, max).unwrap();
    for (i, expected) in parts.iter().enumerate() {
        assert_eq!(encoder.next_part().as_str(), *expected, "part {}", i + 1);
    }

    let mut decoder = Decoder::new();
    for part in &parts {
        decoder.receive(part).unwrap();
    }
    assert!(decoder.is_complete());
    let Some(Message::Bytes(back)) = decoder.message() else {
        panic!("not a bytes message");
    };
    assert_eq!(&back[..], &message[..]);
}
