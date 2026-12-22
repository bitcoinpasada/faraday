//! What a packet's or a subpacket's length may be in a file Faraday reads (RFC 9580 §4.2 packet
//! lengths, §5.2.3.7 subpacket lengths): the forms that are read, and the lengths that are refused
//! because they run past the data, are cut short or are not allowed there.

use faraday_pgp::{Armor, read_public, signature_time};

use crate::common::{MADE, file, key, packet, packets};

/// The length of the user ID that a block of a public key and one packet with `header` and `n`
/// bytes of text reads as, when it reads.
fn user_id(header: &[u8], n: usize) -> Option<usize> {
    let mut data = packet(6, &packets(&key().certificate(MADE))[0].1);
    data.extend_from_slice(header);
    data.extend(vec![b'u'; n]);
    let read = read_public(&file(Armor::PublicKey, &data))?;
    assert_eq!(read.tags, vec![6, 13]);
    Some(read.texts[0].len())
}

/// Invariant: A packet's new-format length is read in its one, two and five octet forms, to the edge of each.
/// Regression: The two-octet form is worked out from the wrong base, so a length past 191 is off.
/// Owner: domain
#[test]
fn a_new_format_length_is_read_in_the_one_two_and_five_octet_forms() {
    assert_eq!(user_id(&[0xCD, 191], 191), Some(191));
    assert_eq!(user_id(&[0xCD, 192, 0], 192), Some(192));
    assert_eq!(user_id(&[0xCD, 223, 255], 8383), Some(8383));
    assert_eq!(user_id(&[0xCD, 255, 0, 0, 1, 2], 258), Some(258));
}

/// Invariant: A key block with a packet whose new-format length is partial, runs past the data or is cut short does not read.
/// Regression: A partial length is read as a whole one, so another packet hides inside the pieces.
/// Owner: domain
#[test]
fn a_new_format_length_that_is_partial_or_cut_short_is_refused() {
    // 224 to 254 are partial lengths: no key block has one. Read by the two-octet rule, 224 and a
    // `u` (0x75) would be a length of 8501, which the data holds.
    assert_eq!(user_id(&[0xCD, 224], 8502), None);
    // The body runs past the data, by one byte and by all four octets hold.
    assert_eq!(user_id(&[0xCD, 10], 9), None);
    assert_eq!(user_id(&[0xCD, 255, 0xFF, 0xFF, 0xFF, 0xFF], 5), None);
    // The length itself does.
    assert_eq!(user_id(&[0xCD], 0), None);
    assert_eq!(user_id(&[0xCD, 192], 0), None);
    assert_eq!(user_id(&[0xCD, 255, 0, 0, 0], 0), None);
}

/// Invariant: A packet with an old-format header, which other tools write, is read with its length in one, two or four octets.
/// Regression: The octets of an old-format length are read low byte first.
/// Owner: domain
#[test]
fn an_old_format_length_is_read_in_the_one_two_and_four_octet_forms() {
    // Tag 13 in the old format: 0x80 | 13 << 2, plus the length type.
    assert_eq!(user_id(&[0xB4, 255], 255), Some(255));
    assert_eq!(user_id(&[0xB5, 1, 0x2C], 300), Some(300));
    assert_eq!(user_id(&[0xB6, 0, 0, 1, 2], 258), Some(258));
}

/// Invariant: A key block with a packet whose old-format length is indeterminate or cut short, or with a header that is none, does not read.
/// Regression: A packet with no length given is read to the end of the data, so another packet hides inside it.
/// Owner: domain
#[test]
fn an_old_format_length_that_is_indeterminate_or_cut_short_is_refused() {
    assert_eq!(user_id(&[0xB7], 5), None);
    assert_eq!(user_id(&[0xB4], 0), None);
    assert_eq!(user_id(&[0xB5, 0], 0), None);
    assert_eq!(user_id(&[0xB6, 0, 0, 0], 0), None);
    // A header without its top bit is no packet.
    assert_eq!(user_id(&[0x4D, 5], 5), None);
}

/// The lengths of the texts a signature with these areas holds, when it reads (Ed448, 114 bytes).
fn texts(hashed: &[u8], unhashed: &[u8]) -> Option<Vec<usize>> {
    let mut body = vec![4, 0, 28, 10];
    for area in [hashed, unhashed] {
        body.extend_from_slice(&(area.len() as u16).to_be_bytes());
        body.extend_from_slice(area);
    }
    body.extend_from_slice(&[0, 0]);
    body.extend_from_slice(&[7; 114]);
    let read = read_public(&file(Armor::Signature, &packet(2, &body)))?;
    Some(read.texts.iter().map(|t| t.len()).collect())
}

/// A policy URI subpacket (type 26) of `n` bytes of text, its length octets given.
fn policy(length: &[u8], n: usize) -> Vec<u8> {
    [length, &[26], &vec![b'u'; n]].concat()
}

/// Invariant: A subpacket's length is read in its one, two and five octet forms in both areas of a signature, and every first octet from 192 to 254 is of the two-octet form.
/// Regression: A subpacket's length is read by the packets' rule, which takes 224 and above for partial lengths.
/// Owner: domain
#[test]
fn a_subpacket_length_is_read_in_the_one_two_and_five_octet_forms() {
    assert_eq!(texts(&policy(&[191], 190), &[]), Some(vec![190]));
    assert_eq!(texts(&policy(&[192, 0], 191), &[]), Some(vec![191]));
    assert_eq!(texts(&policy(&[224, 0], 8383), &[]), Some(vec![8383]));
    assert_eq!(texts(&policy(&[254, 36], 16099), &[]), Some(vec![16099]));
    let five = policy(&[255, 0, 0, 1, 2], 257);
    assert_eq!(texts(&policy(&[3], 2), &five), Some(vec![2, 257]));
}

/// Invariant: A signature with a subpacket that runs past its area, has no type or has its length cut short does not read, whichever area it is in.
/// Regression: A subpacket that does not fit ends the reading of its area in silence, so what follows it is never checked.
/// Owner: domain
#[test]
fn a_subpacket_length_that_runs_past_its_area_or_is_cut_short_is_refused() {
    for tail in [
        &[0][..],
        &policy(&[10], 8),
        &policy(&[255, 0xFF, 0xFF, 0xFF, 0xFF], 5),
        &[192],
        &[255, 0, 0, 0],
    ] {
        assert_eq!(texts(tail, &[]), None, "{tail:?}");
        assert_eq!(texts(&policy(&[3], 2), tail), None, "unhashed {tail:?}");
    }
}

/// A signature packet with `header`, made at [`MADE`].
fn signature_packet(header: &[u8]) -> Vec<u8> {
    let body = [4, 0x13, 22, 10, 0, 6, 5, 2];
    [header, &body, &MADE.to_be_bytes()].concat()
}

/// Invariant: The time of a certificate's first signature is read past the packets before it, and a packet cut short gives none.
/// Regression: The packet before the signature is skipped by the wrong length, so the key's page shows another time or none.
/// Owner: domain
#[test]
fn the_time_of_the_first_signature_is_read_past_the_packets_before_it() {
    let mut long = packet(13, &[b'u'; 192]);
    long.extend(signature_packet(&[0xC2, 12]));
    assert_eq!(signature_time(&long), Some(MADE));
    assert_eq!(signature_time(&signature_packet(&[0xC2, 13])), None);
    assert_eq!(signature_time(&[0xCD, 192, 0]), None);
}
