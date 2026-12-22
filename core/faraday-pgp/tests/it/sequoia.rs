//! What Faraday writes, judged by Sequoia's `sq` (built over Nettle): `sq`
//! inspects the certificate with both keys, the user ID and the expiry, also
//! once renewed, takes the revocation certificate, verifies detached
//! signatures over SHA-256 and SHA-512 and refuses one over other data.
//!
//! `sq` is found on PATH and must be built over Nettle (`sq version` says
//! "cryptographic backend Nettle"), so that the judge is not Faraday's
//! own backend by another name; a machine without it, or with another
//! backend, fails the test and nothing skips. Every call sets its clock
//! (`--time`), so no date in a test depends on the day it runs, and
//! reads no certificate store or key store.

use std::path::Path;
use std::process::Command;

use faraday_pgp::{Armor, Hash, Key, Reason};

use crate::common::{MADE, Ran, YEAR, file, hex, key, scratch};

/// `sq` with its clock at `now`, reading no stores. Fails the test when `sq` is not there or is
/// not built over Nettle.
fn sq_at(home: &Path, now: u32, args: &[&str]) -> Ran {
    let version = crate::common::run("sq", Command::new("sq").arg("version"));
    assert!(
        version.said.contains("cryptographic backend Nettle"),
        "sq must be built over Nettle:\n{}",
        version.said
    );
    crate::common::run(
        "sq",
        Command::new("sq")
            .arg("--home")
            .arg(home)
            .args(["--cert-store=none", "--key-store=none", "--time"])
            .arg(iso(now))
            .args(args),
    )
}

/// `now` as `YYYY-MM-DDThh:mm:ssZ`, the form `--time` takes.
fn iso(now: u32) -> String {
    let (days, secs) = (i64::from(now / 86_400), now % 86_400);
    // Days since 1970-01-01 to a calendar date (Hinnant's civil_from_days).
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

fn inspect(home: &Path, file: &str) -> String {
    let ran = sq_at(home, MADE + 3600, &["inspect", file]);
    assert!(ran.ok, "sq inspect refused {file}:\n{}", ran.said);
    ran.said
}

/// `a` and `b` merged into one armoured certificate, as `sq keyring merge` does.
fn merge(home: &Path, a: &str, b: &str) -> String {
    let out = home.join("merged.asc");
    let out = out.to_str().unwrap();
    let args = ["keyring", "merge", "--output", out, a, b];
    let ran = sq_at(home, MADE + 3600, &args);
    assert!(ran.ok, "sq keyring merge:\n{}", ran.said);
    out.to_string()
}

/// `sq verify` at `now` of `sig` over `data` by the key in `cert`.
fn verify(home: &Path, now: u32, cert: &str, sig: &str, data: &str) -> Ran {
    let args = [
        "verify",
        "--signer-file",
        cert,
        "--signature-file",
        sig,
        data,
    ];
    sq_at(home, now, &args)
}

/// Invariant: Sequoia reads Faraday's certificate with its user ID, a primary key that certifies and a subkey that signs, both ending with the key's term.
/// Regression: The key flags are left out or swapped, or a subkey made after the primary key has its term counted from the primary's creation.
/// Owner: domain
#[test]
fn sequoia_reads_what_each_key_is_for_and_when_it_ends() {
    let home = scratch("sq-cert");
    let mut k = key();
    k.subkey_created = MADE + 60;
    let cert = home.put(
        "cert.asc",
        &file(Armor::PublicKey, &k.certificate(MADE + 60)),
    );
    let said = inspect(&home, &cert);
    for held in [
        &hex(&k.fingerprint())[..],
        &hex(&k.subkey_fingerprint()),
        "UserID: Test Person <test@example.com>",
    ] {
        assert!(said.contains(held), "{held}:\n{said}");
    }
    assert!(said.contains("Key flags: certification"), "{said}");
    assert!(said.contains("Key flags: signing"), "{said}");
    let end = iso(MADE + 2 * YEAR).replace('T', " ").replace('Z', " UTC");
    assert_eq!(
        said.matches(&format!("Expiration time: {end}")).count(),
        2,
        "{said}"
    );
}

/// Invariant: Sequoia reads the reason and the message of a revocation Faraday makes, and the key it is merged into as revoked.
/// Regression: The reason is written with GnuPG's menu number in place of the packet's code, so another reason is shown.
/// Owner: domain
#[test]
fn sequoia_takes_the_revocation_certificate() {
    let home = scratch("sq-revoke");
    let k = key();
    let cert = home.put("cert.asc", &file(Armor::PublicKey, &k.certificate(MADE)));
    // Menu number 1 is code 2: a reason whose two numbers differ.
    let revocation = k.revocation(MADE + 120, Reason::Compromised, "Lost stick");
    let rev = home.put("revoke.asc", &file(Armor::PublicKey, &revocation));
    let said = inspect(&home, &rev);
    assert!(said.contains("Revocation Certificate"), "{said}");
    assert!(said.contains("compromised"), "{said}");
    assert!(said.contains("Message: Lost stick"), "{said}");
    let said = inspect(&home, &merge(&home, &cert, &rev));
    assert!(said.contains("Revoked"), "{said}");
}

const DATA: &[u8] = b"A file Faraday signs.\n";

/// Faraday's signature over [`DATA`] at `at`, in a file.
fn signed(home: &crate::common::Scratch, k: &Key, at: u32, hash: Hash) -> String {
    home.put(
        &format!("{at}.asc"),
        &file(Armor::Signature, &k.sign(DATA, at, hash)),
    )
}

/// Invariant: Sequoia, a second reader that shares no code with GnuPG, verifies Faraday's signatures over SHA-256 and SHA-512 and refuses one over other data.
/// Regression: A signature is written in a way GnuPG lets pass and the standard does not.
/// Owner: domain
#[test]
fn sequoia_verifies_the_signatures_and_refuses_other_data() {
    let home = scratch("sq-sign");
    let k = key();
    let cert = home.put("cert.asc", &file(Armor::PublicKey, &k.certificate(MADE)));
    let data = home.put("data.txt", DATA);
    for hash in [Hash::Sha256, Hash::Sha512] {
        let sig = signed(&home, &k, MADE + 60, hash);
        let ran = verify(&home, MADE + 3600, &cert, &sig, &data);
        assert!(ran.ok, "{hash:?}:\n{}", ran.said);
    }
    let other = home.put("other.txt", b"Other data.\n");
    let sig = signed(&home, &k, MADE + 60, Hash::Sha512);
    let ran = verify(&home, MADE + 3600, &cert, &sig, &other);
    assert!(!ran.ok, "over other data:\n{}", ran.said);
}

/// Invariant: Sequoia refuses a signature made after the key's term, and takes one made after a renewal merged into the certificate.
/// Regression: A renewed certificate's later term is not the one another reader takes.
/// Owner: domain
#[test]
fn sequoia_sees_a_key_expire_and_be_renewed() {
    let home = scratch("sq-expiry");
    let k = key();
    let end = MADE + 2 * YEAR;
    let cert = home.put("cert.asc", &file(Armor::PublicKey, &k.certificate(MADE)));
    let data = home.put("data.txt", DATA);
    // A signature is judged by the key as it stood when it was made.
    let late = signed(&home, &k, end + 50, Hash::Sha512);
    let ran = verify(&home, end + 200, &cert, &late, &data);
    assert!(!ran.ok, "made past its term:\n{}", ran.said);

    // Renewed at end + 100 for a year from then.
    let now = end + 100;
    let mut renewed = key();
    renewed.expiry = now - MADE + YEAR;
    let cert2 = home.put(
        "renewed.asc",
        &file(Armor::PublicKey, &renewed.certificate(now)),
    );
    let merged = merge(&home, &cert, &cert2);
    let sig = signed(&home, &renewed, now + 10, Hash::Sha512);
    let ran = verify(&home, now + 20, &merged, &sig, &data);
    assert!(ran.ok, "valid again:\n{}", ran.said);
}
