//! The files a stick or a person brings, damaged (`docs/spec/07-tests.md` §7.4): a signed EFI
//! image with the certificate it is checked against, a signed copy of a release's boot program,
//! and a release's sums with their signature. Each sweep does what its fuzz target does, but for
//! signing, which is an RSA operation a case: `hash_as_signed` prepares the image as signing does.
//!
//! One to two seconds each in a debug build: some ten thousand files, each hashed whole, or
//! fewer, each read with a release key and its signature checked.

use faraday_pgp::{Certificate, verify_detached};
use faraday_sb::release::{self, ReleaseKey};
use faraday_sb::{pe, x509};

use crate::judged::tiny32;
use crate::{CERT_DIR, OPT, SBSIGN, TINY};

/// The fuzz target's signed image: a byte that says how long the certificate is, the
/// certificate, the image.
const SIGNED: &[u8] =
    include_bytes!("../../../../fuzz/faraday/corpus/pe_image/signed-with-cert.efi.bin");

/// Invariant: No damaged copy of a signed EFI image, or of the certificate it is checked against, makes the image hash, Check or the reading of the certificate panic or hang.
/// Regression: An offset or a length read from the image's headers or its signature indexes past the file.
/// Owner: domain
#[test]
fn hostile_pe_image() {
    let pe32 = [&[0u8][..], &tiny32()].concat();
    faraday_test_support::sweep("pe_image", &[SIGNED, &pe32], |data| {
        let Some((&first, rest)) = data.split_first() else {
            return;
        };
        let (cert, image) = rest.split_at((usize::from(first) * 8).min(rest.len()));
        let _ = x509::read(cert);
        let _ = pe::image_hash(image);
        let _ = pe::check(image, cert);
        let _ = pe::hash_as_signed(image);
    });
}

/// Invariant: Whatever is done to a signed copy, moving its signature gives the release's own bytes but for the checksum, the certificate table's entry and the table, or nothing, and never panics.
/// Regression: The moved file is built from the signed copy's bytes, so a program changed where its signature does not cover it is written.
/// Owner: domain
#[test]
fn hostile_pe_transplant() {
    faraday_test_support::sweep("pe_transplant", &[SBSIGN], |signed| {
        let _ = pe::signer(signed);
        let Ok(built) = pe::transplant(TINY, signed) else {
            return;
        };
        assert_eq!(pe::image_hash(&built), pe::hash_as_signed(TINY));
        assert!(built.len() > TINY.len());
        let checksum = OPT + 64;
        for (i, (b, r)) in built.iter().zip(TINY).enumerate() {
            let carried =
                (checksum..checksum + 4).contains(&i) || (CERT_DIR..CERT_DIR + 8).contains(&i);
            assert!(carried || b == r, "byte {i} is not the release's");
        }
    });
}

/// Invariant: No damaged copy of a release's sums or of their signature is taken unless the signature still verifies over those very sums, and none panics.
/// Regression: The sums are read before their signature is verified, so a line changed on the stick names another boot program.
/// Owner: domain
#[test]
fn hostile_release_sums() {
    const KEY: &[u8] = include_bytes!("../../../../tools/vectors/release-sums/release-key.asc");
    const SUMS: &[u8] = include_bytes!("../../../../tools/vectors/release-sums/SHA256SUMS");
    const ASC: &[u8] = include_bytes!("../../../../tools/vectors/release-sums/SHA256SUMS.asc");
    /// Two bytes that say how long the sums are, the sums, their signature.
    const SEED: &[u8] = include_bytes!("../../../../fuzz/faraday/corpus/release_sums/release.bin");
    let boot = faraday_crypto::sha256(TINY);
    let checked = move |sums: &[u8], asc: &[u8]| {
        let cert = Certificate::read(KEY).expect("the fixture's key");
        let key = ReleaseKey {
            certificate: KEY,
            fingerprint: cert.fingerprint(),
        };
        if release::check(&boot, Some(sums), Some(asc), &[key], "0.1.7").is_ok() {
            assert!(verify_detached(&cert, sums, asc).is_ok());
            assert!(asc != ASC || sums == SUMS);
        }
    };
    // The seed as it is holds the fixture's sums, whose boot program is the tiny image.
    faraday_test_support::sweep("release_sums", &[SEED], move |data| {
        let Some((cut, rest)) = data.split_first_chunk::<2>() else {
            return;
        };
        let (sums, asc) = rest.split_at(usize::from(u16::from_be_bytes(*cut)).min(rest.len()));
        checked(sums, asc);
        checked(sums, ASC);
        checked(SUMS, asc);
    });
}
