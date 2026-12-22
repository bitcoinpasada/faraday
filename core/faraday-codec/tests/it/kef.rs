//! KEF's text forms (`docs/KEF.md` §5): what is written reads back, leading
//! zero bytes included, and text that is not canonical is not read.

use faraday_codec::kef::{
    BASE43_MAX, Form, base32_decode, base43_decode, base43_encode, base64_decode, encode,
    recognize, wrap,
};

/// Invariant: Base43 keeps leading zero bytes and writes Electrum's digits, and refuses a character outside its alphabet.
/// Regression: The leading zeros are dropped in the big-number conversion, or the digits are written in the other order.
/// Owner: domain
#[test]
fn base43_keeps_leading_zero_bytes() {
    for bytes in [
        &b""[..],
        &[0],
        &[0, 0, 1],
        &[0, 0, 0xff, 0xfe, 0xfd],
        &[0xff; 40],
    ] {
        assert_eq!(base43_decode(&base43_encode(bytes)).unwrap(), bytes);
    }
    // Electrum's base43: 43 is "10", and 2 leading zeros are 2 leading "0".
    assert_eq!(base43_encode(&[43]), "10");
    assert_eq!(base43_encode(&[0, 0, 5]), "005");
    assert!(base43_decode("lower").is_none());
}

/// Invariant: Base32 and base64 text read back as the bytes written, as RFC 4648's examples, and base64 without its padding is refused.
/// Regression: A form's last group is written or read short, or padding becomes optional.
/// Owner: domain
#[test]
fn the_other_text_forms_read_back() {
    let bytes: Vec<u8> = (0..=40).collect();
    let base32 = encode(Form::Base32, &bytes).unwrap();
    assert_eq!(base32_decode(&base32).unwrap(), bytes);
    let base64 = encode(Form::Base64, &bytes).unwrap();
    assert_eq!(base64_decode(&base64).unwrap(), bytes);
    assert_eq!(encode(Form::Hex, &[0xab, 0x01]).unwrap(), "AB01");
    assert_eq!(encode(Form::Base64, b"Ma").unwrap(), "TWE=");
    assert_eq!(encode(Form::Base32, b"foobar").unwrap(), "MZXW6YTBOI");
    assert!(base64_decode("TWE").is_none());
}

/// Invariant: Base43 text longer than the bound is not read as a code, though the same envelope in another form is.
/// Regression: The bound is dropped, so a long text is decoded, its time growing with the square of its length.
/// Owner: domain
#[test]
fn base43_text_past_its_bound_is_not_a_code() {
    let envelope = wrap(b"id", 20, 100_000, &[7; 5_600]).unwrap();
    let base43 = encode(Form::Base43, &envelope).unwrap();
    assert!(base43.len() > BASE43_MAX);
    assert!(recognize(base43.as_bytes()).is_none());
    let base64 = encode(Form::Base64, &envelope).unwrap();
    assert!(recognize(base64.as_bytes()).is_some());
}

/// Invariant: Hex in mixed case, which Krux does not write or read, is not taken for a code.
/// Regression: Hex is read without its case being looked at.
/// Owner: domain
#[test]
fn hex_in_mixed_case_is_not_a_code() {
    let envelope = wrap(b"id", 20, 100_000, &[0xab; 48]).unwrap();
    let hex = encode(Form::Hex, &envelope).unwrap();
    for one_case in [hex.to_ascii_lowercase(), hex.to_ascii_uppercase()] {
        assert!(recognize(one_case.as_bytes()).is_some());
    }
    // One letter of the case the rest is not in.
    let letter = hex.find(|c: char| c.is_ascii_alphabetic()).unwrap();
    let mut mixed = hex.into_bytes();
    mixed[letter] ^= 0x20;
    assert!(recognize(&mixed).is_none());
}
