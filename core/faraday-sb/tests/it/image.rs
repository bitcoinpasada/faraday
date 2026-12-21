//! Which images are read at all: where the section table, the sections and the certificate table
//! may lie. Each refused image here is the sbsign-signed one with a header field changed, so its
//! signature still reads and only the field can be why.

use faraday_sb::{Check, Error, pe};

use crate::{CERT, COFF, OPT, SBSIGN, SECTION, TINY, dir, put32, set_dir};

/// The signed tiny image with its section table at `table` holding `sections` (file offset,
/// size), padded to `len` bytes, its headers said to be `headers` long, its signature copied
/// after.
fn with_sections(table: usize, sections: &[(u32, u32)], headers: u32, len: usize) -> Vec<u8> {
    let (at, size) = dir(SBSIGN);
    let mut image = SBSIGN[..at].to_vec();
    image.resize(len, 0);
    image[COFF + 2..COFF + 4].copy_from_slice(&(sections.len() as u16).to_le_bytes());
    image[COFF + 16..COFF + 18].copy_from_slice(&((table - OPT) as u16).to_le_bytes());
    put32(&mut image, OPT + 60, headers);
    for (i, (from, n)) in sections.iter().enumerate() {
        put32(&mut image, table + i * 40 + 16, *n);
        put32(&mut image, table + i * 40 + 20, *from);
    }
    image.extend_from_slice(&SBSIGN[at..]);
    set_dir(&mut image, len, size);
    image
}

/// The image is not one, to Check, to the image hash and to signing.
fn refused(image: &[u8], what: &str) {
    assert_eq!(pe::image_hash(image), Err(Error::Image), "{what}");
    assert_eq!(pe::check(image, CERT), Err(Error::Image), "{what}");
    assert_eq!(pe::hash_as_signed(image), Err(Error::Image), "{what}");
}

/// Invariant: A signed image whose certificate table says it is shorter than its own 8-byte header is unreadable, and checking it does not stop the program.
/// Regression: The table's stated length is subtracted from its header unchecked and the check panics on a damaged file.
/// Owner: domain
#[test]
fn an_image_whose_signature_table_is_shorter_than_its_header_reads_as_unreadable() {
    let mut image = SBSIGN.to_vec();
    put32(&mut image, dir(SBSIGN).0, 7);
    assert_eq!(pe::check(&image, CERT), Ok(Check::Unreadable));
}

/// Invariant: An image whose certificate table is said to start inside its own headers is not hashed, checked or prepared for signing, and none of these stops the program.
/// Regression: Signing cuts the image at a table inside its headers and writes the directory entry past its end.
/// Owner: domain
#[test]
fn an_image_whose_signature_table_starts_inside_its_headers_is_refused() {
    // Before the directory entry itself, where the cut image has no room for it, and at the
    // headers' last byte.
    for at in [0x40, 0x1ff] {
        let mut image = TINY.to_vec();
        set_dir(&mut image, at, 16);
        refused(&image, &format!("a table at {at:#x}"));
    }
}

/// Invariant: An image whose certificate table is said to start near the end of the address space is refused by Check and the image hash without stopping the program.
/// Regression: The table's start plus its size wraps on a 32-bit build.
/// Owner: domain
#[test]
fn a_signature_table_said_to_start_near_the_end_of_the_address_space_is_refused() {
    let mut image = TINY.to_vec();
    set_dir(&mut image, 0xFFFF_FFF8, 0x10);
    refused(&image, "a table past the file");
}

/// Invariant: An image with a section said to start near the end of the address space is refused by Check and the image hash without stopping the program, on a 32-bit build too.
/// Regression: A section's start plus its size wraps, and the hash reads outside the file.
/// Owner: domain
#[test]
fn a_section_said_to_start_near_the_end_of_the_address_space_is_refused() {
    let mut image = SBSIGN.to_vec();
    put32(&mut image, SECTION + 16, 0x20);
    put32(&mut image, SECTION + 20, 0xFFFF_FFF0);
    refused(&image, "a section past the file");
}

/// Invariant: An image with a section that shares bytes with another, or starts inside the headers, is refused.
/// Regression: Bytes two sections list are hashed twice, so the image hash is not the one firmware works out.
/// Owner: domain
#[test]
fn an_image_whose_sections_share_bytes_is_refused() {
    // The same two sections side by side are an image, whose signature is then over another.
    let apart = with_sections(SECTION, &[(0x200, 0x100), (0x300, 0x100)], 0x200, 0x400);
    assert_eq!(pe::check(&apart, CERT), Ok(Check::Altered));
    for sections in [
        [(0x200, 0x100), (0x280, 0x100)],
        [(0x1ff, 0x100), (0x300, 0x100)],
    ] {
        let image = with_sections(SECTION, &sections, 0x200, 0x400);
        refused(&image, &format!("{sections:x?}"));
    }
}

/// Invariant: An image whose section table lies past its headers is refused by Check and the image hash.
/// Regression: The section table is read wherever its offset points.
/// Owner: domain
#[test]
fn an_image_whose_section_table_lies_past_its_headers_is_refused() {
    let held = with_sections(0x1000, &[(0x1200, 0x200)], 0x1200, 0x1400);
    assert_eq!(pe::check(&held, CERT), Ok(Check::Altered));
    let past = with_sections(0x1000, &[(0x1200, 0x200)], 0x200, 0x1400);
    refused(&past, "a section table past the headers");
}

/// Invariant: A signed copy's signature is moved onto the release's bytes only when the copy is the same program with one signature alone at its end, and the moved file is the signed copy.
/// Regression: A signature is moved onto another program, or from a copy with two signatures, bytes after the table or the table elsewhere.
/// Owner: domain
#[test]
fn a_signature_is_moved_onto_the_releases_bytes_only_when_it_is_alone_at_the_end() {
    use pe::Transplant::{Layout, Other, Release, Unsigned};
    let (at, size) = dir(SBSIGN);
    assert_eq!(pe::transplant(TINY, SBSIGN), Ok(SBSIGN.to_vec()));
    assert_eq!(pe::transplant(TINY, TINY), Err(Unsigned));
    assert_eq!(pe::transplant(b"not an image", SBSIGN), Err(Release));
    assert_eq!(pe::transplant(TINY, b"not an image"), Err(Other));
    // One byte of its code is another's.
    let mut other = SBSIGN.to_vec();
    other[0x200] ^= 1;
    assert_eq!(pe::transplant(TINY, &other), Err(Other));
    // Bytes after the table.
    let mut appended = SBSIGN.to_vec();
    appended.extend_from_slice(&[0u8; 16]);
    assert_eq!(pe::transplant(TINY, &appended), Err(Layout));
    // Two signatures in the table.
    let mut two = SBSIGN.to_vec();
    let (at2, size2) = dir(crate::OSSLSIGNCODE);
    two.extend_from_slice(&crate::OSSLSIGNCODE[at2..at2 + size2]);
    set_dir(&mut two, at, size + size2);
    assert_eq!(pe::transplant(TINY, &two), Err(Layout));
    // A table that does not end the file, its entry pointing short.
    let mut short = SBSIGN.to_vec();
    set_dir(&mut short, at, size - 8);
    assert_eq!(pe::transplant(TINY, &short), Err(Layout));
    // Bytes put between the program and its table.
    let mut moved = SBSIGN[..at].to_vec();
    moved.extend_from_slice(&[0u8; 8]);
    moved.extend_from_slice(&SBSIGN[at..]);
    set_dir(&mut moved, at + 8, size);
    assert_eq!(pe::transplant(TINY, &moved), Err(Other));
}
