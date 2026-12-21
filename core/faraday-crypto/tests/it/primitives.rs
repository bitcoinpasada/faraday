//! The primitives Faraday writes itself or assembles from a library's parts: HKDF's expand,
//! the stoppable PBKDF2, BLAKE2b over its block core, the hex text of a secret and the pinned
//! page. The thin wrappers over sha2, hmac and pbkdf2 are those crates' and are checked through
//! the published vectors of their callers.

use core::sync::atomic::{AtomicUsize, Ordering};

use faraday_crypto::{
    Pinned, Plain, Zeroize, hkdf_sha256, pbkdf2_hmac_sha256, pbkdf2_hmac_sha256_block, sha256,
    work::Compute,
};

use crate::unhex;

static ZEROIZED: AtomicUsize = AtomicUsize::new(0);

/// A secret that reports every time it is wiped, so that a test can see
/// what putting one on a pinned page leaves behind.
fn counted(bytes: [u8; 32]) -> Plain<[u8; 32]> {
    Plain::new(bytes, |b| {
        b.zeroize();
        ZEROIZED.fetch_add(1, Ordering::SeqCst);
    })
}

/// Invariant: A secret handed to a pinned page is wiped where it came from, once, and the page holds it.
/// Regression: The value is copied onto the page and the moved-from copy is left as it was in the caller's frame.
/// Owner: domain
#[test]
fn pinning_a_value_wipes_where_it_came_from() {
    let before = ZEROIZED.load(Ordering::SeqCst);
    let held = Pinned::new(counted([0x5au8; 32]));
    assert_eq!(
        ZEROIZED.load(Ordering::SeqCst),
        before + 1,
        "the value handed in is wiped once"
    );
    assert_eq!(*held.expose().get(), [0x5au8; 32], "and the page holds it");
}

/// Invariant: HKDF-SHA256 from salt, key material and info gives RFC 5869's output for its test cases 1 to 3.
/// Regression: The expand's block counter, the chaining of the previous block or the cut of the last partial block changes.
/// Owner: domain
#[test]
fn hkdf_sha256_rfc5869_cases() {
    let ikm2: Vec<u8> = (0x00..=0x4f).collect();
    let salt2: Vec<u8> = (0x60..=0xaf).collect();
    let info2: Vec<u8> = (0xb0..=0xff).collect();
    // Each case: IKM, salt, info and the OKM in hex.
    type Case<'a> = (&'a [u8], &'a [u8], &'a [u8], &'a str);
    let cases: [Case; 3] = [
        (
            &[0x0b; 22],
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
            &[0xf0, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9],
            "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf\
             34007208d5b887185865",
        ),
        (
            &ikm2,
            &salt2,
            &info2,
            "b11e398dc80327a1c8e7f78c596a49344f012eda2d4efad8a050cc4c19afa97c\
             59045a99cac7827271cb41c65e590e09da3275600c2f09b8367793a9aca3db71\
             cc30c58179ec3e87c14c01d5c1f3434f1d87",
        ),
        (
            &[0x0b; 22],
            b"",
            b"",
            "8da4e775a563c18f715f802a063c5a31b8a11f5c5ee1879ec3454e5f3c738d2d\
             9d201395faa4b61a96c8",
        ),
    ];
    for (ikm, salt, info, okm) in cases {
        let want = unhex(okm);
        let mut got = vec![0u8; want.len()];
        assert_eq!(hkdf_sha256(salt, ikm, info, &mut got), Some(()));
        assert_eq!(got, want);
    }
}

fn blake2b_vec(data: &[u8], len: usize) -> Vec<u8> {
    let mut out = vec![0u8; len];
    faraday_crypto::blake2b(data, &mut out);
    out
}

/// Invariant: BLAKE2b-512 of the empty message is RFC 7693's.
/// Regression: The wrapper skips the final compression when no block was fed.
/// Owner: domain
#[test]
fn blake2b_of_the_empty_message() {
    assert_eq!(
        blake2b_vec(b"", 64),
        unhex(
            "786a02f742015903c6c6fd852552d272912f4740e15847618a86e217f71f5419\
             d25e1031afee585313896444934eb04b903a685b1448b755d56f701afe9be2ce"
        )
    );
}

/// Invariant: BLAKE2b of a message of two whole blocks and a partial one is CPython's `hashlib.blake2b`'s.
/// Regression: The buffer hands the partial last block to the block compression as a whole one.
/// Owner: domain
#[test]
fn blake2b_multi_block_input() {
    let data: Vec<u8> = (0..300).map(|i| (i % 251) as u8).collect();
    assert_eq!(
        blake2b_vec(&data, 48),
        unhex(
            "8babfe78d19949e35b6d53afca26e4e3020a44dcf304670af4c47579d01af707b922cbb9cd85078470e31e264f9f9726"
        )
    );
}

/// Invariant: A message of whole blocks has its last block compressed once, as the final block, giving CPython's `hashlib.blake2b(digest_size=48)`.
/// Regression: The buffer kind is changed so that a full last block is compressed as an ordinary block and then an empty final one.
/// Owner: domain
#[test]
fn blake2b_input_of_whole_blocks() {
    let data: Vec<u8> = (0..256).map(|i| (i % 251) as u8).collect();
    assert_eq!(
        blake2b_vec(&data[..128], 48),
        unhex(
            "a2c2acf7ce4079c02b7f38e2ef33bff531a31a7c7effe712c5348b4d616c0cba9b152679317984ec632d0c70eb11eece"
        )
    );
    assert_eq!(
        blake2b_vec(&data, 48),
        unhex(
            "21adb9e49580c4a246a658c1fc866177ea298b2962898c9a1639d57a275eee4f779994f101508b5b9f41646a06654777"
        )
    );
}

/// Invariant: A BLAKE2b digest of each length from 1 to 64 bytes is CPython's `hashlib.blake2b(digest_size=n)`, the length set in the parameter block.
/// Regression: The core is made for 64 bytes and the digest cut to the length asked, which is not BLAKE2b at that length.
/// Owner: domain
#[test]
fn blake2b_every_length_from_1_to_64() {
    // The digests of "abc" at lengths 1 to 64, end to end, hashed; the
    // 64-byte one is RFC 7693 appendix A's.
    let mut all = Vec::new();
    for len in 1..=64 {
        all.extend(blake2b_vec(b"abc", len));
    }
    assert_eq!(
        sha256(&all).to_vec(),
        unhex("9d1cdef0b728145136303c3d27212397502c10036c04beee860a12d3bdc6c8d0")
    );
}

/// Invariant: A secret's hex is written in lower case as RFC 4648's base 16, and hex is read in either case.
/// Regression: The secret's writer or the reader is switched to one case's decoder, so a key written in upper case is refused.
/// Owner: domain
#[test]
fn hex_matches_rfc_4648_base16_vectors() {
    // RFC 4648 section 10, upper case there; Faraday writes lower case.
    let vectors: [(&[u8], &str); 7] = [
        (b"", ""),
        (b"f", "66"),
        (b"fo", "666f"),
        (b"foo", "666f6f"),
        (b"foob", "666f6f62"),
        (b"fooba", "666f6f6261"),
        (b"foobar", "666f6f626172"),
    ];
    for (bytes, text) in vectors {
        assert_eq!(faraday_crypto::hex::encode_secret(bytes).as_str(), text);
        let mut out = [0u8; 8];
        let upper = text.to_ascii_uppercase();
        let n = faraday_crypto::hex::decode_into(&upper, &mut out).unwrap();
        assert_eq!(&out[..n], bytes);
    }
}

/// Invariant: The stoppable PBKDF2-HMAC-SHA256 gives RFC 7914 §11's answers and the pbkdf2 crate's at every edge of its steps, and tells its caller of the first and last round.
/// Regression: A round is lost or repeated where one step of 5,000 rounds ends and the next begins.
/// Owner: domain
#[test]
fn pbkdf2_block_agrees_with_pbkdf2_and_rfc7914() {
    let c = Compute::unchecked();
    let k = pbkdf2_hmac_sha256_block(&c, b"passwd", b"salt", 1, &mut |_| true).unwrap();
    assert_eq!(
        k.expose().to_vec(),
        unhex("55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc")
    );
    let mut seen = Vec::new();
    let k = pbkdf2_hmac_sha256_block(&c, b"Password", b"NaCl", 80_000, &mut |n| {
        seen.push(n);
        true
    })
    .unwrap();
    assert_eq!(
        k.expose().to_vec(),
        unhex("4ddcd8f60b98be21830cee5ef22701f9641a4418d04c0414aeff08876b34ab56")
    );
    assert_eq!(seen.first(), Some(&0));
    assert_eq!(seen.last(), Some(&80_000));
    for rounds in [2u32, 4_999, 5_000, 5_001, 12_345] {
        let mut want = [0u8; 32];
        pbkdf2_hmac_sha256(&c, b"pw", b"salt", rounds, &mut want);
        let got = pbkdf2_hmac_sha256_block(&c, b"pw", b"salt", rounds, &mut |_| true).unwrap();
        assert_eq!(got.expose(), &want, "{rounds} rounds");
    }
}

/// Invariant: A stretch told to stop between steps gives no key, and one of no rounds is refused.
/// Regression: The answer of the hook between steps is ignored, or no rounds gives the first block as a key.
/// Owner: domain
#[test]
fn pbkdf2_block_stops_when_told_and_refuses_no_rounds() {
    let c = Compute::unchecked();
    let mut calls = 0;
    let out = pbkdf2_hmac_sha256_block(&c, b"pw", b"salt", 100_000_000, &mut |_| {
        calls += 1;
        calls < 3
    });
    assert!(out.is_none());
    assert_eq!(calls, 3);
    assert!(pbkdf2_hmac_sha256_block(&c, b"pw", b"salt", 0, &mut |_| true).is_none());
    assert!(pbkdf2_hmac_sha256_block(&c, b"pw", b"salt", 5, &mut |_| false).is_none());
}

/// Invariant: The stoppable PBKDF2 over a passphrase longer than 64 bytes, which HMAC hashes first, gives the key Python's `hashlib` gives.
/// Regression: The long passphrase is cut to the block's 64 bytes instead of hashed.
/// Owner: domain
#[test]
fn pbkdf2_with_a_passphrase_over_64_bytes() {
    let c = Compute::unchecked();
    let mut password = vec![b'k'; 100];
    password.extend([0xff; 100]);
    let salt = b"salt".repeat(20);
    let want = unhex("7da3ef56e2002aaa2e98f7d6ad46c7793ab26a69ab25a2ebcfad6e13597ee0de");
    let block = pbkdf2_hmac_sha256_block(&c, &password, &salt, 3, &mut |_| true).unwrap();
    assert_eq!(block.expose().to_vec(), want);
}

/// Invariant: The stoppable PBKDF2 over a key of exactly 64 bytes, one whole HMAC block and not hashed first, gives the key Python's `hashlib` gives: `hashlib.pbkdf2_hmac('sha256', b'k' * 64, b'salt', 1000, 32)`.
/// Regression: The bound of the hashed passphrase moves by one, so a 64-byte key is hashed first.
/// Owner: domain
#[test]
fn pbkdf2_with_a_key_of_exactly_64_bytes() {
    let c = Compute::unchecked();
    let want = unhex("ebe48612bde5807255313042e29bb09eb61ca24b8c02d18073c2f74e22f797ac");
    let key = [b'k'; 64];
    let got = pbkdf2_hmac_sha256_block(&c, &key, b"salt", 1000, &mut |_| true).unwrap();
    assert_eq!(got.expose().to_vec(), want);
}
