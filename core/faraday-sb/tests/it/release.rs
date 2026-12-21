//! A boot program is signed only when it is a Faraday release's own
//! (`faraday_sb::release`, `docs/decisions/F134.md`). The release here is
//! the GnuPG-made fixture in `tools/vectors/release-sums/` (its README
//! has the commands): a test release key, the sums of release 0.9.0
//! listing the fixture's `BOOTX64.EFI` as `faraday-0.9.0-BOOTX64.EFI`,
//! signed by that key and by another.
//! Faraday 0.1.7's published sums check the key built into Faraday.

use std::path::{Path, PathBuf};

use faraday_sb::release::{self, KEYS, Refusal, ReleaseKey};
use faraday_sb::{Check, Error, pe};
use sha2::{Digest, Sha256};

use crate::{blind, pair};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/vectors/release-sums")
}

fn read(name: &str) -> Vec<u8> {
    std::fs::read(dir().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn sha(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// The fixture's release key, with the fingerprint `gpg --show-keys`
/// prints for it.
fn test_key(certificate: &[u8]) -> ReleaseKey<'_> {
    ReleaseKey {
        certificate,
        fingerprint: [
            0xBA, 0xFE, 0x0C, 0xDD, 0x02, 0x1B, 0x72, 0xA8, 0x43, 0x66, 0x81, 0x83, 0x66, 0x28,
            0x46, 0xB9, 0x76, 0x71, 0x65, 0x84,
        ],
    }
}

/// The Faraday checking, in these tests: 0.1.7, so the test release
/// 0.9.0 is newer and Faraday 0.1.7's own is as new.
const RUNNING: &str = "0.1.7";

fn check(
    file: &[u8; 32],
    sums: Option<&[u8]>,
    asc: Option<&[u8]>,
    keys: &[ReleaseKey<'_>],
) -> Result<release::Release, Refusal> {
    release::check(file, sums, asc, keys, RUNNING)
}

/// A variant of the sums in `variants/`, with its signature by the test
/// release key, checked for the fixture's boot program.
fn variant(name: &str, running: &str) -> Result<release::Release, Refusal> {
    let cert = read("release-key.asc");
    release::check(
        &sha(&read("BOOTX64.EFI")),
        Some(&read(&format!("variants/{name}.sums"))),
        Some(&read(&format!("variants/{name}.sums.asc"))),
        &[test_key(&cert)],
        running,
    )
}

/// Invariant: A release's own boot program, listed in sums its release key signed, is signed by the db key, and the release is named.
/// Regression: The genuine release is refused, or the image is signed by a key other than the one given.
/// Owner: domain
#[test]
fn a_release_boot_file_with_genuine_signed_sums_is_signed() {
    let cert = read("release-key.asc");
    let boot = read("BOOTX64.EFI");
    let release = check(
        &sha(&boot),
        Some(&read("SHA256SUMS")),
        Some(&read("SHA256SUMS.asc")),
        &[test_key(&cert)],
    )
    .expect("the release's own boot program");
    assert_eq!(release.version(), "0.9.0");
    let db = pair(1);
    let signed = release::sign(&mut blind(), &boot, &db, &release).expect("signed");
    assert_eq!(pe::check(&signed, &db.cert), Ok(Check::Valid));
}

/// Invariant: Sums signed by another key, changed after they were signed, or signed by a key whose fingerprint is not the pinned one are no release's.
/// Regression: The signature's answer is not read or the fingerprint not compared, so a person's own sums make any file a release.
/// Owner: domain
#[test]
fn sums_signed_by_another_key_or_changed_are_refused() {
    let cert = read("release-key.asc");
    let boot = read("BOOTX64.EFI");
    let sums = read("SHA256SUMS");
    let other = check(
        &sha(&boot),
        Some(&sums),
        Some(&read("SHA256SUMS.other.asc")),
        &[test_key(&cert)],
    );
    assert_eq!(other, Err(Refusal::NotSigned));
    // The sums with a line added for another boot program.
    let mut tampered = sums.clone();
    tampered
        .extend_from_slice(format!("{}  faraday-0.9.0-BOOTX64.EFI\n", "00".repeat(32)).as_bytes());
    let changed = check(
        &sha(&boot),
        Some(&tampered),
        Some(&read("SHA256SUMS.asc")),
        &[test_key(&cert)],
    );
    assert_eq!(changed, Err(Refusal::NotSigned));
    // A key whose fingerprint is not the one built in is not taken.
    let mut wrong = test_key(&cert);
    wrong.fingerprint[0] ^= 1;
    let unpinned = check(
        &sha(&boot),
        Some(&sums),
        Some(&read("SHA256SUMS.asc")),
        &[wrong],
    );
    assert_eq!(unpinned, Err(Refusal::NotSigned));
}

/// Invariant: A boot program whose SHA-256 is not the one a release's sums list is refused, and the release is named.
/// Regression: The line's name is found and its SHA-256 not compared with the file's.
/// Owner: domain
#[test]
fn a_boot_file_the_sums_do_not_list_is_refused_naming_the_release() {
    let cert = read("release-key.asc");
    let mut boot = read("BOOTX64.EFI");
    boot[0x200] = 0x90;
    let refused = check(
        &sha(&boot),
        Some(&read("SHA256SUMS")),
        Some(&read("SHA256SUMS.asc")),
        &[test_key(&cert)],
    );
    assert_eq!(
        refused,
        Err(Refusal::NotListed {
            version: "0.9.0".to_string()
        })
    );
}

/// Invariant: A boot program without the sums beside it, or without their signature, is not taken.
/// Regression: Sums with no signature are read as if they were signed.
/// Owner: domain
#[test]
fn without_the_sums_or_their_signature_nothing_is_taken() {
    let cert = read("release-key.asc");
    let boot = sha(&read("BOOTX64.EFI"));
    let sums = read("SHA256SUMS");
    let asc = read("SHA256SUMS.asc");
    for (s, a) in [(Some(&sums[..]), None), (None, Some(&asc[..]))] {
        assert_eq!(check(&boot, s, a, &[test_key(&cert)]), Err(Refusal::NoSums));
    }
}

/// Invariant: A checked release signs the one file whose SHA-256 it names and no other.
/// Regression: The image is signed without its hash being taken again, so a file swapped after the check is signed.
/// Owner: domain
#[test]
fn a_release_signs_only_the_file_it_names() {
    let cert = read("release-key.asc");
    let boot = read("BOOTX64.EFI");
    let release = check(
        &sha(&boot),
        Some(&read("SHA256SUMS")),
        Some(&read("SHA256SUMS.asc")),
        &[test_key(&cert)],
    )
    .expect("the release's own boot program");
    let mut other = boot.clone();
    other[0x200] = 0x90;
    assert_eq!(
        release::sign(&mut blind(), &other, &pair(1), &release),
        Err(Error::NotRelease)
    );
}

/// Invariant: The release key built into Faraday verifies the sums Faraday 0.1.7 was published with.
/// Regression: The certificate or the fingerprint built in is changed without the other, so every release is refused.
/// Owner: domain
#[test]
fn the_built_in_release_key_checks_faraday_0_1_7s_sums() {
    // They verify, and list no boot program of their own.
    let refused = check(
        &sha(&read("BOOTX64.EFI")),
        Some(&read("faraday-0.1.7/SHA256SUMS")),
        Some(&read("faraday-0.1.7/SHA256SUMS.asc")),
        KEYS,
    );
    assert_eq!(
        refused,
        Err(Refusal::NotListed {
            version: "0.1.7".to_string()
        })
    );
}

/// Invariant: A genuine release older than the Faraday checking it is refused, one as new is not, a pre-release counts as its release, and a running version that does not read refuses.
/// Regression: Versions are compared as text, so 0.9.0 passes a Faraday 0.10.0, or an unread version counts as the oldest.
/// Owner: domain
#[test]
fn a_release_older_than_the_faraday_signing_is_refused_and_one_as_new_is_not() {
    let older = || Refusal::Older {
        version: "0.1.0".to_string(),
        running: "0.1.7".to_string(),
    };
    assert_eq!(variant("older", "0.1.7"), Err(older()));
    // As new as the Faraday checking: taken.
    assert_eq!(
        variant("older", "0.1.0").map(|r| r.version().to_string()),
        Ok("0.1.0".into())
    );
    // A pre-release of 0.1.0 counts as 0.1.0.
    assert!(variant("older", "0.1.0-rc.1").is_ok());
    // The test release 0.9.0, from a Faraday 0.10.0.
    assert_eq!(
        variant("crlf", "0.10.0"),
        Err(Refusal::Older {
            version: "0.9.0".to_string(),
            running: "0.10.0".to_string(),
        })
    );
    // A running version that does not read as one refuses.
    assert!(matches!(variant("crlf", "dev"), Err(Refusal::Older { .. })));
}

/// Invariant: Sums that list the release's boot program twice, or only another version's, list none.
/// Regression: The first line found is taken, or the version in the file's name is not compared.
/// Owner: domain
#[test]
fn the_boot_line_twice_or_only_another_versions_is_not_the_release_boot_program() {
    let not_listed = Err(Refusal::NotListed {
        version: "0.9.0".to_string(),
    });
    for name in ["twice-different", "twice-same", "other-version"] {
        assert_eq!(variant(name, RUNNING), not_listed, "{name}");
    }
}

/// Invariant: Signed sums whose first line does not name a release are not a release's.
/// Regression: The version is looked for in any line, so a line added below names the release.
/// Owner: domain
#[test]
fn sums_whose_first_line_does_not_name_the_release_are_not_a_releases() {
    for name in ["no-version", "version-second"] {
        assert_eq!(variant(name, RUNNING), Err(Refusal::NoSums), "{name}");
    }
}

/// Invariant: Sums with CRLF line ends, or a line of sha256sum's binary mode, are read as sha256sum reads them.
/// Regression: The line end stays in the name or the version, or ` *` before the name is not taken, so a genuine release is refused.
/// Owner: domain
#[test]
fn crlf_sums_and_a_binary_mode_line_are_read_as_sha256sum_reads_them() {
    for name in ["crlf", "binary-mode"] {
        let release = variant(name, RUNNING).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(release.version(), "0.9.0", "{name}");
    }
}
