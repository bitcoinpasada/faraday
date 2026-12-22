//! A GPG key restored from its paperkey and its public certificate (`docs/GPG-PAPERKEY.md` §8),
//! judged by paperkey 1.6 and GnuPG 2.4: what Faraday reads of paperkey's lines and raw form is what
//! paperkey reads, a line paperkey refuses Faraday refuses on the same line, paperkey's restore of
//! Faraday's lines is Faraday's secret key, and the certificates GnuPG makes or merges are restored
//! or refused by what they are.
//!
//! The fixtures in `tools/vectors/paperkey/` were made by the tools (`make.sh` there, its README
//! naming each file). The tests that run the tools find them on PATH (`paperkey` also as
//! `FARADAY_PAPERKEY`) and fail without them.

use std::path::Path;
use std::process::Command;

use faraday_pgp::paperkey::{self, LineError, ReadError};
use faraday_pgp::{Armor, Certificate, Key, Reason, Refusal, restore};
use faraday_text::Text;
use zeroize::Zeroizing;

use crate::common::{
    MADE, Ran, YEAR, cert_of, file, gpg, gpg_at, hex, joined, key_of, packets, run, scratch, vector,
};

/// The key the fixtures were made from (`examples/paperkey_inputs.rs`): seeds with leading zero
/// bytes, so shorter secret MPIs.
fn key() -> Key {
    let mut k = crate::common::key();
    k.primary_seed[0] = 0;
    k.subkey_seed[0] = 0;
    k.subkey_seed[1] = 0;
    k
}

fn fixture(name: &str) -> Vec<u8> {
    vector(&format!("paperkey/{name}"))
}

fn text(name: &str) -> String {
    String::from_utf8(fixture(name)).expect("text")
}

/// The data of the lines Faraday shows for `k`.
fn data_of(k: &Key) -> Zeroizing<Vec<u8>> {
    paperkey::read_text(&k.paperkey()).expect("Faraday's lines read")
}

/// The fingerprints a paperkey for `cert` must hold.
fn keys_of(cert: &Certificate) -> [[u8; 20]; 2] {
    [cert.fingerprint(), cert.subkey_fingerprint()]
}

/// A secret part: usage 0, an MPI of `bits` and `bytes`, and its checksum.
fn secret_part(bits: u16, bytes: &[u8]) -> Vec<u8> {
    let mpi = [&bits.to_be_bytes()[..], bytes].concat();
    let sum = mpi.iter().map(|&b| u16::from(b)).sum::<u16>();
    [&[0], &mpi[..], &sum.to_be_bytes()].concat()
}

/// A paperkey's data for `k`'s two keys with these secret parts.
fn data_with(k: &Key, primary: &[u8], subkey: &[u8]) -> Vec<u8> {
    let mut data = vec![0];
    for (fp, secret) in [(k.fingerprint(), primary), (k.subkey_fingerprint(), subkey)] {
        data.push(4);
        data.extend_from_slice(&fp);
        data.extend_from_slice(&(secret.len() as u16).to_be_bytes());
        data.extend_from_slice(secret);
    }
    data
}

/// paperkey's restore of `secrets` (a file) onto the binary certificate `pubring`.
fn paperkey_restore(pubring: &str, secrets: &str, extra: &[&str]) -> Ran {
    let tool = std::env::var("FARADAY_PAPERKEY").unwrap_or_else(|_| "paperkey".to_string());
    run(
        &tool,
        Command::new(&tool)
            .args(["--pubring", pubring, "--secrets", secrets])
            .args(extra),
    )
}

// ---- Against paperkey ----

/// Invariant: The paperkey lines Faraday shows restore the key when typed back, in either case and with or without their numbers and spaces.
/// Regression: A seed with leading zero bytes is typed back as another key, or a line typed without its number is refused.
/// Owner: domain
#[test]
fn the_lines_faraday_shows_read_back_to_the_key() {
    for k in [key(), key_of(0x33, 0x44)] {
        let shown = k.paperkey();
        let r = restore(&cert_of(&k, MADE), &data_of(&k)).expect("restored");
        assert_eq!(r.key.primary_seed, k.primary_seed);
        assert_eq!(r.key.subkey_seed, k.subkey_seed);
        for (n, l) in (1..).zip(shown.lines()) {
            let read = paperkey::line(n, l).expect("a line");
            let bare = l.split_once(": ").unwrap().1.replace(' ', "");
            let again = paperkey::line(n, &bare.to_lowercase()).expect("the same line, typed bare");
            assert_eq!(*read.bytes, *again.bytes);
            assert_eq!(read.crc, again.crc);
        }
    }
}

/// Invariant: What paperkey 1.6 prints for a key, as text with its comments and in its raw form, reads as the lines Faraday shows for it.
/// Regression: Faraday's paperkey and paperkey's come to differ, so a paper made by one is not read by the other.
/// Owner: domain
#[test]
fn paperkeys_text_and_raw_output_read_as_faradays_lines() {
    let ours = data_of(&key());
    let theirs = paperkey::read_text(&text("faraday-key.txt")).expect("paperkey's text");
    assert_eq!(*theirs, *ours);
    let raw = paperkey::read_raw(&fixture("faraday-key.raw")).expect("paperkey's raw form");
    assert_eq!(*raw, *ours);
}

/// Invariant: paperkey restores the lines Faraday shows to Faraday's secret key.
/// Regression: Faraday's paper copy differs from paperkey's, so it cannot be restored with paperkey.
/// Owner: domain
#[test]
fn paperkey_restores_faradays_lines_to_faradays_secret_key() {
    let k = key();
    let dir = scratch("paperkey-restore");
    let cert = dir.put("cert.gpg", &k.certificate(MADE));
    let lines = dir.put("lines.txt", k.paperkey().as_bytes());
    let ran = paperkey_restore(&cert, &lines, &[]);
    assert!(ran.ok, "{}", ran.said);
    // paperkey writes every packet's header in the old format, where Faraday writes the new: the
    // packets are the same, tag and body.
    assert_eq!(packets(&ran.out), packets(&k.secret_key(MADE)));
}

/// Invariant: A line with a digit mistyped, a wrong last line and a damaged raw form are refused by Faraday where paperkey refuses them.
/// Regression: A line's CRC is not checked, so a mistyped digit is found only at the end or gives another key.
/// Owner: domain
#[test]
fn a_line_paperkey_refuses_faraday_refuses_on_the_same_line() {
    let k = key();
    let dir = scratch("paperkey-crc");
    let cert = dir.put("cert.gpg", &k.certificate(MADE));
    let refused = |bytes: &[u8], extra: &[&str], why: &str| {
        let ran = paperkey_restore(&cert, &dir.put("bad", bytes), extra);
        assert!(!ran.ok && ran.said.contains(why), "{why}: {}", ran.said);
    };
    let shown = k.paperkey();
    let mut lines: Vec<String> = shown.lines().map(str::to_string).collect();
    let last = lines.len() - 1;

    let whole = lines[last].clone();
    lines[last] = format!("{:3}: 000000", last + 1);
    let bad = lines.join("\n") + "\n";
    assert_eq!(paperkey::read_text(&bad).err(), Some(ReadError::Crc));
    refused(bad.as_bytes(), &[], "CRC of secret does not match");
    lines[last] = whole;

    // The first digit of line 3, after its number and colon.
    let digit = if &lines[2][5..6] == "0" { "1" } else { "0" };
    lines[2].replace_range(5..6, digit);
    let bad = lines.join("\n") + "\n";
    assert_eq!(
        paperkey::read_text(&bad).err(),
        Some(ReadError::Line(3, LineError::Crc))
    );
    refused(bad.as_bytes(), &[], "CRC on line 3 does not match");

    let mut raw = fixture("faraday-key.raw");
    raw[30] ^= 0x55;
    assert_eq!(paperkey::read_raw(&raw).err(), Some(ReadError::Crc));
    refused(
        &raw,
        &["--input-type", "raw"],
        "CRC of secret does not match",
    );
}

/// Invariant: A typed line is refused for what is wrong with it: another line's number, a character that is no digit, or digits missing.
/// Regression: A line typed in another's place is taken, so the key is put together in the wrong order.
/// Owner: domain
#[test]
fn a_typed_line_is_refused_for_what_is_wrong_with_it() {
    let shown = key().paperkey();
    let two = shown.lines().nth(1).unwrap();
    let bare = two.split_once(": ").unwrap().1.trim_end();
    let why = |text: &str| paperkey::line(2, text).err();
    assert_eq!(why(two), None);
    assert_eq!(
        paperkey::line(3, two).err(),
        Some(LineError::Number { typed: 2 })
    );
    assert_eq!(why(&format!("2x: {bare}")), Some(LineError::Chars));
    assert_eq!(why(&format!(": {bare}")), Some(LineError::Chars));
    assert_eq!(why(&format!("99999999999: {bare}")), Some(LineError::Chars));
    assert_eq!(why(&bare.replacen(' ', "O", 1)), Some(LineError::Chars));
    assert_eq!(why(&bare[..bare.len() - 1]), Some(LineError::Crc));
    assert_eq!(why("ABCD"), Some(LineError::Crc));
}

/// Invariant: A paperkey's text with a line that has no number, with its last line missing or with a line after it, and a raw form with nothing before its CRC, are refused.
/// Regression: A paperkey cut off before its last line is taken as whole, so a key is restored from part of its paper.
/// Owner: domain
#[test]
fn a_paperkey_that_does_not_end_with_its_crc_is_refused() {
    let shown = key().paperkey();
    let lines: Vec<&str> = shown.lines().collect();
    let n = lines.len() as u32;
    let why = |text: &str| paperkey::read_text(text).err();
    let bare = shown.replacen("  1: ", "", 1);
    assert_eq!(why(&bare), Some(ReadError::NoNumber(1)));
    let cut = lines[..lines.len() - 1].join("\n");
    assert_eq!(why(&cut), Some(ReadError::CrcMissing));
    let more = format!("{}{:3}: 000000\n", &*shown, n + 1);
    assert_eq!(why(&more), Some(ReadError::After(n + 1)));
    assert_eq!(
        paperkey::read_raw(&[0; 3]).err(),
        Some(ReadError::CrcMissing)
    );
}

/// Invariant: A paperkey GnuPG's key gives with no subkey reads as one entry, with the fingerprint paperkey names, and its certificate is refused as not of Faraday's shape.
/// Regression: A certificate without a signing subkey is restored as a key that cannot sign.
/// Owner: domain
/// A key of the shape of paperkey's own EdDSA check key: an Ed25519 primary that certifies and signs.
#[test]
fn a_key_with_no_subkey_reads_as_one_entry_and_is_refused_by_its_shape() {
    let text = text("gpg-no-subkey.txt");
    let fpr = text
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("# Secret portions of key "))
        .expect("paperkey's first comment names the key")
        .to_string();
    let data = paperkey::read_text(&text).expect("reads");
    let entries = paperkey::entries(&data).expect("its entries");
    assert_eq!(entries.len(), 1);
    assert_eq!(hex(&entries[0].fingerprint), fpr);
    assert_eq!(
        Certificate::read(&fixture("gpg-no-subkey.asc")).err(),
        Some(Refusal::Shape)
    );
}

// ---- Refusals ----

/// Invariant: A certificate with a key of another algorithm is refused with the name `gpg --list-keys` gives that key.
/// Regression: The name is read from the wrong field, or only the primary key is looked at, so a person is told of a key they do not have.
/// Owner: domain
/// GnuPG's default key (an Ed25519 primary with a cv25519 encryption subkey) and an RSA key.
#[test]
fn a_key_of_another_algorithm_is_refused_by_gnupgs_name_for_it() {
    for (name, algorithm, line) in [
        ("gpg-default.asc", "cv25519", "sub   cv25519 "),
        ("gpg-rsa3072.asc", "rsa3072", "pub   rsa3072 "),
    ] {
        assert_eq!(
            Certificate::read(&fixture(name)).err(),
            Some(Refusal::Algorithm(Text::of(algorithm))),
            "{name}"
        );
        let home = scratch("paperkey-algorithm");
        let ran = gpg(&home, &["--import", &home.put("cert.asc", &fixture(name))]);
        assert!(ran.ok, "{}", ran.said);
        let listed = gpg(&home, &["--list-keys"]).said;
        assert!(listed.contains(line), "{name}:\n{listed}");
    }
}

/// `k`'s certificate with its primary key's packet replaced by one of `algorithm` and `fields`.
fn with_primary(k: &Key, algorithm: u8, fields: &[u8]) -> Option<Refusal> {
    let mut whole = packets(&k.certificate(MADE));
    whole[0].1.truncate(5);
    whole[0].1.push(algorithm);
    whole[0].1.extend_from_slice(fields);
    Certificate::read(&file(Armor::PublicKey, &joined(&whole))).err()
}

/// Invariant: A key on a curve GnuPG has no name for is refused with the curve's object identifier in dots.
/// Regression: An arc of more than seven bits, which takes two bytes, is written as two arcs.
/// Owner: domain
/// secp224r1 is 1.3.132.0.33 (SEC 2).
#[test]
fn a_curve_without_a_name_is_refused_by_its_identifier() {
    let ecdsa = [5, 0x2B, 0x81, 0x04, 0x00, 0x21, 0, 3, 4];
    assert_eq!(
        with_primary(&key(), 19, &ecdsa),
        Some(Refusal::Algorithm(Text::of("E_1.3.132.0.33")))
    );
}

/// Invariant: A certificate is refused unless it is one Ed25519 primary key with a user ID and one Ed25519 subkey that signs.
/// Regression: A second subkey, a second key or a subkey that does not sign is passed over, and the key restored is not the one the certificate states.
/// Owner: domain
#[test]
fn a_certificate_of_another_shape_is_refused() {
    let k = key();
    let refused = |packets: &[(u8, Vec<u8>)]| {
        Certificate::read(&file(Armor::PublicKey, &joined(packets))).err()
    };
    let mut nameless = key();
    nameless.user_ids.clear();
    assert_eq!(
        refused(&packets(&nameless.certificate(MADE))),
        Some(Refusal::NoUserId)
    );

    let whole = packets(&k.certificate(MADE));
    assert_eq!(refused(&whole), None);
    let second_subkey = [&whole[..], &whole[3..]].concat();
    assert_eq!(refused(&second_subkey), Some(Refusal::Shape));
    let second_key = [&whole[..1], &whole[..]].concat();
    assert_eq!(refused(&second_key), Some(Refusal::Shape));
    let user_id_last = [&whole[..1], &whole[3..], &whole[1..3]].concat();
    assert_eq!(refused(&user_id_last), Some(Refusal::Shape));
    // The binding's key flags, a subpacket of type 27: encryption in place of signing.
    let mut encrypts = whole.clone();
    let flags = encrypts[4].1.windows(3).position(|w| w == [2, 27, 0x02]);
    encrypts[4].1[flags.expect("the flags") + 2] = 0x0C;
    assert_eq!(refused(&encrypts), Some(Refusal::Shape));
    // An Ed25519 key under RFC 9580's own number: not refused as "ed25519", which Faraday restores.
    assert_eq!(with_primary(&k, 27, &[9; 32]), Some(Refusal::Shape));

    let sig = k.sign(b"x", MADE, faraday_pgp::Hash::Sha512);
    assert_eq!(
        Certificate::read(&file(Armor::Signature, &sig)).err(),
        Some(Refusal::NotCertificate)
    );
}

/// Invariant: A paperkey protected by a passphrase is refused as protected, as soon as the line that says so is typed.
/// Regression: The protected secret is read as a seed, so the person is told the paper is for another key.
/// Owner: domain
/// A key of Faraday's shape made by GnuPG; the octet that says it is protected is on its second line.
#[test]
fn a_paperkey_protected_by_a_passphrase_is_refused() {
    let cert = Certificate::read(&fixture("gpg-protected.asc")).expect("of Faraday's shape");
    let data = paperkey::read_text(&text("gpg-protected.txt")).unwrap();
    let typed = |lines: usize| {
        paperkey::check(
            &data[..lines * paperkey::LINE_BYTES],
            &keys_of(&cert),
            false,
        )
    };
    assert!(typed(1).is_ok(), "line 1 is the key's");
    assert_eq!(typed(2), Err(Refusal::Protected));
    assert_eq!(restore(&cert, &data).err(), Some(Refusal::Protected));
}

/// Invariant: A key of Faraday's shape made by GnuPG, whose secrets do make its public keys, is not restored, since its signatures are not the ones Faraday makes.
/// Regression: A signature that cannot be made again is passed over, so a certificate that states what its key never signed is restored.
/// Owner: domain
#[test]
fn a_key_of_faradays_shape_made_by_gnupg_is_not_restored() {
    let cert = Certificate::read(&fixture("gpg-unprotected.asc")).expect("of Faraday's shape");
    let data = paperkey::read_text(&text("gpg-unprotected.txt")).unwrap();
    assert!(paperkey::check(&data, &keys_of(&cert), true).is_ok());
    assert_eq!(restore(&cert, &data).err(), Some(Refusal::NotOurs));
}

/// The line, counting from 1, at which `check` first refuses the lines of `k` against `keys`, and
/// its refusal.
fn refused_at(k: &Key, keys: &[[u8; 20]; 2]) -> Option<(usize, Refusal)> {
    let data = data_of(k);
    (1..=data.len().div_ceil(paperkey::LINE_BYTES)).find_map(|n| {
        let typed = data.len().min(n * paperkey::LINE_BYTES);
        let refusal = paperkey::check(&data[..typed], keys, false).err()?;
        Some((n, refusal))
    })
}

/// Invariant: A paperkey for another key is refused at its first line, and one for another subkey of the same key at the line that completes the subkey's fingerprint.
/// Regression: The subkey's fingerprint is not compared, so the paper of a key whose subkey was replaced is typed to the end and restored wrong.
/// Owner: domain
#[test]
fn a_paperkey_for_another_key_or_subkey_is_refused_at_its_header() {
    let a = key_of(0x55, 0x66);
    let b = cert_of(&key_of(0x77, 0x88), MADE);
    let data = data_of(&a);
    let other_key = Refusal::OtherKey(a.fingerprint());
    assert_eq!(refused_at(&a, &keys_of(&b)), Some((1, other_key.clone())));
    assert_eq!(restore(&b, &data).err(), Some(other_key));

    let other = cert_of(&key_of(0x55, 0x99), MADE);
    assert_eq!(other.fingerprint(), a.fingerprint(), "the same primary key");
    let other_subkey = Refusal::OtherSubkey(a.subkey_fingerprint());
    // The subkey's fingerprint is bytes 62 to 81 of the data: line 4.
    assert_eq!(
        refused_at(&a, &keys_of(&other)),
        Some((4, other_subkey.clone()))
    );
    assert_eq!(restore(&other, &data).err(), Some(other_subkey));
}

/// Invariant: A paperkey's data that is not one whole entry for each of the certificate's two keys is refused alike as it is typed and at the restore, and a good one is taken at every byte of the way.
/// Regression: A paper with a key missing or one too many is taken as whole.
/// Owner: domain
#[test]
fn a_paperkey_that_is_not_the_two_keys_whole_is_refused() {
    let k = key_of(0x33, 0x44);
    let cert = cert_of(&k, MADE);
    let keys = keys_of(&cert);
    let data = data_of(&k).to_vec();
    for n in 0..=data.len() {
        assert!(paperkey::check(&data[..n], &keys, false).is_ok(), "{n}");
    }
    // The format's octet, then two entries of one length.
    let second = 1 + (data.len() - 1) / 2;
    let changed = |at: usize, to: u8| {
        let mut out = data.clone();
        out[at] = to;
        out
    };
    for (bad, why) in [
        (changed(0, 1), Refusal::FormatVersion(1)),
        (changed(second, 5), Refusal::Version(5)),
        (data[..second].to_vec(), Refusal::Count(1)),
        ([&data[..], &data[second..]].concat(), Refusal::Count(3)),
        (data[..data.len() - 1].to_vec(), Refusal::Unreadable),
        (data[..second + 10].to_vec(), Refusal::Unreadable),
        (Vec::new(), Refusal::Unreadable),
    ] {
        assert_eq!(paperkey::check(&bad, &keys, true), Err(why.clone()));
        assert_eq!(restore(&cert, &bad).err(), Some(why));
    }
    // A secret part longer than any seed's, refused when its length is typed.
    let long = changed(1 + 1 + 20 + 1, paperkey::SECRET_MAX as u8 + 1);
    assert_eq!(
        paperkey::check(&long[..25], &keys, false),
        Err(Refusal::Unreadable)
    );
}

/// Invariant: A secret part that is not one seed written in full, with its checksum and nothing after it, is refused as unreadable.
/// Regression: The checksum or the length is not checked, so a damaged secret is reported as another key's.
/// Owner: domain
#[test]
fn a_secret_part_that_is_not_one_whole_seed_is_refused() {
    let k = key_of(0x33, 0x44);
    let cert = cert_of(&k, MADE);
    // 0x33 and 0x44 leave two and one of the top byte's bits unset.
    let (primary, subkey) = (secret_part(254, &[0x33; 32]), secret_part(255, &[0x44; 32]));
    let restored = |primary: &[u8]| restore(&cert, &data_with(&k, primary, &subkey)).err();
    assert_eq!(restored(&primary), None);
    let mut sum = primary.clone();
    *sum.last_mut().unwrap() ^= 1;
    for bad in [
        sum,
        [&primary[..], &[0]].concat(),
        // A leading zero byte the bit count hides, and a count of one bit too many.
        secret_part(256, &[&[0], &[0x33; 31][..]].concat()),
        secret_part(255, &[0x33; 32]),
        secret_part(264, &[0x80; 33]),
        vec![0, 0, 0],
        Vec::new(),
    ] {
        assert_eq!(restored(&bad), Some(Refusal::Unreadable), "{bad:02X?}");
    }
}

/// Invariant: A paperkey whose headers are the key's and whose secrets are other seeds is refused as not matching the public key.
/// Regression: The secrets are taken once every CRC and fingerprint holds, as paperkey and `gpg --import` take them, so a key that cannot sign is restored.
/// Owner: domain
#[test]
fn a_secret_that_does_not_make_the_public_key_is_refused() {
    let k = key_of(0x33, 0x44);
    let cert = cert_of(&k, MADE);
    let (primary, subkey) = (secret_part(254, &[0x33; 32]), secret_part(255, &[0x44; 32]));
    let other = secret_part(255, &[0x5A; 32]);
    for data in [
        data_with(&k, &other, &subkey),
        data_with(&k, &primary, &other),
    ] {
        assert!(paperkey::check(&data, &keys_of(&cert), true).is_ok());
        assert_eq!(restore(&cert, &data).err(), Some(Refusal::Mismatch));
    }
}

// ---- Certificates as they arrive ----

/// `certs` imported into one GnuPG home in turn, then the key exported as armour.
fn merged(name: &str, now: u32, certs: &[Vec<u8>], fp: &[u8; 20]) -> Vec<u8> {
    let home = scratch(name);
    for cert in certs {
        let ran = gpg_at(&home, now, &["--import", &home.put("cert.asc", cert)]);
        assert!(ran.ok, "{}", ran.said);
    }
    let ran = gpg_at(&home, now, &["--armor", "--export", &hex(fp)]);
    assert!(ran.ok, "{}", ran.said);
    ran.out
}

/// The key renewed a year after it was made, for three years from then, and the time of it.
fn renewed() -> (Key, u32) {
    let mut k = key();
    k.expiry = 4 * YEAR;
    (k, MADE + YEAR)
}

/// Invariant: A renewed certificate GnuPG has merged with the old one restores with the new expiry and as the renewed certificate, with the revocation Faraday keeps at Make.
/// Regression: The first self-signature is taken and not the newest, so a renewed key is restored with its old expiry.
/// Owner: domain
#[test]
fn a_certificate_merged_by_gnupg_restores_from_its_newest_self_signature() {
    let k = key();
    let (new, at) = renewed();
    let certs = [
        file(Armor::PublicKey, &k.certificate(MADE)),
        file(Armor::PublicKey, &new.certificate(at)),
    ];
    let both = merged("paperkey-merged", at + 60, &certs, &k.fingerprint());
    // GnuPG kept the older self-signatures beside the newer ones: two on the user ID and two
    // bindings, each made again and compared.
    let tags = faraday_pgp::read_public(&both).expect("public").tags;
    assert_eq!(tags.iter().filter(|&&t| t == 2).count(), 4);
    let cert = Certificate::read(&both).expect("reads");
    let r = restore(&cert, &data_of(&k)).expect("restored");
    assert_eq!(r.key.expiry, new.expiry);
    assert_eq!(r.certified_at, at);
    assert_eq!(r.certificate, new.certificate(at));
    assert_eq!(*r.revocation, k.revocation(MADE, Reason::Unspecified, ""));
    assert_eq!(r.revoked, None);
}

/// Invariant: A certificate restores when its newest signatures are all there, also beside an older binding whose user ID signature was dropped, and not when one of the newest is missing.
/// Regression: The older binding's term is worked out from the primary key's creation and not the subkey's, so a certificate GnuPG has cleaned is refused; or a certificate with half a renewal is restored as renewed.
/// Owner: domain
#[test]
fn a_certificate_restores_when_its_newest_signatures_are_all_there() {
    let mut k = key();
    k.subkey_created = MADE + 60;
    let (mut new, at) = renewed();
    new.subkey_created = MADE + 60;
    let old = packets(&k.certificate(MADE + 60));
    let new_packets = packets(&new.certificate(at));
    let restored = |packets: &[(u8, Vec<u8>)]| {
        let cert = Certificate::read(&file(Armor::PublicKey, &joined(packets))).expect("reads");
        restore(&cert, &data_of(&k)).map(|r| (r.key.expiry, r.certificate))
    };
    // The key, the user ID, its new signature, the subkey, then the bindings.
    let start = [&old[..2], &new_packets[2..3], &old[3..]].concat();
    assert_eq!(restored(&start), Err(Refusal::NotOurs));
    let cleaned = [&start[..], &new_packets[4..]].concat();
    assert_eq!(restored(&cleaned), Ok((new.expiry, new.certificate(at))));
}

/// Invariant: A certificate with the key's own revocation, merged in by GnuPG, restores marked revoked at that time.
/// Regression: The revocation is passed over, so a revoked key is restored as good.
/// Owner: domain
#[test]
fn a_revoked_certificate_restores_marked_revoked() {
    let k = key();
    let when = MADE + 100;
    let certs = [
        file(Armor::PublicKey, &k.certificate(MADE)),
        file(
            Armor::PublicKey,
            &k.revocation(when, Reason::Retired, "Not used"),
        ),
    ];
    let both = merged("paperkey-revoked", when + 60, &certs, &k.fingerprint());
    let cert = Certificate::read(&both).expect("reads");
    assert_eq!(cert.revoked_at(), Some(when));
    let r = restore(&cert, &data_of(&k)).expect("restored");
    assert_eq!(r.revoked, Some(when));
    assert_eq!(r.certificate, k.certificate(MADE));
}

/// Invariant: A certificate another GnuPG key has certified restores without that certification, which is counted.
/// Regression: A signature by another key is made again as the key's own, so a certificate a friend signed is refused.
/// Owner: domain
#[test]
fn a_certification_by_another_key_is_set_aside_and_counted() {
    let k = key();
    let fpr = hex(&k.fingerprint());
    let home = scratch("paperkey-certified");
    let signed = |home: &Path, args: &[&str]| {
        let ran = gpg(home, &[&["--passphrase", ""], args].concat());
        assert!(ran.ok, "{}", ran.said);
        ran.out
    };
    let user = "Other Person <other@example.com>";
    signed(
        &home,
        &["--quick-generate-key", user, "ed25519", "cert", "never"],
    );
    let cert = home.put("cert.asc", &file(Armor::PublicKey, &k.certificate(MADE)));
    signed(&home, &["--import", &cert]);
    signed(&home, &["--quick-sign-key", &fpr]);
    let cert = Certificate::read(&signed(&home, &["--armor", "--export", &fpr])).expect("reads");
    assert_eq!(cert.set_aside(), 1);
    let r = restore(&cert, &data_of(&k)).expect("restored");
    assert_eq!(r.set_aside, 1);
    assert_eq!(r.certificate, k.certificate(MADE));
}
