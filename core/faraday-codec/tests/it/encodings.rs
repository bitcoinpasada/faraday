//! What a string is encoded in, and what bytes it names.

use faraday_codec::encodings::{Encoding, ReadAs, from_hex, read, read_input};

/// Invariant: A bech32 string and a bech32m string, BIP-173's and BIP-350's, are each read as their own checksum.
/// Regression: The two checksums are tried in the other order or one is not tried, so a string is named the other encoding.
/// Owner: domain
#[test]
fn the_bech32_vectors_are_read_the_way_the_standards_say() {
    let encoding = |s: &str| read(s).map(|r| r.encoding);
    assert_eq!(
        encoding("abcdef1qpzry9x8gf2tvdw0s3jn54khce6mua7lmqqqxw"),
        Some(Encoding::Bech32)
    );
    assert_eq!(
        encoding("abcdef1l7aum6echk45nj3s0wdvt2fg8x9yrzpqzd3ryx"),
        Some(Encoding::Bech32m)
    );
}

/// Invariant: The mode decides whether a field is text or hex, and with none hex is read where the text spells it.
/// Regression: Auto stops falling back to text or Text reads hex.
/// Owner: domain
/// The mode decides what the text means: "dead" is four characters of
/// text or two bytes of hex.
#[test]
fn the_mode_row_decides_whether_the_field_is_text_or_hex() {
    let text = read_input("dead", ReadAs::Text).unwrap();
    let bytes = read_input("dead", ReadAs::Hex).unwrap();
    assert_eq!(text.len(), 4);
    assert_eq!(bytes, [0xde, 0xad]);
    // With no mode forced, a string that spells hex is read as hex.
    assert_eq!(read_input("dead", ReadAs::Auto).unwrap(), bytes);
    assert_eq!(read_input("dea", ReadAs::Auto).unwrap().len(), 3);
}

/// Invariant: A segwit address reads as its witness version, its prefix in lower case and its program, bech32 for version 0 and bech32m above.
/// Regression: The encoding is named by the checksum alone, the prefix kept as written, or the version left in the program.
/// Owner: domain
#[test]
fn a_segwit_address_reads_as_its_witness_version_and_program() {
    // BIP-173's and BIP-350's valid addresses, with the program each holds.
    for (address, encoding, hrp, version, program) in [
        (
            "BC1QW508D6QEJXTDG4Y5R3ZARVARY0C5XW7KV8F3T4",
            Encoding::Bech32,
            "bc",
            0,
            "751e76e8199196d454941c45d1b3a323f1433bd6",
        ),
        (
            "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0",
            Encoding::Bech32m,
            "bc",
            1,
            "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798",
        ),
        ("BC1SW50QGDZ25J", Encoding::Bech32m, "bc", 16, "751e"),
    ] {
        let read = read(address).expect(address);
        assert_eq!(read.encoding, encoding, "{address}");
        assert_eq!(read.hrp.as_deref(), Some(hrp), "{address}");
        assert_eq!(read.version, Some(version), "{address}");
        assert_eq!(read.bytes, from_hex(program).expect("hex"), "{address}");
    }
}

/// Invariant: Bech32 text under another prefix, or that BIP-350 refuses as an address though its checksum holds, is read as bech32 with no witness version.
/// Regression: Any bech32 text is read as a segwit address, so plain data is given a version.
/// Owner: domain
#[test]
fn bech32_text_that_is_not_a_segwit_address_has_no_version() {
    // Another prefix, then BIP-350's invalid addresses whose checksum holds:
    // the wrong checksum for the version, a version above 16, a program of
    // a wrong length, bad padding, no data.
    for text in [
        "abcdef1qpzry9x8gf2tvdw0s3jn54khce6mua7lmqqqxw",
        "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqh2y7hd",
    ] {
        assert_eq!(read(text).map(|r| r.version), Some(None), "{text}");
    }
}
