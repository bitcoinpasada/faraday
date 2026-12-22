//! What `faraday_pgp::verify_detached` refuses (`docs/decisions/F134.md`): signatures of shapes
//! Faraday never writes, made here byte by byte with a valid Ed25519 signature over them, so that
//! each is refused for its shape and not for a bad signature; a signature that claims another key's
//! issuer; and certificates whose subkey is bound by another primary key or carries no back
//! signature.

use ed25519_dalek::{Signer, SigningKey};
use faraday_pgp::{Armor, Certificate, Unverified, verify_detached};
use sha1::{Digest, Sha1};
use sha2::Sha512;

use crate::common::{MADE, cert_of, file, joined, key_of, packet, packets, vector};

const DATA: &[u8] = b"# Faraday 0.9.0, commit 0\n";

/// OpenPGP's numbers for the hashes.
const SHA1: u8 = 2;
const SHA512: u8 = 10;

fn sub(kind: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![(data.len() + 1) as u8, kind];
    out.extend_from_slice(data);
    out
}

/// A subpacket of `kind` and `data` with its length in the five-octet form.
fn long_sub(kind: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![0xff];
    out.extend((data.len() as u32 + 1).to_be_bytes());
    out.push(kind);
    out.extend_from_slice(data);
    out
}

fn mpi(bytes: &[u8]) -> Vec<u8> {
    let zeros: u32 = match bytes.iter().position(|&b| b != 0) {
        Some(n) => n as u32 * 8 + bytes[n].leading_zeros(),
        None => bytes.len() as u32 * 8,
    };
    let bits = bytes.len() as u32 * 8 - zeros;
    let mut out = (bits as u16).to_be_bytes().to_vec();
    out.extend_from_slice(&bytes[bytes.len() - bits.div_ceil(8) as usize..]);
    out
}

/// What a signature here is made with: its version, its type and its hash.
#[derive(Clone, Copy)]
struct Form {
    version: u8,
    kind: u8,
    hash: u8,
}

/// The form Faraday takes: a version-4 binary signature over SHA-512.
const BINARY: Form = Form {
    version: 4,
    kind: 0x00,
    hash: SHA512,
};

/// A signature body of `form` with the areas given, signed with `seed` over `prefix`, its fields
/// and trailer, as RFC 9580 §5.2.4 has it for version 4.
fn signature(seed: u8, form: Form, prefix: &[u8], hashed: &[u8], unhashed: &[u8]) -> Vec<u8> {
    let mut fields = vec![form.version, form.kind, 22, form.hash];
    fields.extend_from_slice(&(hashed.len() as u16).to_be_bytes());
    fields.extend_from_slice(hashed);
    let len = (fields.len() as u32).to_be_bytes();
    let data = [prefix, &fields, &[0x04, 0xff], &len].concat();
    let digest = match form.hash {
        SHA1 => Sha1::digest(&data).to_vec(),
        _ => Sha512::digest(&data).to_vec(),
    };
    let sig = SigningKey::from_bytes(&[seed; 32]).sign(&digest).to_bytes();
    let mut body = fields;
    body.extend_from_slice(&(unhashed.len() as u16).to_be_bytes());
    body.extend_from_slice(unhashed);
    body.extend_from_slice(&digest[..2]);
    body.extend(mpi(&sig[..32]));
    body.extend(mpi(&sig[32..]));
    body
}

fn issuer_fp(fp: &[u8; 20]) -> Vec<u8> {
    sub(33, &[&[4], &fp[..]].concat())
}

/// The areas Faraday writes: the time and the issuer's fingerprint hashed, the issuer's key ID not.
fn areas() -> (Vec<u8>, Vec<u8>) {
    let fp = key_of(0x31, 0x32).subkey_fingerprint();
    let mut hashed = sub(2, &MADE.to_be_bytes());
    hashed.extend(issuer_fp(&fp));
    (hashed, sub(16, &fp[12..]))
}

/// What the certificate of key 0x31/0x32 says of a signature over `DATA` with this body.
fn verdict(body: &[u8]) -> Result<u32, Unverified> {
    let cert = cert_of(&key_of(0x31, 0x32), MADE);
    verify_detached(&cert, DATA, &file(Armor::Signature, &packet(2, body)))
}

/// The same of one made here by that key's subkey.
fn made(form: Form, hashed: &[u8], unhashed: &[u8]) -> Result<u32, Unverified> {
    verdict(&signature(0x32, form, DATA, hashed, unhashed))
}

/// Invariant: A signature made here in Faraday's shape verifies, also with its issuer marked critical.
/// Regression: Every critical subpacket but the time is refused, the issuer's among them, so another tool's good signature is.
/// Owner: domain
/// Every refusal below changes one thing of this signature.
#[test]
fn a_signature_made_here_of_faradays_shape_verifies() {
    let (hashed, unhashed) = areas();
    assert_eq!(made(BINARY, &hashed, &unhashed), Ok(MADE));
    let mut critical = hashed;
    // The issuer's type octet follows the time's six bytes and its own length.
    assert_eq!(critical[7], 33);
    critical[7] |= 0x80;
    assert_eq!(made(BINARY, &critical, &unhashed), Ok(MADE));
}

/// Invariant: A text-mode signature, which leaves line ends out of what it covers, is refused.
/// Regression: The signature's type is not looked at, so a signature over other bytes than the file's is taken.
/// Owner: domain
#[test]
fn a_text_mode_signature_is_refused() {
    let read = |name: &str| vector(&format!("release-sums/{name}"));
    let release = Certificate::read(&read("release-key.asc")).expect("reads");
    assert_eq!(
        verify_detached(
            &release,
            &read("SHA256SUMS"),
            &read("SHA256SUMS.textmode.asc")
        ),
        Err(Unverified::NotSignature)
    );
}

/// Invariant: A signature of another version than 4 is refused.
/// Regression: A version-6 signature is read by version 4's rules, which place its fields elsewhere.
/// Owner: domain
#[test]
fn a_version_6_signature_is_refused() {
    let (hashed, unhashed) = areas();
    let form = Form {
        version: 6,
        ..BINARY
    };
    assert_eq!(
        made(form, &hashed, &unhashed),
        Err(Unverified::NotSignature)
    );
}

/// Invariant: A good signature over SHA-1, for which two files of one digest can be made, is refused.
/// Regression: The hash is taken from the signature for any the libraries offer.
/// Owner: domain
#[test]
fn a_signature_over_sha1_is_refused() {
    let (hashed, unhashed) = areas();
    let form = Form {
        hash: SHA1,
        ..BINARY
    };
    assert_eq!(made(form, &hashed, &unhashed), Err(Unverified::Bad));
}

/// Invariant: A signature with a critical subpacket Faraday does not know is refused.
/// Regression: An unknown subpacket is skipped without its critical bit being read, so a limit its signer set is not honoured.
/// Owner: domain
#[test]
fn a_hashed_critical_subpacket_not_understood_is_refused() {
    let (mut hashed, unhashed) = areas();
    hashed.extend(sub(0x80 | 101, b"x"));
    assert_eq!(
        made(BINARY, &hashed, &unhashed),
        Err(Unverified::NotSignature)
    );
}

/// Invariant: A signature that states its own expiry is refused.
/// Regression: The expiry is skipped as an unknown subpacket, so an expired signature is taken.
/// Owner: domain
#[test]
fn a_hashed_signature_expiry_is_refused() {
    let (mut hashed, unhashed) = areas();
    hashed.extend(sub(3, &1000u32.to_be_bytes()));
    assert_eq!(
        made(BINARY, &hashed, &unhashed),
        Err(Unverified::NotSignature)
    );
}

/// Invariant: A signature whose time is only in the area it does not cover is refused.
/// Regression: The time is read from either area, so anyone can change when a signature says it was made.
/// Owner: domain
#[test]
fn a_creation_time_only_in_the_unhashed_area_is_refused() {
    let fp = key_of(0x31, 0x32).subkey_fingerprint();
    let time = sub(2, &MADE.to_be_bytes());
    assert_eq!(
        made(BINARY, &issuer_fp(&fp), &time),
        Err(Unverified::NotSignature)
    );
}

/// Invariant: A signature whose two octets of the digest are not the digest's is refused.
/// Regression: The octets are skipped, so a signature GnuPG refuses is taken.
/// Owner: domain
#[test]
fn a_wrong_16_bit_hash_prefix_is_refused() {
    let (hashed, unhashed) = areas();
    let mut body = signature(0x32, BINARY, DATA, &hashed, &unhashed);
    body[6 + hashed.len() + 2 + unhashed.len()] ^= 0xff;
    assert_eq!(verdict(&body), Err(Unverified::Bad));
}

/// Invariant: A signature whose armour has no checksum is refused.
/// Regression: The signature's armour is read by the reader that takes a block without its checksum.
/// Owner: domain
#[test]
fn armour_without_its_checksum_is_refused() {
    let k = key_of(0x31, 0x32);
    let asc = file(
        Armor::Signature,
        &k.sign(DATA, MADE, faraday_pgp::Hash::Sha512),
    );
    let without: Vec<u8> = asc
        .split_inclusive(|&b| b == b'\n')
        .filter(|l| l[0] != b'=')
        .flatten()
        .copied()
        .collect();
    assert!(without.len() < asc.len());
    assert_eq!(
        verify_detached(&cert_of(&k, MADE), DATA, &without),
        Err(Unverified::NotSignature)
    );
}

/// Invariant: A signature by another key that names the release subkey as its issuer is refused.
/// Regression: The signer is known by the name in the signature alone, which anyone can write.
/// Owner: domain
#[test]
fn another_keys_signature_naming_the_release_subkey_is_bad() {
    let (hashed, unhashed) = areas();
    let forged = signature(0x42, BINARY, DATA, &hashed, &unhashed);
    assert_eq!(verdict(&forged), Err(Unverified::Bad));
}

/// What a binding covers: both keys, as keys are hashed.
fn keys_hashed(primary: &[u8], subkey: &[u8]) -> Vec<u8> {
    let hashed = |body: &[u8]| [&[0x99], &(body.len() as u16).to_be_bytes()[..], body].concat();
    [hashed(primary), hashed(subkey)].concat()
}

/// How key B's subkey is bound to key A's primary key in a certificate made here.
struct Binding {
    /// The seed that signs the binding: A's primary key is 0x31.
    by: u8,
    /// The back signatures it embeds, each by the seed and of the type given: B's subkey is 0x42,
    /// and the type is 0x19.
    backs: Vec<(u8, u8)>,
    /// The subkey's expiry, seconds after it was made.
    expires: Option<u32>,
}

/// A binding A made, with the subkey's one back signature.
fn sound() -> Binding {
    Binding {
        by: 0x31,
        backs: vec![(0x42, 0x19)],
        expires: None,
    }
}

/// What key A's certificate, carrying key B's subkey bound as `how` says, says of a signature over
/// `DATA` by that subkey at `at`.
fn bound(how: &Binding, at: u32) -> Result<u32, Unverified> {
    let a = packets(&key_of(0x31, 0x32).certificate(MADE));
    let b = packets(&key_of(0x41, 0x42).certificate(MADE));
    let (primary, subkey) = (&a[0].1, &b[3].1);
    let both = keys_hashed(primary, subkey);
    let time = sub(2, &MADE.to_be_bytes());
    let form = |kind| Form { kind, ..BINARY };
    let mut hashed = time.clone();
    hashed.extend(sub(27, &[0x02]));
    hashed.extend(issuer_fp(&key_of(0x31, 0x32).fingerprint()));
    if let Some(expires) = how.expires {
        hashed.extend(sub(9, &expires.to_be_bytes()));
    }
    for &(seed, kind) in &how.backs {
        let back = signature(seed, form(kind), &both, &time, &[]);
        hashed.extend(long_sub(32, &back));
    }
    let binding = signature(how.by, form(0x18), &both, &hashed, &[]);
    let mut cert = a[..3].to_vec();
    cert.extend([(14, subkey.clone()), (2, binding)]);
    let cert = Certificate::read(&file(Armor::PublicKey, &joined(&cert))).expect("it reads");

    let mut hashed = sub(2, &at.to_be_bytes());
    hashed.extend(issuer_fp(&key_of(0x41, 0x42).subkey_fingerprint()));
    let sig = signature(0x42, BINARY, DATA, &hashed, &[]);
    verify_detached(&cert, DATA, &file(Armor::Signature, &packet(2, &sig)))
}

/// Invariant: A subkey put into a certificate by anyone but its primary key verifies nothing.
/// Regression: The subkey's binding is read for its flags and never verified, so an attacker's subkey signs as the release key.
/// Owner: domain
#[test]
fn a_subkey_bound_by_another_primary_key_verifies_nothing() {
    // The same made by A's primary key verifies: the check is the binding's, nothing else.
    assert_eq!(bound(&sound(), MADE), Ok(MADE));
    let by_b = Binding {
        by: 0x41,
        ..sound()
    };
    assert_eq!(bound(&by_b, MADE), Err(Unverified::Bad));
}

/// Invariant: A signing subkey verifies nothing unless its binding carries exactly one back signature, of that type and by the subkey itself.
/// Regression: The back signature is not required, so a certificate claims another person's subkey and their signatures as its own.
/// Owner: domain
#[test]
fn a_signing_subkey_without_its_one_back_signature_verifies_nothing() {
    for (backs, what) in [
        (vec![], "none"),
        (vec![(0x77, 0x19)], "by another key"),
        (vec![(0x42, 0x18)], "of another type"),
        (vec![(0x42, 0x19), (0x42, 0x19)], "two"),
    ] {
        let how = Binding { backs, ..sound() };
        assert_eq!(bound(&how, MADE), Err(Unverified::Bad), "{what}");
    }
}

/// Invariant: A signature made after the signing subkey expired is refused, though its primary key has not.
/// Regression: Only the primary key's expiry is looked at.
/// Owner: domain
#[test]
fn a_signature_made_after_the_subkey_expired_is_refused() {
    let how = Binding {
        expires: Some(100),
        ..sound()
    };
    assert_eq!(bound(&how, MADE + 99), Ok(MADE + 99));
    assert_eq!(bound(&how, MADE + 100), Err(Unverified::OutOfTime));
}
