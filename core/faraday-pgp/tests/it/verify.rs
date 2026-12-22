//! Detached signatures checked against a certificate (`faraday_pgp::verify_detached`,
//! `docs/decisions/F134.md`), against what GnuPG made: the fixtures in
//! `tools/vectors/release-sums/` were made by GnuPG 2.4 (`make.sh` there, its commands in its
//! README), and `faraday-0.1.7/` is Faraday 0.1.7's published `SHA256SUMS` and its signature by the
//! release key.

use faraday_pgp::{Armor, Certificate, Hash, Reason, Unverified, verify_detached};

use crate::common::{MADE, YEAR, cert_of, file, key, vector};

fn read(name: &str) -> Vec<u8> {
    vector(&format!("release-sums/{name}"))
}

fn cert(name: &str) -> Certificate {
    Certificate::read(&read(name)).expect("a certificate of Faraday's shape")
}

/// What the release key's certificate says of `asc` over `sums`.
fn release_verdict(sums: &[u8], asc: &[u8]) -> Result<u32, Unverified> {
    verify_detached(&cert("release-key.asc"), sums, asc)
}

/// Invariant: A signature GnuPG makes over SHA-512 or SHA-256 verifies, and gives the time it was made.
/// Regression: The signed digest leaves out the hashed fields or the trailer, or is taken by the wrong hash.
/// Owner: domain
/// GnuPG writes the subkey's back signature in the binding's unhashed area, so it is found there.
#[test]
fn a_gnupg_signature_over_sha512_and_over_sha256_verifies() {
    let sums = read("SHA256SUMS");
    for asc in ["SHA256SUMS.asc", "SHA256SUMS.sha256.asc"] {
        assert_eq!(release_verdict(&sums, &read(asc)), Ok(MADE), "{asc}");
    }
}

/// Invariant: A published release's sums verify with the release key in the repository.
/// Regression: The release key's file is replaced by one that did not sign the releases, so no published release can be checked.
/// Owner: domain
#[test]
fn faraday_0_1_7s_sums_verify_with_the_release_key_in_the_repository() {
    let release = Certificate::read(&vector("../../build/release-key.asc")).expect("the key");
    let sums = read("faraday-0.1.7/SHA256SUMS");
    let asc = read("faraday-0.1.7/SHA256SUMS.asc");
    // 2026-10-25, as `gpg --verify` reports it.
    assert_eq!(verify_detached(&release, &sums, &asc), Ok(1_792_921_584));
}

/// Invariant: A signature Sequoia makes verifies with the certificate Sequoia made.
/// Regression: A subpacket only Sequoia writes, such as its salt notation, makes a good signature refused.
/// Owner: domain
/// Made by `sq` 1.3.1 (`sequoia/make.sh`), with the clock at `MADE`.
#[test]
fn a_sequoia_signature_verifies() {
    let cert = cert("sequoia/sequoia-key.asc");
    let asc = read("sequoia/SHA256SUMS.asc");
    assert_eq!(verify_detached(&cert, &read("SHA256SUMS"), &asc), Ok(MADE));
}

/// Invariant: A good signature by another key is refused, and named as another key's.
/// Regression: The signer is not compared with the release key, so a stranger's signature is called damaged or taken.
/// Owner: domain
#[test]
fn a_signature_by_another_key_is_refused_as_another_keys() {
    assert_eq!(
        release_verdict(&read("SHA256SUMS"), &read("SHA256SUMS.other.asc")),
        Err(Unverified::OtherKey)
    );
}

/// Invariant: A release's sums changed by one byte are refused under the signature made over them.
/// Regression: The signature is checked for its shape and its signer, and never over the data.
/// Owner: domain
#[test]
fn sums_changed_by_one_byte_are_refused() {
    let mut sums = read("SHA256SUMS");
    sums[10] ^= 1;
    assert_eq!(
        release_verdict(&sums, &read("SHA256SUMS.asc")),
        Err(Unverified::Bad)
    );
}

/// Invariant: A file that holds a key, or two signatures in one block, is not taken as a signature.
/// Regression: The first signature of several is checked and the rest ignored.
/// Owner: domain
#[test]
fn what_is_not_one_signature_is_refused() {
    let k = key();
    let sums = read("SHA256SUMS");
    let one = k.sign(&sums, MADE, Hash::Sha512);
    let two = file(Armor::Signature, &[&one[..], &one[..]].concat());
    for not in [read("release-key.asc"), two] {
        assert_eq!(
            verify_detached(&cert_of(&k, MADE), &sums, &not),
            Err(Unverified::NotSignature)
        );
    }
}

/// Invariant: A signature verifies from the second its key was made to the last one before it expires, and at no other time.
/// Regression: The compare with the expiry lets the second of the expiry through, or the start of the key's life is not looked at.
/// Owner: domain
#[test]
fn a_signature_verifies_within_the_keys_life_only() {
    let k = key();
    let cert = cert_of(&k, MADE);
    let end = MADE + 2 * YEAR;
    let verdict = |at: u32| {
        let asc = file(Armor::Signature, &k.sign(b"sums", at, Hash::Sha512));
        verify_detached(&cert, b"sums", &asc)
    };
    assert_eq!(verdict(MADE), Ok(MADE));
    assert_eq!(verdict(end - 1), Ok(end - 1));
    assert_eq!(verdict(MADE - 1), Err(Unverified::OutOfTime));
    assert_eq!(verdict(end), Err(Unverified::OutOfTime));
}

/// Invariant: A certificate that carries its key's revocation verifies nothing, not even a signature made before it.
/// Regression: The revocation is compared with the signature's time, which whoever holds a stolen key can choose.
/// Owner: domain
#[test]
fn a_revoked_key_verifies_nothing() {
    let k = key();
    let mut packets = k.certificate(MADE);
    packets.extend(k.revocation(MADE + 10, Reason::Superseded, ""));
    let cert = Certificate::read(&file(Armor::PublicKey, &packets)).expect("it still reads");
    let asc = file(Armor::Signature, &k.sign(b"sums", MADE + 5, Hash::Sha512));
    assert_eq!(
        verify_detached(&cert, b"sums", &asc),
        Err(Unverified::Revoked)
    );
}
