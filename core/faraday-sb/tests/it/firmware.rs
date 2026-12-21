//! A signed image is judged as firmware judges it (Authenticode, UEFI
//! 2.10): the certificate table ends the file, the signer is named by
//! the certificate that verifies, the content is SPC_INDIRECT_DATA, and
//! the algorithms are SHA-256 and RSA PKCS #1 v1.5; another algorithm is
//! one this check does not read, not a change to the file. `sbverify`
//! (sbsigntool) is the outside judge. Each image is one sbsign or osslsigncode
//! signed (`vectors/make.sh`), most with a byte or two changed.

use faraday_sb::pe::{self, Signer};
use faraday_sb::{Check, Error};

use crate::{CERT, SBSIGN, SECTION, TINY, dir, last, put32, sbverify_takes, set_dir};

/// The encodings of SHA-256's and rsaEncryption's identifiers, without tag and length. A
/// SignerInfo comes last in an image, so each is last where the SignerInfo names it.
const SHA256: [u8; 9] = [0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
const RSA: [u8; 9] = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];

/// The sbsign-signed image with the last byte of the last `oid` made `to`.
fn renamed(oid: &[u8], to: u8) -> Vec<u8> {
    let mut image = SBSIGN.to_vec();
    let at = last(&image, oid) + oid.len() - 1;
    image[at] = to;
    image
}

/// Invariant: A signed image with a byte after its certificate table is not called signed, as firmware and sbverify refuse it.
/// Regression: The check read an EFI signature differently from firmware: a certificate table not ending the file, a signer id naming another certificate, other content types, two signers (main b66adefb2)
/// Owner: domain
#[test]
fn an_image_with_a_byte_after_its_signature_is_not_called_signed() {
    // Firmware hashes the byte after the certificate table; Faraday did not.
    assert!(sbverify_takes("whole", SBSIGN, CERT));
    let longer = [SBSIGN, b"x"].concat();
    assert_eq!(pe::check(&longer, CERT), Ok(Check::Unreadable));
    assert_eq!(pe::signer(&longer), Ok(Signer::Broken));
    assert!(!sbverify_takes("longer", &longer, CERT));
}

/// Invariant: A certificate table that is not on an 8-byte boundary, or starts inside the last section, makes the image unreadable and its hash not taken.
/// Regression: The table's place is not checked, so bytes firmware hashes are left out of the image hash.
/// Owner: domain
#[test]
fn a_table_that_is_not_where_firmware_reads_it_is_unreadable() {
    let (at, size) = dir(SBSIGN);
    // Not on an 8-byte boundary: a byte in front, the table still last.
    let mut shifted = [&SBSIGN[..at], &[0], &SBSIGN[at..]].concat();
    set_dir(&mut shifted, at + 1, size);
    // Starting inside the last section, which is said to run on into it.
    let mut inside = SBSIGN.to_vec();
    put32(&mut inside, SECTION + 16, 0x208);
    for (what, image) in [("shifted", shifted), ("inside", inside)] {
        assert_eq!(pe::image_hash(&image), Err(Error::Image), "{what}");
        assert_eq!(pe::check(&image, CERT), Ok(Check::Unreadable), "{what}");
        assert_eq!(pe::signer(&image), Ok(Signer::Broken), "{what}");
    }
}

/// Invariant: A signature that names the db certificate but does not verify under its key is never valid, as sbverify refuses it.
/// Regression: The signer's name is taken for the signature, so anyone who has the certificate, which is public, signs a boot program.
/// Owner: domain
#[test]
fn a_signature_that_does_not_verify_is_not_valid() {
    // The signature is the last thing in the table but its padding.
    let mut image = SBSIGN.to_vec();
    let (at, _) = dir(SBSIGN);
    let length = u32::from_le_bytes(SBSIGN[at..at + 4].try_into().unwrap()) as usize;
    image[at + length - 1] ^= 1;
    assert_eq!(pe::check(&image, CERT), Ok(Check::OtherSigner));
    assert_eq!(pe::signer(&image), Ok(Signer::Broken));
    assert!(!sbverify_takes("forged", &image, CERT));
}

/// Invariant: A changed program with its own new hash written into the signature's content is changed: the signed message digest still names the content that was signed.
/// Regression: The signed message digest is not compared with the content, so a signature is carried over to any program by writing its hash beside it.
/// Owner: domain
#[test]
fn a_signature_carried_to_another_program_is_not_valid() {
    let mut image = SBSIGN.to_vec();
    image[0x200] ^= 1;
    let named = pe::image_hash(TINY).unwrap();
    let at = last(&image, &named);
    let new = pe::image_hash(&image).unwrap();
    image[at..at + 32].copy_from_slice(&new);
    assert_eq!(pe::check(&image, CERT), Ok(Check::Altered));
    assert_eq!(pe::signer(&image), Ok(Signer::Broken));
    assert!(!sbverify_takes("carried", &image, CERT));
}

/// Invariant: A signature whose SignerInfo names another certificate than the one that verifies is by another signer, never valid for that certificate.
/// Regression: The signer is taken as whichever carried certificate verifies, not the one the SignerInfo names.
/// Owner: domain
#[test]
fn a_signature_naming_another_certificate_is_by_another_signer() {
    let image = renamed(b"Test sbsign db", b'c');
    assert_eq!(pe::check(&image, CERT), Ok(Check::OtherSigner));
    assert_eq!(pe::signer(&image), Ok(Signer::Broken));
}

/// Invariant: A SignerInfo whose issuer and serial name another serial number than the certificate's is by another signer, as sbverify refuses it.
/// Regression: The signer id's serial is not compared with the certificate's.
/// Owner: domain
#[test]
fn a_signer_id_naming_another_serial_is_by_another_signer() {
    // The certificate's serial number, the INTEGER after its version.
    let v3 = [0xa0, 0x03, 0x02, 0x01, 0x02];
    let c = CERT.windows(v3.len()).position(|w| w == v3).unwrap() + v3.len();
    assert_eq!(CERT[c], 0x02);
    let integer = &CERT[c..c + 2 + usize::from(CERT[c + 1])];
    let image = renamed(integer, integer[integer.len() - 1] ^ 1);
    assert_eq!(pe::check(&image, CERT), Ok(Check::OtherSigner));
    assert_eq!(pe::signer(&image), Ok(Signer::Broken));
    assert!(!sbverify_takes("serial", &image, CERT));
}

/// Invariant: A signed image whose signed content type is not Authenticode's SPC_INDIRECT_DATA is unreadable.
/// Regression: The content type is not checked, so a signature over other content is taken as the image's.
/// Owner: domain
#[test]
fn content_that_is_not_authenticodes_is_unreadable() {
    // SPC_INDIRECT_DATA's encoding, first where the content type is.
    let oid = [0x2b, 0x06, 0x01, 0x04, 0x01, 0x82, 0x37, 0x02, 0x01, 0x04];
    let mut image = SBSIGN.to_vec();
    let at = image.windows(oid.len()).position(|w| w == oid).unwrap();
    image[at + oid.len() - 1] = 0x05;
    assert_eq!(pe::check(&image, CERT), Ok(Check::Unreadable));
}

/// Invariant: A signature with two content-type attributes is unreadable, as sbverify refuses it.
/// Regression: A second content type attribute is ignored, so the first is taken.
/// Owner: domain
#[test]
fn two_content_type_attributes_are_unreadable() {
    // The message digest attribute's name, made a second content type.
    let digest = [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x04];
    let image = renamed(&digest, 0x03);
    assert_eq!(pe::check(&image, CERT), Ok(Check::Unreadable));
    assert_eq!(pe::signer(&image), Ok(Signer::Broken));
    assert!(!sbverify_takes("twotypes", &image, CERT));
}

/// Invariant: A SignerInfo naming a digest or signature algorithm other than SHA-256 and RSA PKCS1 v1.5 is one this check does not read, while sha256WithRSAEncryption reads as the same signature.
/// Regression: Another algorithm is read as SHA-256 and RSA, or as a changed file, or sha256WithRSAEncryption is refused.
/// Owner: domain
#[test]
fn a_digest_or_signature_algorithm_firmware_may_read_is_not_read() {
    let sha384 = renamed(&SHA256, 0x02);
    assert_eq!(pe::check(&sha384, CERT), Ok(Check::NotRead));
    assert_eq!(pe::signer(&sha384), Ok(Signer::NotRead));
    let sha1_with_rsa = renamed(&RSA, 0x05);
    assert_eq!(pe::check(&sha1_with_rsa, CERT), Ok(Check::NotRead));
    let sha256_with_rsa = renamed(&RSA, 0x0b);
    assert_eq!(pe::check(&sha256_with_rsa, CERT), Ok(Check::Valid));
}

/// Invariant: An image osslsigncode signed with SHA-384 or SHA-1 reads as signed in a way this check does not read, never as changed.
/// Regression: An image signed with another hash is called changed, or read as SHA-256.
/// Owner: domain
#[test]
fn an_image_signed_with_sha_384_or_sha_1_is_not_read_and_not_changed() {
    let cert = include_bytes!("../vectors/cert.sha.der");
    for (name, image) in [
        ("sha384", &include_bytes!("../vectors/tiny.sha384.efi")[..]),
        ("sha1", &include_bytes!("../vectors/tiny.sha1.efi")[..]),
    ] {
        assert_eq!(pe::check(image, cert), Ok(Check::NotRead), "{name}");
        assert_eq!(pe::signer(image), Ok(Signer::NotRead), "{name}");
    }
}

/// Invariant: An image whose bytes no longer hash to its signed digest is changed whatever its signer fields say, as firmware refuses it before reading the signer.
/// Regression: The signer is judged before the image hash, so a changed image with a broken signer reads as unreadable or other.
/// Owner: domain
#[test]
fn a_changed_image_is_changed_whatever_its_signer_says() {
    // The signer's digest is said to be SHA-384.
    let mut changed = renamed(&SHA256, 0x02);
    changed[TINY.len() - 1] ^= 1;
    assert_eq!(pe::check(&changed, CERT), Ok(Check::Altered));
    assert_eq!(pe::signer(&changed), Ok(Signer::Broken));
}
