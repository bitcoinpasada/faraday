//! The armoured secret key Faraday keeps in a KDBX vault's GPG entry (`docs/VAULT.md` §7): what
//! `armor_secret` writes reads back as the same key, and anything else (another key's packets, a
//! passphrase on the key, a changed byte, an added packet, a block that is not a secret key) does
//! not read.

use faraday_pgp::{Armor, Key, armor, armor_secret, read_secret_at};
use faraday_text::Text;

use crate::common::{MADE, joined, packets};

fn key() -> Key {
    let mut k = crate::common::key();
    k.subkey_created = MADE + 60;
    k
}

fn same(a: &Key, b: &Key) -> bool {
    a.primary_seed == b.primary_seed
        && a.created == b.created
        && a.subkey_seed == b.subkey_seed
        && a.subkey_created == b.subkey_created
        && a.user_ids == b.user_ids
        && a.expiry == b.expiry
}

/// The text of a private key block holding `packets`.
pub fn private_block(packets: &[u8]) -> String {
    armor(Armor::PublicKey, packets).replace("PUBLIC KEY BLOCK", "PRIVATE KEY BLOCK")
}

fn reads(text: &str) -> bool {
    read_secret_at(text.as_bytes()).is_some()
}

/// The text of [`key`]'s armoured secret key.
fn text() -> String {
    String::from_utf8(armor_secret(&key(), MADE + 60).to_vec()).unwrap()
}

/// Invariant: A GPG key written into a vault reads back as the same key with the time it was certified, whatever its seeds, user IDs and expiry.
/// Regression: A seed with leading zero bytes is read back shifted, or a second or long user ID or a key that never expires does not read, so the key is lost.
/// Owner: domain
#[test]
fn a_key_reads_back_as_written() {
    let mut zero_seeds = key();
    zero_seeds.primary_seed[0] = 0;
    zero_seeds.subkey_seed[0] = 0;
    zero_seeds.subkey_seed[1] = 0;
    let mut never = key();
    never.expiry = 0;
    let mut two_ids = key();
    two_ids
        .user_ids
        .push(Text::of("Second <second@example.com>"));
    let mut long_id = key();
    long_id.user_ids = vec![Text::of(&"x".repeat(300))];
    for k in [zero_seeds, never, two_ids, long_id] {
        let at = MADE + 3600;
        let (back, back_at) = read_secret_at(&armor_secret(&k, at)).expect("reads");
        assert!(same(&back, &k));
        assert_eq!(back_at, at);
    }
}

/// Invariant: A GPG key whose armour another program gave a header, CRLF line ends or blank lines around it still reads.
/// Regression: The armour is compared as text, so a vault saved again by another program loses its GPG key.
/// Owner: domain
#[test]
fn line_ends_and_headers_do_not_matter() {
    let text = text();
    assert!(reads(&text.replace('\n', "\r\n")));
    assert!(reads(&text.replacen("\n\n", "\nComment: kept\n\n", 1)));
    assert!(reads(&format!("\n{text}\n\n")));
}

/// Invariant: A private key block that is not byte for byte the key Faraday writes is not read: a changed seed or signature, the same packet under another header, a second key after the first, or public packets.
/// Regression: The key is taken from its seeds without being written again and compared, so a vault's altered GPG key is used.
/// Owner: domain
#[test]
fn what_is_not_exactly_the_key_faraday_writes_is_not_read() {
    let k = key();
    let whole = packets(&k.secret_key(MADE + 60));
    assert!(reads(&private_block(&joined(&whole))));

    // The secret part follows the public body: 1 + 4 + 1 + 10 + 2 + 33 bytes.
    let secret = 51;
    let mut seed = whole.clone();
    seed[0].1[secret + 8] ^= 1;
    assert!(!reads(&private_block(&joined(&seed))));
    let mut signature = whole.clone();
    let last = signature[4].1.len() - 10;
    signature[4].1[last] ^= 1;
    assert!(!reads(&private_block(&joined(&signature))));

    // The primary key's length in the five-octet form, and its header in the old format.
    let rest = [&whole[0].1[..], &joined(&whole[1..])].concat();
    let n = whole[0].1.len() as u8;
    for header in [&[0xC5, 255, 0, 0, 0, n][..], &[0x94, n]] {
        assert!(!reads(&private_block(&[header, &rest].concat())));
    }

    let twice = [&whole[..], &whole[..]].concat();
    assert!(!reads(&private_block(&joined(&twice))));
    assert!(!reads(&private_block(&k.certificate(MADE + 60))));
}

/// Invariant: A secret key protected by a passphrase, or whose secret part has a wrong checksum, is not read.
/// Regression: The octet that says a passphrase protects the key is skipped, so encrypted bytes are taken for a seed.
/// Owner: domain
#[test]
fn a_secret_key_with_a_passphrase_or_a_wrong_checksum_is_not_read() {
    let whole = packets(&key().secret_key(MADE + 60));
    // String-to-key usage 254, as GnuPG writes a key with a passphrase.
    let mut protected = whole.clone();
    assert_eq!(protected[0].1[51], 0);
    protected[0].1[51] = 254;
    assert!(!reads(&private_block(&joined(&protected))));
    let mut sum = whole;
    *sum[0].1.last_mut().unwrap() ^= 1;
    assert!(!reads(&private_block(&joined(&sum))));
}

/// Invariant: A private key block without its checksum or with a wrong one, with a blank line inside or anything after its end, or armoured as a public key, is not read.
/// Regression: A block whose checksum is missing is read, so a damaged entry's key is used.
/// Owner: domain
#[test]
fn armour_that_is_off_is_not_read() {
    let text = text();
    let sum = text.lines().rev().nth(1).unwrap();
    for off in [
        text.replace(&format!("{sum}\n"), ""),
        text.replace(sum, "=AAAA"),
        text.replacen("\n\n", "\n\n\n", 1),
        format!("{text}x\n"),
        text.replace("PRIVATE", "PUBLIC"),
    ] {
        assert_ne!(off, text);
        assert!(!reads(&off), "{off}");
    }
}
