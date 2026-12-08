//! The parts of a KDBX body that only a file whose passphrase is known
//! reaches: gzip and the inner header, read from bytes made here.

use alloc::vec;
use alloc::vec::Vec;

use super::header::put_field;
use super::{Error, Unsupported, gzip, inner};

/// A gzip member of one stored block holding `data`.
fn member(data: &[u8], crc: [u8; 4], size: u32) -> Vec<u8> {
    let mut out = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 255];
    out.push(1);
    out.extend_from_slice(&(data.len() as u16).to_le_bytes());
    out.extend_from_slice(&(!(data.len() as u16)).to_le_bytes());
    out.extend_from_slice(data);
    out.extend_from_slice(&crc);
    out.extend_from_slice(&size.to_le_bytes());
    out
}

/// The CRC-32 of "hello".
const HELLO: [u8; 4] = [0x86, 0xA6, 0x10, 0x36];

/// Invariant: A gzip member of a KDBX body is inflated only when its checksum, its stated size and its framing are whole, and a stated size past the limit is refused before it is inflated.
/// Regression: The gzip reader trusted the member's stated size or skipped its checksum, so a damaged or oversized body was taken.
/// Owner: domain
#[test]
fn a_gzip_member_is_inflated_and_checked() {
    let good = member(b"hello", HELLO, 5);
    assert_eq!(
        &gzip::inflate(&good, 5, &mut |_| Ok(())).unwrap()[..],
        b"hello"
    );
    let bad_crc = member(b"hello", [0, 0, 0, 0], 5);
    assert_eq!(
        gzip::inflate(&bad_crc, 5, &mut |_| Ok(())).err(),
        Some(Error::Damaged)
    );
    let long = member(b"hello", HELLO, 6);
    assert_eq!(
        gzip::inflate(&long, 8, &mut |_| Ok(())).err(),
        Some(Error::Damaged)
    );
    let short = member(b"hello", HELLO, 4);
    assert_eq!(
        gzip::inflate(&short, 8, &mut |_| Ok(())).err(),
        Some(Error::Damaged)
    );
    // The size it states is over the limit: refused as soon as it is read.
    assert_eq!(
        gzip::inflate(&good, 4, &mut |_| Ok(())).err(),
        Some(Error::TooLarge)
    );
    let huge = member(b"hello", HELLO, u32::MAX);
    assert_eq!(
        gzip::inflate(&huge, 4 * 1024 * 1024, &mut |_| Ok(())).err(),
        Some(Error::TooLarge)
    );
    let mut more = good.clone();
    more.push(0);
    assert_eq!(
        gzip::inflate(&more, 8, &mut |_| Ok(())).err(),
        Some(Error::Damaged)
    );
    let mut not = good.clone();
    not[1] = 0x8C;
    assert_eq!(
        gzip::inflate(&not, 8, &mut |_| Ok(())).err(),
        Some(Error::Damaged)
    );
    for cut in 0..good.len() {
        assert!(
            gzip::inflate(&good[..cut], 8, &mut |_| Ok(())).is_err(),
            "cut at {cut}"
        );
    }
}

/// Invariant: A gzip member whose header carries a file name is inflated as one without it.
/// Regression: The reader took the name field for compressed data and refused a body saved with a name.
/// Owner: domain
#[test]
fn a_gzip_header_with_a_name_is_skipped() {
    let mut named = member(b"hello", HELLO, 5);
    named[3] = 8;
    named.splice(10..10, *b"name\0");
    assert_eq!(
        &gzip::inflate(&named, 5, &mut |_| Ok(())).unwrap()[..],
        b"hello"
    );
}

fn shared(bytes: Vec<u8>) -> super::Shared {
    super::Shared::new(zeroize::Zeroizing::new(bytes))
}

fn inner_header(fields: &[(u8, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (id, value) in fields {
        put_field(*id, value, &mut out);
    }
    out.extend_from_slice(b"<doc/>");
    out
}

const CHACHA20: [u8; 4] = [3, 0, 0, 0];

/// Invariant: A KDBX inner header is read field by field to its end field, giving the stream key, each attachment with its protected flag, and the place where the document begins.
/// Regression: The document was taken to begin at a fixed offset, or an attachment's flag byte was kept as its data.
/// Owner: domain
#[test]
fn an_inner_header_is_read_to_where_the_document_begins() {
    let body = inner_header(&[(1, &CHACHA20), (2, &[5; 64]), (3, &[1, 9, 9]), (0, &[])]);
    let read = inner::read_inner(&shared(body.clone())).unwrap();
    assert_eq!(&body[read.document_at..], b"<doc/>");
    assert_eq!(&read.key[..], &[5; 64][..]);
    assert_eq!(read.binaries.len(), 1);
    assert!(read.binaries[0].protected);
    assert_eq!(&read.binaries[0].data[..], &[9, 9]);
}

/// Invariant: A KDBX inner header is refused when its stream is not ChaCha20, naming Salsa20 or another stream, and when a field is unknown, the stream key is missing or empty, the end field is missing or the stream comes twice.
/// Regression: An inner stream other than ChaCha20 was decrypted as ChaCha20, or a repeated or missing field was read past.
/// Owner: domain
#[test]
fn an_inner_header_that_is_not_chacha20_is_refused_by_name() {
    let salsa = inner_header(&[(1, &[2, 0, 0, 0]), (2, &[5; 32]), (0, &[])]);
    assert_eq!(
        inner::read_inner(&shared(salsa.clone())).err(),
        Some(Error::Unsupported(Unsupported::Salsa20))
    );
    let none = inner_header(&[(1, &[0, 0, 0, 0]), (2, &[5; 32]), (0, &[])]);
    assert_eq!(
        inner::read_inner(&shared(none.clone())).err(),
        Some(Error::Unsupported(Unsupported::OtherInnerStream))
    );
    let unknown = inner_header(&[(1, &CHACHA20), (2, &[5; 32]), (9, &[1]), (0, &[])]);
    assert_eq!(
        inner::read_inner(&shared(unknown.clone())).err(),
        Some(Error::UnknownField(9))
    );
    let no_key = inner_header(&[(1, &CHACHA20), (0, &[])]);
    assert_eq!(
        inner::read_inner(&shared(no_key.clone())).err(),
        Some(Error::Damaged)
    );
    let empty_key = inner_header(&[(1, &CHACHA20), (2, &[]), (0, &[])]);
    assert_eq!(
        inner::read_inner(&shared(empty_key.clone())).err(),
        Some(Error::Damaged)
    );
    let no_end = inner_header(&[(1, &CHACHA20), (2, &[5; 32])]);
    assert_eq!(
        inner::read_inner(&shared(no_end.clone())).err(),
        Some(Error::Damaged)
    );
    let twice = inner_header(&[(1, &CHACHA20), (1, &CHACHA20), (2, &[5; 32]), (0, &[])]);
    assert_eq!(
        inner::read_inner(&shared(twice.clone())).err(),
        Some(Error::Damaged)
    );
}

/// `plain` encrypted under AES-256-CBC with a fixed key and IV, as a body
/// whose HMAC verified would hold it, and run through `unpad`.
fn unpadded(plain: &[u8]) -> Result<Vec<u8>, Error> {
    use aes::cipher::inout::InOutBuf;
    use aes::cipher::{BlockModeEncrypt, KeyIvInit};

    let (key, iv) = ([7u8; 32], [9u8; 16]);
    let mut body = plain.to_vec();
    let (blocks, tail) = InOutBuf::from(&mut body[..]).into_chunks();
    assert!(tail.is_empty(), "the test body is whole blocks");
    cbc::Encryptor::<aes::Aes256>::new_from_slices(&key, &iv)
        .unwrap()
        .encrypt_blocks_inout(blocks);
    let cipher = cbc::Decryptor::<aes::Aes256>::new_from_slices(&key, &iv).unwrap();
    let len = super::unpad(&mut body, cipher)?;
    body.truncate(len);
    Ok(body)
}

/// Two blocks ending in `tail`.
fn blocks_ending(tail: &[u8]) -> Vec<u8> {
    let mut body = vec![b'x'; 32 - tail.len()];
    body.extend_from_slice(tail);
    body
}

/// Invariant: The padding of an AES-CBC body is taken off only when every padding byte states the same count from 1 to 16, and a body that is empty or not whole blocks is damaged.
/// Regression: The padding count was read from the last byte alone, so a damaged body was cut to a wrong length.
/// Owner: domain
#[test]
fn aes_padding_is_taken_off_only_when_it_is_whole() {
    // One to sixteen bytes, each stating its own count.
    assert_eq!(unpadded(&blocks_ending(&[1])).unwrap().len(), 31);
    assert_eq!(unpadded(&blocks_ending(&[3, 3, 3])).unwrap().len(), 29);
    assert_eq!(unpadded(&blocks_ending(&[16; 16])).unwrap().len(), 16);
    // A whole block of padding and nothing before it.
    assert_eq!(unpadded(&[16; 16]).unwrap().len(), 0);
    // Padding of 0, over 16, bytes that do not match.
    for tail in [&[0u8][..], &[17], &[255], &[2, 2, 3], &[1, 2], &[3, 3]] {
        assert_eq!(
            unpadded(&blocks_ending(tail)).err(),
            Some(Error::Damaged),
            "{tail:?}"
        );
    }
    // Empty is no body: padding always adds a block.
    assert_eq!(unpadded(&[]).err(), Some(Error::Damaged));
    // Not a whole number of blocks.
    let mut body = [7u8; 31];
    let cipher = <cbc::Decryptor<aes::Aes256> as aes::cipher::KeyIvInit>::new_from_slices(
        &[7; 32], &[9; 16],
    )
    .unwrap();
    assert_eq!(super::unpad(&mut body, cipher).err(), Some(Error::Damaged));
    assert_eq!(super::strip_padding(&[1u8; 17]).err(), Some(Error::Damaged));
}

/// Invariant: The length worked out for a KDBX inner header before a seal is the length the seal writes, with no attachment, one or several.
/// Regression: The worked-out length left out an attachment's flag byte, so the seal's size check and the file it wrote disagreed.
/// Owner: domain
#[test]
fn the_inner_header_length_is_worked_out_as_it_is_written() {
    let binaries = [
        inner::Binary {
            protected: true,
            data: shared(vec![1, 2, 3]),
        },
        inner::Binary {
            protected: false,
            data: shared(vec![]),
        },
    ];
    for set in [&binaries[..0], &binaries[..1], &binaries[..]] {
        let mut out = Vec::new();
        let set = inner::Binaries::all(set);
        inner::write(&[5; 64], &set, &mut |piece| out.extend_from_slice(piece));
        assert_eq!(inner::written_len(&[5; 64], &set), out.len());
    }
}

/// Invariant: A gzip member's stated length is asked of the memory budget before anything is allocated for it, and a length past the limit never reaches the budget.
/// Regression: The output was allocated before the budget was asked, so a vault the budget refused still took its memory.
/// Owner: domain
#[test]
fn a_gzip_member_states_its_length_to_the_budget_before_anything_is_allocated() {
    let good = member(b"hello", HELLO, 5);
    let mut asked = Vec::new();
    let got = gzip::inflate(&good, 5, &mut |n| {
        asked.push(n);
        Err(7)
    });
    assert_eq!(got.err(), Some(Error::Memory(7)));
    assert_eq!(asked, [5]);
    // A length past the limit never reaches the budget.
    let huge = member(b"hello", HELLO, u32::MAX);
    let got = gzip::inflate(&huge, super::MAX_PLAIN, &mut |_| panic!("asked"));
    assert_eq!(got.err(), Some(Error::TooLarge));
}

/// Invariant: A KDBX body longer than the largest vault is refused by its stated length, and one exactly as long is taken.
/// Regression: The size check was off by one, or ran only after the body was read whole.
/// Owner: domain
#[test]
fn a_body_longer_than_the_largest_vault_is_refused_by_its_stated_length() {
    // The file itself would be about 151 MiB: the check takes the length.
    assert_eq!(
        super::stored_fits(super::MAX_STORED + 1),
        Err(Error::TooLarge)
    );
    assert_eq!(super::stored_fits(super::MAX_STORED), Ok(()));
}

/// Invariant: A KDBX inner header with more attachments than the limit is refused as too large, and one at the limit is read with every attachment.
/// Regression: Attachments past the limit were read into memory, or the limit refused a file holding exactly as many.
/// Owner: domain
#[test]
fn an_inner_header_with_more_attachments_than_the_limit_is_refused() {
    let mut fields = vec![(1u8, &CHACHA20[..]), (2, &[5; 64][..])];
    let one = [0u8];
    fields.extend(core::iter::repeat_n(
        (3u8, &one[..]),
        super::MAX_BINARIES + 1,
    ));
    fields.push((0, &[]));
    assert_eq!(
        inner::read_inner(&shared(inner_header(&fields))).err(),
        Some(Error::TooLarge)
    );
    fields.remove(2);
    assert_eq!(
        inner::read_inner(&shared(inner_header(&fields)))
            .unwrap()
            .binaries
            .len(),
        super::MAX_BINARIES
    );
}

/// Invariant: An opened vault's attachments keep alive only the inner header's bytes, never the decrypted document.
/// Regression: An attachment borrowed the whole decrypted body, so the document stayed in memory as long as the attachment did.
/// Owner: domain
#[test]
fn an_opened_file_keeps_no_copy_of_the_document_with_its_attachments() {
    let c = crate::tests::compute();
    let document = vec![b'x'; 40_000];
    let attached = vec![7u8; 100];
    let binaries = [inner::Binary {
        protected: false,
        data: shared(attached.clone()),
    }];
    let random: [u8; super::RANDOM_LEN] = core::array::from_fn(|i| i as u8);
    let contents = super::Contents {
        document: &document,
        binaries: inner::Binaries::all(&binaries),
        public_custom_data: None,
    };
    let cost = crate::Cost {
        memory_kib: 8 * 1024,
        passes: 1,
        lanes: 1,
    };
    let file = super::seal(&c, "pass", cost, &random, &contents, 65_536).unwrap();

    let opened = super::open(&c, &file, "pass").unwrap();
    assert_eq!(&opened.document[..document.len()], &document[..]);
    assert_eq!(&opened.binaries[0].data[..], &attached[..]);
    // What the attachment keeps alive is the inner header, not the document.
    let kept = opened.binaries[0].data.backing_len();
    assert!(
        kept < document.len() / 10,
        "the attachment keeps {kept} bytes alive"
    );
}

/// An inner header as a file writes it, with `end` as the end field's value.
fn body_with_end_field(end: &[u8], document: &[u8]) -> Vec<u8> {
    let field = |id: u8, value: &[u8], out: &mut Vec<u8>| {
        out.push(id);
        out.extend_from_slice(&(value.len() as u32).to_le_bytes());
        out.extend_from_slice(value);
    };
    let mut body = Vec::new();
    field(1, &3u32.to_le_bytes(), &mut body);
    field(2, &[9u8; 64], &mut body);
    field(3, &[0, 5, 6, 7], &mut body);
    field(0, end, &mut body);
    body.extend_from_slice(document);
    body
}

/// Invariant: A KDBX inner header whose end field holds bytes opens to the same document and attachments as one whose end field is empty, and keeps none of those bytes.
/// Regression: The reader refused bytes in the end field as damage, as it did for a vault KeeWeb saved (main 4678c4713)
/// Owner: domain
#[test]
fn an_end_field_with_bytes_opens_the_same_and_costs_no_more_to_hold() {
    let document = b"<KeePassFile/>";
    let read = |end: &[u8]| {
        let body = body_with_end_field(end, document);
        super::read_body(
            zeroize::Zeroizing::new(body),
            super::Compression::None,
            &mut |_| Ok(()),
            &mut |_, _| Ok(()),
        )
        .ok()
        .unwrap()
    };
    let (empty_doc, empty) = read(&[]);
    let (big_doc, big) = read(&vec![0xAB; 1 << 20]);
    assert_eq!(&empty_doc[..], &big_doc[..]);
    assert_eq!(&empty.binaries[0].data[..], &big.binaries[0].data[..]);
    assert_eq!(
        empty.binaries[0].data.backing_len(),
        big.binaries[0].data.backing_len()
    );
}

/// Invariant: A seal whose first key derivation differs from a second run is refused as a file that did not read back, and the next seal is whole.
/// Regression: A fault in the key derivation made a vault no passphrase opens, and it was written.
/// Owner: domain
/// A seal whose first key run comes out wrong is refused as a file that
/// did not read back, and a normal one opens.
#[test]
fn a_seal_whose_key_run_differs_from_a_second_run_is_refused() {
    let c = crate::tests::compute();
    let document = vec![b'x'; 4_000];
    let random: [u8; super::RANDOM_LEN] = core::array::from_fn(|i| i as u8);
    let contents = super::Contents {
        document: &document,
        binaries: inner::Binaries::all(&[]),
        public_custom_data: None,
    };
    let cost = crate::Cost {
        memory_kib: 8 * 1024,
        passes: 1,
        lanes: 1,
    };
    let sealed = || super::seal(&c, "pass", cost, &random, &contents, 8_192);
    let file = sealed().unwrap();
    assert!(super::open(&c, &file, "pass").is_ok());
    super::fault::arm();
    assert!(matches!(sealed(), Err(Error::ReadBack)));
    // The fault is spent: the next seal is whole again.
    assert!(sealed().is_ok());
}
