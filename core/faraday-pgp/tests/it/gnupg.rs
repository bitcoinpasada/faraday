//! What Faraday writes, judged by GnuPG (`docs/FLOWS.md` "GPG"): `gpg` imports the certificate
//! with both keys and the user ID, verifies detached signatures over SHA-256 and SHA-512 and
//! rejects one over other data, takes the revocation certificate, sees a key as expired and valid
//! again once renewed, refuses a `.rev` file until its colon is taken out, and imports the
//! armoured secret key.
//!
//! `gpg` is found on PATH. A machine without it fails the test; nothing skips.

use std::path::Path;

use faraday_pgp::{Armor, Hash, Reason, armor_secret};

use crate::common::{MADE, YEAR, file, gpg, gpg_at, hex, key, packets, scratch};

/// The `pub:` line of `gpg --list-keys` at `now`.
fn pub_line(home: &Path, now: u32) -> String {
    let listing = gpg_at(home, now, &["--with-colons", "--list-keys"]).said;
    listing
        .lines()
        .find(|l| l.starts_with("pub:"))
        .unwrap_or_else(|| panic!("no pub line:\n{listing}"))
        .to_string()
}

/// Invariant: GnuPG imports Faraday's certificate with both keys and the user ID, verifies its SHA-256 and SHA-512 signatures and refuses them over other data, and takes its revocation.
/// Regression: Faraday writes a certificate, signature or revocation GnuPG refuses or reads otherwise.
/// Owner: domain
#[test]
fn gnupg_takes_the_certificate_signatures_and_revocation() {
    const DATA: &[u8] = b"A file Faraday signs.\n";
    let home = scratch("gpg");
    let k = key();
    let cert = home.put("cert.asc", &file(Armor::PublicKey, &k.certificate(MADE)));
    let ran = gpg(&home, &["--import", &cert]);
    assert!(ran.ok, "gpg refused the certificate:\n{}", ran.said);
    let listing = gpg(&home, &["--with-colons", "--list-keys"]).said;
    for held in [
        format!("fpr:::::::::{}:", hex(&k.fingerprint())),
        format!("fpr:::::::::{}:", hex(&k.subkey_fingerprint())),
        "Test Person <test@example.com>".to_string(),
    ] {
        assert!(listing.contains(&held), "{held}:\n{listing}");
    }

    let data = home.put("data.txt", DATA);
    let other = home.put("other.txt", b"Other data.\n");
    for hash in [Hash::Sha256, Hash::Sha512] {
        let signed = file(Armor::Signature, &k.sign(DATA, MADE + 60, hash));
        let sig = home.put("data.txt.asc", &signed);
        let ran = gpg(&home, &["--verify", &sig, &data]);
        assert!(
            ran.ok && ran.said.contains("GOODSIG") && ran.said.contains("VALIDSIG"),
            "{hash:?}:\n{}",
            ran.said
        );
        let ran = gpg(&home, &["--verify", &sig, &other]);
        assert!(
            !ran.ok && ran.said.contains("BADSIG"),
            "{hash:?} over other data:\n{}",
            ran.said
        );
    }

    let revocation = k.revocation(MADE + 120, Reason::Retired, "Not used");
    let rev = home.put("revoke.asc", &file(Armor::PublicKey, &revocation));
    let ran = gpg(&home, &["--import", &rev]);
    assert!(ran.ok, "gpg refused the revocation:\n{}", ran.said);
    assert!(pub_line(&home, MADE + 3600).starts_with("pub:r:"));
}

/// Invariant: GnuPG verifies a Faraday signature whose r or s starts with a zero byte and is written as a shorter MPI.
/// Regression: A signature with a leading zero byte is written with a wrong MPI length, so GnuPG refuses it now and then.
/// Owner: domain
#[test]
fn a_signature_whose_r_or_s_starts_with_a_zero_byte_verifies() {
    const DATA: &[u8] = b"A file Faraday signs.\n";
    let k = key();
    // The bytes of the two MPIs at the end of a version-4 signature.
    let mpis = |sig: &[u8]| -> [usize; 2] {
        let body = &packets(sig)[0].1;
        let field = |at: usize| usize::from(u16::from_be_bytes([body[at], body[at + 1]]));
        let unhashed = 6 + field(4);
        let r_at = unhashed + 2 + field(unhashed) + 2;
        let r = field(r_at).div_ceil(8);
        [r, field(r_at + 2 + r).div_ceil(8)]
    };
    // One signature in about 128 has one: the first is found in a few hundred.
    let (at, sig) = (MADE..MADE + 10_000)
        .map(|t| (t, k.sign(DATA, t, Hash::Sha512)))
        .find(|(_, sig)| mpis(sig).iter().any(|&n| n < 32))
        .expect("a signature with a short r or s in 10,000 tries");
    let home = scratch("short-sig");
    let cert = home.put("cert.asc", &file(Armor::PublicKey, &k.certificate(MADE)));
    let ran = gpg_at(&home, at + 60, &["--import", &cert]);
    assert!(ran.ok, "{}", ran.said);
    let sig = home.put("data.asc", &file(Armor::Signature, &sig));
    let data = home.put("data.txt", DATA);
    let ran = gpg_at(&home, at + 60, &["--verify", &sig, &data]);
    assert!(
        ran.ok && ran.said.contains("GOODSIG"),
        "signature at {at} with a short MPI:\n{}",
        ran.said
    );
}

/// Invariant: GnuPG sees a Faraday key expire at the end of its term and be valid again, subkey with it, once a certificate renewed later is imported.
/// Regression: A key's expiry is written from another time, or a renewal leaves it expired.
/// Owner: domain
/// The renewed term is counted from the renewal, as `gpg --quick-set-expire` does.
#[test]
fn gnupg_sees_a_key_expire_and_be_renewed() {
    let home = scratch("gpg-expiry");
    let k = key();
    let end = MADE + 2 * YEAR;
    let cert = home.put("cert.asc", &file(Armor::PublicKey, &k.certificate(MADE)));
    let ran = gpg(&home, &["--import", &cert]);
    assert!(ran.ok, "{}", ran.said);
    let line = pub_line(&home, MADE + 3600);
    assert!(line.starts_with("pub:-:"), "{line}");
    assert!(
        line.contains(&format!(":{end}:")),
        "expires at {end}: {line}"
    );
    let line = pub_line(&home, end + 100);
    assert!(line.starts_with("pub:e:"), "expired: {line}");

    // Renewed at end + 100 for a year from then.
    let now = end + 100;
    let mut renewed = key();
    renewed.expiry = now - MADE + YEAR;
    let cert = home.put(
        "renewed.asc",
        &file(Armor::PublicKey, &renewed.certificate(now)),
    );
    let ran = gpg_at(&home, now, &["--import", &cert]);
    assert!(ran.ok, "{}", ran.said);
    let line = pub_line(&home, now + 10);
    assert!(line.starts_with("pub:-:"), "valid again: {line}");
    assert!(
        line.contains(&format!(":{}:", now + YEAR)),
        "expires a year from the renewal: {line}"
    );
    let listing = gpg_at(&home, now + 10, &["--with-colons", "--list-keys"]).said;
    assert!(
        listing.lines().any(|l| l.starts_with("sub:-:")),
        "{listing}"
    );
}

/// Invariant: GnuPG refuses a revocation file Faraday writes until the colon before its block is removed, then revokes the key.
/// Regression: GPG revocation certificates were written to the stick at Make, and exported not as GnuPG does (main bd1a3959d)
/// Owner: domain
/// GnuPG 2.4 lays out `openpgp-revocs.d/<FPR>.rev` so.
#[test]
fn gnupg_refuses_a_rev_file_until_its_colon_is_removed() {
    let home = scratch("rev");
    let k = key();
    let cert = home.put("cert.asc", &file(Armor::PublicKey, &k.certificate(MADE)));
    let ran = gpg(&home, &["--import", &cert]);
    assert!(ran.ok, "{}", ran.said);
    let text = k.revocation_file(&k.revocation(MADE + 120, Reason::Superseded, ""));
    let rev = home.put("key.rev", text.as_bytes());
    gpg(&home, &["--import", &rev]);
    let line = pub_line(&home, MADE + 3600);
    assert!(line.starts_with("pub:-:"), "not revoked: {line}");
    let opened = text.replacen("\n:-----BEGIN", "\n-----BEGIN", 1);
    let rev = home.put("key.rev", opened.as_bytes());
    let ran = gpg(&home, &["--import", &rev]);
    assert!(ran.ok, "{}", ran.said);
    let line = pub_line(&home, MADE + 3600);
    assert!(line.starts_with("pub:r:"), "revoked: {line}");
}

/// Invariant: A revocation file lists the key, its fingerprint and each user ID before the colon as GnuPG lists them.
/// Regression: The text before the colon names the key otherwise than GnuPG, so a person cannot tell which key it revokes.
/// Owner: domain
#[test]
fn the_rev_file_lists_the_key_as_gnupg_does() {
    let k = key();
    let file = k.revocation_file(&k.revocation(MADE, Reason::Unspecified, ""));
    let want = format!(
        "pub   ed25519 2026-05-28 [C] [expires: 2028-05-27]\n      {}\nuid          Test Person <test@example.com>\n",
        hex(&k.fingerprint())
    );
    assert!(file.contains(&want), "{}", &*file);
}

/// Invariant: GnuPG imports Faraday's armoured secret key under its fingerprint.
/// Regression: The armoured secret key is written in a form GnuPG refuses.
/// Owner: domain
#[test]
fn gnupg_imports_the_armoured_secret_key() {
    let home = scratch("gpg-secret");
    let k = key();
    let secret = home.put("secret.asc", &armor_secret(&k, MADE));
    let ran = gpg(&home, &["--import", &secret]);
    assert!(ran.ok, "{}", ran.said);
    let listing = gpg(&home, &["--with-colons", "--list-secret-keys"]).said;
    let fpr = listing
        .lines()
        .find(|l| l.starts_with("fpr:"))
        .unwrap_or_else(|| panic!("no secret key listed:\n{listing}"));
    assert!(fpr.contains(&hex(&k.fingerprint())), "{fpr}");
}

/// Invariant: A subkey made after its key's term is written as expired, not as one that never expires.
/// Regression: The time left is taken below zero and written as 0, which every reader takes for never.
/// Owner: domain
#[test]
fn a_subkey_made_after_the_keys_term_is_not_written_as_everlasting() {
    let mut k = key();
    k.expiry = 100;
    k.subkey_created = MADE + 200;
    let binding = &packets(&k.certificate(MADE + 200))[4].1;
    // The key expiry subpacket: five bytes, of type 9.
    let expiry = binding.windows(6).find(|w| w[..2] == [5, 9]);
    assert_ne!(expiry.expect("the subkey's expiry")[2..], [0; 4]);
}
