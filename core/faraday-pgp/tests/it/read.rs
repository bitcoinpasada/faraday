//! `read_public` and `read_public_armor` (F22, F32): a file that is one armoured block of public
//! OpenPGP packets, each read to its exact end, reads as a public key or a signature, and anything
//! else does not. The lengths a packet may have are in `lengths`.

use faraday_pgp::{Armor, Hash, Reason, armor, armor_with, read_public, read_public_armor};
use faraday_text::Text;

use crate::common::{MADE, file, joined, key, packet, packets};

fn certificate() -> Text {
    armor(Armor::PublicKey, &key().certificate(MADE))
}

fn revocation() -> Vec<u8> {
    key().revocation(MADE + 60, Reason::Retired, "Not used")
}

fn read(text: &str) -> Option<Armor> {
    read_public_armor(text.as_bytes())
}

/// What a key block of `packets` reads as.
fn read_key(packets: &[u8]) -> Option<Armor> {
    read_public_armor(&file(Armor::PublicKey, packets))
}

/// Invariant: Faraday's own armoured certificate and detached signature read as public OpenPGP blocks, the certificate with its packets in order and its user ID as text.
/// Regression: Faraday's own GPG public keys, revocation certificates and signatures, copied between sticks, were read as text and asked "This may be a secret" (main 08d4ec447)
/// Owner: domain
#[test]
fn the_certificate_and_the_signature_read_as_public() {
    let block = read_public(certificate().as_bytes()).expect("a public key");
    assert_eq!(block.kind, Armor::PublicKey);
    assert_eq!(block.tags, vec![6, 13, 2, 14, 2]);
    assert_eq!(block.texts, vec!["Test Person <test@example.com>"]);
    let sig = key().sign(b"A file Faraday signs.\n", MADE + 60, Hash::Sha256);
    assert_eq!(read(&armor(Armor::Signature, &sig)), Some(Armor::Signature));
}

/// Invariant: A revocation certificate is not a public block, whether armoured bare or laid out as GnuPG's file with its colon.
/// Regression: A revocation certificate, which revokes the key for whoever holds it, is copied as a public file.
/// Owner: domain
#[test]
fn a_revocation_certificate_is_not_public() {
    // Whoever has it can revoke the key (F32): in a key block it holds no public key packet to
    // start with, and the file GnuPG lays out around it has text and a colon before its dashes.
    assert_eq!(read_key(&revocation()), None);
    assert_eq!(read(&key().revocation_file(&revocation())), None);
}

/// Invariant: A public key block reads the same with CRLF line ends and with blank lines around it.
/// Regression: Line ends or blank lines a mail program adds make a public block read as text.
/// Owner: domain
#[test]
fn crlf_line_ends_and_blank_lines_around_the_block_read() {
    let mailed = format!("\r\n{}\r\n\r\n", certificate().replace('\n', "\r\n"));
    assert_eq!(read(&mailed), Some(Armor::PublicKey));
}

/// Invariant: An armour header GnuPG does not write, one without its space and one with a control character in its value do not read.
/// Regression: An unknown armour header is taken, so text hidden in it passes as a public block.
/// Owner: domain
#[test]
fn a_header_gnupg_does_not_write_does_not_read() {
    let headed = |header: &str| {
        certificate().replacen("BLOCK-----\n", &format!("BLOCK-----\n{header}\n"), 1)
    };
    assert_eq!(read(&headed("Version: GnuPG v2")), Some(Armor::PublicKey));
    for header in ["Notes: x", "Comment:no space", "Comment: a\u{1b}[8mb"] {
        assert_eq!(read(&headed(header)), None, "{header:?}");
    }
}

/// Invariant: An armour header's value is handed back with the block's texts, so seed words written in a Comment are checked as a secret would be.
/// Regression: A Comment holding seed words passes unchecked inside a public block.
/// Owner: domain
#[test]
fn header_values_are_handed_back_to_be_checked_for_secrets() {
    let words = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let text = armor_with(Armor::PublicKey, &key().certificate(MADE), Some(words));
    let block = read_public(text.as_bytes()).unwrap();
    assert!(block.texts.iter().any(|t| t == words));
}

/// Invariant: The text a signature carries in its subpackets is handed back with the block's texts, whatever kind of subpacket holds it.
/// Regression: A kind of subpacket is let through without its text, so seed words written in a notation or an unknown subpacket pass unchecked inside a public block.
/// Owner: domain
#[test]
fn the_text_of_a_signatures_subpackets_is_handed_back() {
    const WORDS: &[u8] = b"legal winner thank year wave sausage";
    // A notation: flags (a text value), the two lengths, the name, the value.
    let mut notation = vec![0x80, 0, 0, 0, 0, 3, 0, WORDS.len() as u8];
    notation.extend_from_slice(b"a@b");
    notation.extend_from_slice(WORDS);
    let mut reason = vec![0];
    reason.extend_from_slice(WORDS);
    for (kind, data) in [
        (20, notation),
        (26, WORDS.to_vec()),
        (29, reason),
        (101, WORDS.to_vec()),
    ] {
        let mut body = vec![4, 0, 28, 10, 0, data.len() as u8 + 2];
        body.extend([data.len() as u8 + 1, kind]);
        body.extend_from_slice(&data);
        body.extend([0; 4]);
        body.extend([7; 114]);
        let read = read_public(&file(Armor::Signature, &packet(2, &body)));
        let texts = read.expect("a signature").texts;
        assert!(texts.iter().any(|t| t.as_bytes() == WORDS), "kind {kind}");
    }
}

/// Invariant: An armoured block with its CRC-24 missing or wrong is not taken for a public file.
/// Regression: A block with a missing or wrong checksum is called public though its bytes may not be what was written.
/// Owner: domain
#[test]
fn a_block_with_a_missing_or_wrong_checksum_is_not_public() {
    let text = certificate();
    let sum = text.lines().find(|l| l.starts_with('=')).unwrap();
    assert_eq!(read(&text.replace(&format!("{sum}\n"), "")), None);
    assert_eq!(read(&text.replace(sum, "=AAAA")), None);
}

/// Invariant: A block armoured as a private key does not read as public.
/// Regression: The armour line's kind is not checked, so a private key block is called public.
/// Owner: domain
#[test]
fn a_private_key_block_does_not_read() {
    let text = certificate().replace("PUBLIC KEY BLOCK", "PRIVATE KEY BLOCK");
    assert_eq!(read(&text), None);
}

/// Invariant: A secret key packet armoured inside a public key block does not read as public.
/// Regression: The armour line is trusted over the packets, so a secret key in a public block is copied as public.
/// Owner: domain
#[test]
fn a_secret_key_packet_inside_a_public_block_does_not_read() {
    assert_eq!(read_key(&key().secret_key(MADE)), None);
}

/// Invariant: A secret key or subkey packet whose tag is changed to a public one does not read, since its body does not end where a public key's does.
/// Regression: A packet is judged by its tag alone, so a secret key relabelled as public is copied as public.
/// Owner: domain
#[test]
fn a_secret_packet_relabelled_as_public_does_not_read() {
    let public = packets(&key().certificate(MADE));
    let secret = packets(&key().secret_key(MADE));
    // The primary key's packet, then the subkey's, each alone in an otherwise public block.
    for at in [0, 3] {
        let mut mixed = public.clone();
        mixed[at].1.clone_from(&secret[at].1);
        assert_eq!(read_key(&joined(&mixed)), None, "packet {at}");
    }
}

/// Invariant: A public key packet cut a byte short, or of another version, does not read.
/// Regression: A public key packet is taken by its tag without its fields being read.
/// Owner: domain
#[test]
fn a_public_key_cut_short_or_of_another_version_does_not_read() {
    let whole = packets(&key().certificate(MADE));
    let mut short = whole.clone();
    short[0].1.pop();
    assert_eq!(read_key(&joined(&short)), None);
    let mut version = whole;
    version[0].1[0] = 3;
    assert_eq!(read_key(&joined(&version)), None);
}

/// Invariant: A key block holding a packet that is no key, user ID or signature does not read as public.
/// Regression: A packet of another tag rides inside a public block unchecked.
/// Owner: domain
#[test]
fn a_user_attribute_does_not_read() {
    let mut out = key().certificate(MADE);
    out.extend(packet(17, b"hidden"));
    assert_eq!(read_key(&out), None);
}

/// Invariant: A user ID packet whose bytes are not text does not read.
/// Regression: A user ID is taken as bytes, so binary data hides in a public block.
/// Owner: domain
#[test]
fn a_user_id_is_text() {
    let mut whole = packets(&key().certificate(MADE));
    whole[1].1 = vec![0xFF, 0xFE, 0x80];
    assert_eq!(read_key(&joined(&whole)), None);
}

/// Invariant: A key block that does not start with a public key packet does not read.
/// Regression: A block of user IDs and signatures without its key reads as a public key.
/// Owner: domain
#[test]
fn a_key_block_starts_with_a_public_key() {
    let whole = packets(&key().certificate(MADE));
    assert_eq!(read_key(&joined(&whole[1..])), None);
}

/// Invariant: A signature packet with a byte more or a byte less does not read.
/// Regression: A signature packet is not read to its exact end, so bytes can hide after it.
/// Owner: domain
#[test]
fn a_signature_with_a_byte_more_or_less_does_not_read() {
    let sig = &packets(&key().sign(b"x", MADE + 60, Hash::Sha256))[0].1;
    let read = |body: &[u8]| read_public_armor(&file(Armor::Signature, &packet(2, body)));
    assert_eq!(read(&[&sig[..], &[0]].concat()), None);
    assert_eq!(read(&sig[..sig.len() - 1]), None);
}

/// Invariant: A public block with anything after its end line, a second block included, does not read.
/// Regression: A file with a note after a key is called public whatever the note says.
/// Owner: domain
#[test]
fn text_after_the_block_does_not_read() {
    assert_eq!(read(&format!("{}Thanks\n", &*certificate())), None);
}

/// Invariant: An armoured block with no packets in it does not read.
/// Regression: A block that holds nothing is called a public key.
/// Owner: domain
#[test]
fn a_block_with_no_packets_does_not_read() {
    assert_eq!(read_key(&[]), None);
}

/// Invariant: A block armoured as a signature that holds a public key does not read.
/// Regression: The armour kind is not matched with the packets inside it.
/// Owner: domain
#[test]
fn a_signature_block_holding_a_public_key_does_not_read() {
    let data = key().certificate(MADE);
    assert_eq!(read(&armor(Armor::Signature, &data)), None);
}
