//! A certificate whose validity time names a minute or a second out of
//! range is not a certificate: it reads as none and names no one. The
//! hour is `certificates.rs`'s.

use faraday_sb::{common_name, make, x509};

/// The certificate `make` writes at 2023-11-14 22:13:20 UTC, and where its
/// first validity time, `231114221320Z`, starts.
fn certificate() -> (Vec<u8>, usize) {
    let cert = make(&[3u8; 32], "Reader", 1_700_000_000).unwrap().db.cert;
    let at = cert
        .windows(13)
        .position(|w| w == b"231114221320Z")
        .expect("the validity start is in the certificate");
    (cert, at)
}

/// Invariant: A certificate whose validity time has a minute or a second of 60 reads as no certificate and names no common name.
/// Regression: A certificate time with an hour, minute or second out of range was accepted (main 76aaee791)
/// Owner: domain
/// The first validity time with its minute made 60, then with its second
/// made 60; the certificate as written still reads.
#[test]
fn a_validity_time_with_a_minute_or_second_of_sixty_reads_as_no_certificate() {
    let (good, at) = certificate();
    assert!(x509::read(&good).is_some());
    assert_eq!(common_name(&good).as_deref(), Some("Reader db"));
    for (what, place) in [("minute", at + 8..at + 10), ("second", at + 10..at + 12)] {
        let mut bytes = good.clone();
        bytes[place].copy_from_slice(b"60");
        assert!(x509::read(&bytes).is_none(), "a {what} of 60");
        assert_eq!(common_name(&bytes), None, "a {what} of 60");
    }
}
