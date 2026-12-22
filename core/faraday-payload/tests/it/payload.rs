//! What the Starter's writer sees from a payload file, and what `--image`
//! sees from a developer's own image (`docs/STARTER.md` §1.1, §1.3,
//! §4.1). The `.xz` files in `vectors/` were made by the xz program;
//! `vectors/README.md` says how, and what `sha256sum` gives for each.

use std::io::{self, Cursor, Read, Seek, SeekFrom};

use faraday_payload::{
    ImageKind, ImageSum, PayloadError, PayloadFile, Sha256Sum, hash_image, write_image,
    write_payload,
};

const FIXTURE_XZ: &[u8] = include_bytes!("../vectors/fixture.img.xz");
const FIXTURE_XZ_SHA256: &str = "d7e055e6f9f0d8a3c019d1e6b272b793dd607c3929a2a8f922cee3a5eae71c4f";
const FIXTURE_SHA256: &str = "c3a69d3c8e5599d5dc08dc6780f76b30a8e4d53082a85d40c6cd2effd28dfb0c";
const FIXTURE_SIZE: u64 = 39936;

const ZEROS_XZ: &[u8] = include_bytes!("../vectors/zeros.img.xz");
const ZEROS_XZ_SHA256: &str = "236e07f110fe513771bfb64dc3670d1051209787b11ca55f60167cd0df9a64ee";
const ZEROS_SHA256: &str = "bb9f8df61474d25e71fa00722318cd387396ca1736605e1248821cc0de3d3af8";
const ZEROS_SIZE: u64 = 4 * 1024 * 1024;

/// The image inside `fixture.img.xz`, made as `vectors/README.md` makes it.
fn fixture_image() -> Vec<u8> {
    let mut out = String::new();
    for i in 0u64..1024 {
        let mixed = (i * 2_654_435_761) % (1 << 32);
        out.push_str(&format!("{i:05} {mixed:08x} faraday payload fixture\n"));
    }
    out.into_bytes()
}

fn sum(hex: &str) -> Sha256Sum {
    Sha256Sum::from_hex(hex).unwrap()
}

/// A payload file's entry, as the list names it: a stick image's carries
/// its boot partition's sum, any other none.
fn entry(name: &str, xz_sum: &str, inner: &str, inner_sum: &str, size: u64) -> PayloadFile {
    PayloadFile {
        name: name.to_owned(),
        sha256: sum(xz_sum),
        inner_name: inner.to_owned(),
        inner_sha256: sum(inner_sum),
        inner_size: size,
        build_id: "6.6.84-faraday-0.2.0".to_owned(),
        boot_sha256: name
            .starts_with("faraday-stick-")
            .then(|| sum(FIXTURE_SHA256)),
    }
}

fn fixture_entry() -> PayloadFile {
    entry(
        "fixture.img.xz",
        FIXTURE_XZ_SHA256,
        "fixture.img",
        FIXTURE_SHA256,
        FIXTURE_SIZE,
    )
}

/// The outcome of a write, what the writer received and the last
/// progress report.
type Written = (Result<(), PayloadError>, Vec<u8>, Option<(u64, u64)>);

/// Writes a payload into a Vec.
fn write(xz: &[u8], entry: &PayloadFile) -> Written {
    let mut out = Vec::new();
    let mut last = None;
    let r = write_payload(Cursor::new(xz), entry, &mut out, |done, total| {
        last = Some((done, total));
    });
    (r, out, last)
}

/// Invariant: A payload file made by xz is written as exactly the image inside it, in pieces, with progress up to the whole size.
/// Regression: A piece after the first is dropped or written twice, or progress counts what was read and not what was written.
/// Owner: domain
#[test]
fn an_image_larger_than_one_write_decodes_whole() {
    let entry = entry(
        "zeros.img.xz",
        ZEROS_XZ_SHA256,
        "zeros.img",
        ZEROS_SHA256,
        ZEROS_SIZE,
    );
    let mut reports = Vec::new();
    let mut out = Vec::new();
    write_payload(Cursor::new(ZEROS_XZ), &entry, &mut out, |done, total| {
        reports.push((done, total));
    })
    .unwrap();
    assert_eq!(out.len() as u64, ZEROS_SIZE);
    assert!(out.iter().all(|&b| b == 0));
    assert!(reports.len() > 1, "progress was reported once: {reports:?}");
    assert!(reports.is_sorted(), "{reports:?}");
    assert_eq!(reports.last(), Some(&(ZEROS_SIZE, ZEROS_SIZE)));
}

/// Invariant: A payload file whose SHA-256 is not the list's is refused before a byte is written.
/// Regression: The file is hashed as it is written, so a bad download is on the stick before it is refused.
/// Owner: domain
#[test]
fn a_payload_whose_xz_sum_does_not_match_is_refused_before_anything_is_written() {
    // One byte of the .xz changed: the list's sum no longer matches.
    let mut damaged = FIXTURE_XZ.to_vec();
    damaged[FIXTURE_XZ.len() / 2] ^= 0x01;
    let (r, out, last) = write(&damaged, &fixture_entry());
    assert!(matches!(r, Err(PayloadError::PayloadSum { .. })), "{r:?}");
    assert!(out.is_empty(), "the writer received {} bytes", out.len());
    assert_eq!(last, None);
}

/// Invariant: An image whose bytes, or whose size, are not the list's is a failure, and nothing past the listed size is written.
/// Regression: The size or the sum of what was written is not compared, so a longer image runs over what comes after it.
/// Owner: domain
#[test]
fn decompressed_bytes_that_do_not_match_the_list_are_a_failure() {
    // Another SHA-256 for what is inside.
    let mut entry = fixture_entry();
    entry.inner_sha256 = sum(ZEROS_SHA256);
    let (r, _, _) = write(FIXTURE_XZ, &entry);
    assert!(matches!(r, Err(PayloadError::Sum { .. })), "{r:?}");

    // A size larger than what is inside.
    let mut entry = fixture_entry();
    entry.inner_size = FIXTURE_SIZE + 1;
    let (r, _, _) = write(FIXTURE_XZ, &entry);
    assert!(
        matches!(r, Err(PayloadError::Shorter { expected, actual }) if expected == FIXTURE_SIZE + 1 && actual == FIXTURE_SIZE),
        "{r:?}"
    );

    // A size smaller than what is inside: nothing past it is written.
    let mut entry = fixture_entry();
    entry.inner_size = 1000;
    let (r, out, _) = write(FIXTURE_XZ, &entry);
    assert!(
        matches!(r, Err(PayloadError::Longer { expected: 1000 })),
        "{r:?}"
    );
    assert!(out.len() <= 1000, "the writer received {} bytes", out.len());
}

/// Invariant: An `.xz` that ends early, or has anything but another stream after it, is refused as damaged.
/// Regression: The end of the file is taken for the end of the image, so a download cut short is hashed and offered as whole.
/// Owner: domain
#[test]
fn an_xz_cut_short_or_with_bytes_after_it_is_refused() {
    let mut trailing = FIXTURE_XZ.to_vec();
    trailing.extend_from_slice(b"not xz");
    let half = FIXTURE_XZ.len() / 2;
    let last = FIXTURE_XZ.len() - 1;
    for xz in [&[], &FIXTURE_XZ[..half], &FIXTURE_XZ[..last], &trailing] {
        let r = hash_image(xz, ImageKind::Xz);
        assert!(
            matches!(r, Err(PayloadError::Damaged(_))),
            "{} bytes: {r:?}",
            xz.len()
        );
    }
}

/// A file that reads differently once it was read to its end and rewound.
struct Swapped {
    first: Cursor<Vec<u8>>,
    then: Vec<u8>,
}

impl Read for Swapped {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.first.read(buf)
    }
}

impl Seek for Swapped {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        if to == SeekFrom::Start(0) {
            self.first = Cursor::new(self.then.clone());
        }
        self.first.seek(to)
    }
}

/// Invariant: A payload file that reads differently after it was checked is a failure, even where the image inside is the same.
/// Regression: Only the image is compared after the write, so a file swapped between the check and the write is not told.
/// Owner: domain
#[test]
fn a_payload_changed_after_it_was_checked_is_a_failure() {
    // Four zero bytes after a stream are its padding: the same image.
    let mut then = FIXTURE_XZ.to_vec();
    then.extend_from_slice(&[0; 4]);
    let file = Swapped {
        first: Cursor::new(FIXTURE_XZ.to_vec()),
        then,
    };
    let r = write_payload(file, &fixture_entry(), &mut Vec::new(), |_, _| {});
    assert!(matches!(r, Err(PayloadError::PayloadChanged)), "{r:?}");
}

/// Invariant: A developer's image, plain or `.xz`, is confirmed by the SHA-256 and size of the image itself and written as those bytes.
/// Regression: The Confirm page shows the sum of the `.xz`, or the compressed bytes are written.
/// Owner: domain
#[test]
fn a_developers_image_has_the_sum_sha256sum_gives_plain_or_xz() {
    let image = fixture_image();
    let expected = ImageSum {
        sha256: sum(FIXTURE_SHA256),
        size: FIXTURE_SIZE,
    };
    assert_eq!(hash_image(&image[..], ImageKind::Plain).unwrap(), expected);
    assert_eq!(hash_image(FIXTURE_XZ, ImageKind::Xz).unwrap(), expected);

    for (src, kind) in [(&image[..], ImageKind::Plain), (FIXTURE_XZ, ImageKind::Xz)] {
        let mut out = Vec::new();
        let mut last = None;
        write_image(src, kind, &expected, &mut out, |d, t| last = Some((d, t))).unwrap();
        assert_eq!(out, image, "{kind:?}");
        assert_eq!(last, Some((FIXTURE_SIZE, FIXTURE_SIZE)), "{kind:?}");
    }
}

/// Invariant: A developer's image that changed after the person confirmed its sum is a failure.
/// Regression: The image written is not compared with the sum confirmed, since no list names it.
/// Owner: domain
#[test]
fn a_developers_image_that_changed_after_it_was_confirmed_is_a_failure() {
    let confirmed = hash_image(&fixture_image()[..], ImageKind::Plain).unwrap();
    let mut changed = fixture_image();
    changed[0] = b'9';
    let r = write_image(
        &changed[..],
        ImageKind::Plain,
        &confirmed,
        &mut Vec::new(),
        |_, _| {},
    );
    assert!(matches!(r, Err(PayloadError::Sum { .. })), "{r:?}");
}
