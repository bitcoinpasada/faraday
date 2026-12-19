//! What reads as a certificate: only one certificate in DER, whole and
//! with nothing after it, whose key is an RSA one.

use faraday_sb::{Check, common_name, pe, x509};

use crate::{CERT, SBSIGN};

/// Invariant: Bytes that are not one whole DER certificate read as none, verify nothing and name no one: cut short, with a byte after it, with a length that is not minimal, or with an hour out of range.
/// Regression: A certificate with an hour, minute or second out of range was accepted (main 76aaee791).
/// Owner: domain
#[test]
fn bytes_that_are_not_one_whole_der_certificate_read_as_none() {
    assert_eq!(common_name(CERT).as_deref(), Some("Test sbsign db"));
    let trailing = [CERT, &[0]].concat();
    // The outer length written with a needless leading zero octet: BER, not DER.
    assert_eq!(CERT[1], 0x82);
    let padded = [&[CERT[0], 0x83, 0x00], &CERT[2..]].concat();
    // The first validity time, 2026-10-27 12:38:36 UTC, with its hour made 24.
    let mut late_hour = CERT.to_vec();
    let at = crate::last(CERT, b"261027123836Z");
    late_hour[at + 6..at + 8].copy_from_slice(b"24");
    for (what, bytes) in [
        ("cut short", &CERT[..CERT.len() - 1]),
        ("a byte after it", &trailing),
        ("a length that is not minimal", &padded),
        ("an hour of 24", &late_hour),
    ] {
        assert!(x509::read(bytes).is_none(), "{what}");
        assert_eq!(common_name(bytes), None, "{what}");
        assert_eq!(pe::check(SBSIGN, bytes), Ok(Check::OtherSigner), "{what}");
    }
}

/// Invariant: A certificate that names the signer but whose key is not an RSA one verifies nothing.
/// Regression: A key that cannot be read is passed over, and the signer's name alone makes the signature valid.
/// Owner: domain
#[test]
fn a_certificate_whose_key_is_not_an_rsa_public_key_verifies_nothing() {
    // The key's algorithm, rsaEncryption (1.2.840.113549.1.1.1), made 1.2.840.113549.1.1.2.
    let rsa_encryption = [
        0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01,
    ];
    let mut other = CERT.to_vec();
    let at = crate::last(&other, &rsa_encryption);
    other[at + rsa_encryption.len() - 1] = 0x02;
    assert!(x509::read(&other).is_some());
    assert_eq!(pe::check(SBSIGN, &other), Ok(Check::OtherSigner));
}
