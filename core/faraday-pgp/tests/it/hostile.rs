//! The hostile-input sweeps (`docs/spec/07-tests.md` §7.4), one for each fuzz target of the crate
//! and reading a case as its target does.
//!
//! The readers stop at the armour's CRC-24, or at a paperkey's, so damaging a file alone never
//! reaches what is behind it. Each sweep therefore damages the bytes inside too, and puts the
//! armour with its right CRC around them: a seed's first byte says which way it is read, and is
//! damaged like the rest.
//!
//! Half a second to a second and a half each in a debug build: some thousands of files, and for
//! one that reads, the key's signatures made again or checked.

use faraday_pgp::paperkey::{check, entries, line, read_raw, read_text};
use faraday_pgp::{
    Armor, Certificate, armor_secret, read_public, read_secret_at, restore, verify_detached,
};

use crate::common::{MADE, cert_of, file, key, unarmored, vector};
use crate::secret::private_block;

/// `bytes` with the byte before them that says how they are read.
fn seed(way: u8, bytes: &[u8]) -> Vec<u8> {
    [&[way], bytes].concat()
}

/// A sweep of `target` over `seeds`: a case is its way and its bytes.
fn sweep(
    target: &str,
    seeds: &[Vec<u8>],
    read: impl Fn(u8, &[u8]) + Send + Sync + Clone + 'static,
) {
    let seeds: Vec<&[u8]> = seeds.iter().map(Vec::as_slice).collect();
    faraday_test_support::sweep(target, &seeds, move |case| {
        if let Some((&way, bytes)) = case.split_first() {
            read(way, bytes);
        }
    });
}

/// Invariant: No damaged copy of an armoured key or signature makes the reader of public files panic or hang, or be called public with a secret key in it.
/// Regression: A length read from a packet or a subpacket indexes past its end.
/// Owner: domain
#[test]
fn hostile_pgp_armor() {
    let release = vector("release-sums/release-key.asc");
    let signature = vector("release-sums/sequoia/SHA256SUMS.asc");
    let seeds = [
        seed(0, &release),
        seed(1, &unarmored(&release)),
        seed(2, &unarmored(&signature)),
    ];
    sweep("pgp_armor", &seeds, |way, bytes| {
        let read = match way {
            1 => read_public(&file(Armor::PublicKey, bytes)),
            2 => read_public(&file(Armor::Signature, bytes)),
            _ => read_public(bytes),
        };
        if let Some(block) = read {
            assert!(!block.tags.iter().any(|t| matches!(t, 5 | 7)));
        }
    });
}

/// Invariant: No damaged copy of a paperkey, as its text, its raw form or the data they hold, makes a reader of it panic or hang.
/// Regression: An entry's length is taken without looking whether the data holds it.
/// Owner: domain
#[test]
fn hostile_pgp_paperkey() {
    let raw = vector("paperkey/faraday-key.raw");
    let seeds = [
        seed(0, &vector("paperkey/faraday-key.txt")),
        seed(1, &raw),
        seed(2, &raw[..raw.len() - 3]),
    ];
    let keys = [key().fingerprint(), key().subkey_fingerprint()];
    sweep("pgp_paperkey", &seeds, move |way, bytes| match way {
        0 => {
            if let Ok(text) = std::str::from_utf8(bytes) {
                let _ = read_text(text);
                for l in text.lines() {
                    let _ = line(1, l);
                }
            }
        }
        1 => {
            let _ = read_raw(bytes);
        }
        _ => {
            // Checked against the fingerprints in the data, so that the check reads on.
            let own = |at: usize| bytes.get(at..at + 20).and_then(|f| f.try_into().ok());
            let found = entries(bytes).map(|e| e.len());
            let keys = [own(2).unwrap_or(keys[0]), own(61).unwrap_or(keys[1])];
            for ended in [false, true] {
                if check(bytes, &keys, ended).is_ok() && ended {
                    assert_eq!(found, Ok(2));
                }
            }
        }
    });
}

/// Invariant: No damaged copy of a certificate or of a paperkey's data makes a restore panic or hang, and what is restored is the certificate's own key.
/// Regression: A signature's area is read by a length its body does not hold.
/// Owner: domain
#[test]
fn hostile_pgp_restore() {
    let k = key();
    let data = read_text(&k.paperkey()).expect("reads").to_vec();
    let seeds = [
        seed(0, &vector("paperkey/gpg-default.asc")),
        seed(1, &k.certificate(MADE)),
        seed(2, &data),
    ];
    let own = cert_of(&k, MADE);
    sweep("pgp_restore", &seeds, move |way, bytes| {
        let read = match way {
            1 => Certificate::read(&file(Armor::PublicKey, bytes)),
            2 => Ok(own.clone()),
            _ => Certificate::read(bytes),
        };
        let Ok(cert) = read else { return };
        let data = if way == 2 { bytes } else { &data };
        if let Ok(r) = restore(&cert, data) {
            assert_eq!(r.key.fingerprint(), cert.fingerprint());
            assert_eq!(r.key.subkey_fingerprint(), cert.subkey_fingerprint());
            assert_eq!(r.certificate, r.key.certificate(r.certified_at));
        }
    });
}

/// Invariant: No damaged copy of a vault's armoured GPG key makes its reader panic or hang, and one that reads is the key as Faraday writes it.
/// Regression: The secret part is read at a place the packet does not reach.
/// Owner: domain
#[test]
fn hostile_pgp_secret() {
    let k = key();
    let seeds = [
        seed(0, &armor_secret(&k, MADE)),
        seed(1, &k.secret_key(MADE)),
    ];
    sweep("pgp_secret", &seeds, |way, bytes| {
        let read = match way {
            1 => read_secret_at(private_block(bytes).as_bytes()),
            _ => read_secret_at(bytes),
        };
        if let Some((k, at)) = read {
            let written = armor_secret(&k, at);
            assert!(read_secret_at(&written).is_some_and(|(_, again)| again == at));
        }
    });
}

/// Invariant: No damaged copy of a release's signature or of its key makes the check panic or hang, and none is taken but the signature made and the key that made it.
/// Regression: The two halves of the signature are read past the end of its body.
/// Owner: domain
#[test]
fn hostile_pgp_verify() {
    let release = vector("release-sums/release-key.asc");
    let sums = vector("release-sums/SHA256SUMS");
    let asc = vector("release-sums/SHA256SUMS.asc");
    let seeds = [
        seed(0, &asc),
        seed(1, &unarmored(&asc)),
        seed(2, &unarmored(&release)),
    ];
    let cert = Certificate::read(&release).expect("the fixture's key");
    sweep("pgp_verify", &seeds, move |way, bytes| match way {
        2 => {
            if let Ok(other) = Certificate::read(&file(Armor::PublicKey, bytes))
                && verify_detached(&other, &sums, &asc).is_ok()
            {
                assert_eq!(other.subkey_fingerprint(), cert.subkey_fingerprint());
            }
        }
        _ => {
            let read = match way {
                1 => verify_detached(&cert, &sums, &file(Armor::Signature, bytes)),
                _ => verify_detached(&cert, &sums, bytes),
            };
            if let Ok(at) = read {
                assert_eq!(at, MADE);
            }
        }
    });
}
