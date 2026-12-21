//! What a read gives back: the checked read of a write a stick may have dropped, and a piece of a
//! file.

use faraday_fat::{Error, Volume};

use crate::{Lossy, blank, cluster, le16, le32, pattern, with_files};

/// The bytes of both FATs of a FAT32 volume.
fn fats(img: &[u8]) -> std::ops::Range<usize> {
    let start = le16(img, 14) * 512;
    start..start + le32(img, 36) as usize * usize::from(img[16]) * 512
}

/// `len` bytes written as `notes.txt` on a stick that drops the writes in the range `lost`
/// gives of it: the checked read, and the plain one, which the cache answers.
fn written_losing(
    len: usize,
    lost: impl Fn(&[u8]) -> std::ops::Range<usize>,
) -> (Result<Vec<u8>, Error>, Result<Vec<u8>, Error>) {
    let img = blank();
    let range = lost(&img);
    let mut v = Volume::open(Lossy::new(img, range)).unwrap();
    v.create("notes.txt", &pattern(len, 1)).unwrap();
    v.flush().unwrap();
    (
        v.read_checked("notes.txt", 1 << 20),
        v.read("notes.txt", 1 << 20),
    )
}

/// Invariant: The checked read of a file whose FAT writes the stick dropped is refused, for a file of one cluster as of several.
/// Regression: The checked read follows the chain in the FAT the write left in the cache, not on the medium, or checks the last entry only for a chain of several clusters.
/// Owner: domain
#[test]
fn a_checked_read_of_a_file_whose_fat_writes_were_dropped_is_refused() {
    for len in [5_000, 300] {
        let (checked, plain) = written_losing(len, fats);
        assert_eq!(plain.unwrap(), pattern(len, 1), "{len}: the cache has it");
        assert!(checked.is_err(), "{len}: {checked:?}");
    }
}

/// Invariant: The checked read of a file whose directory writes the stick dropped finds no file.
/// Regression: The checked read takes the file's entry from the directory the write left in the cache, not from the medium.
/// Owner: domain
#[test]
fn a_checked_read_of_a_file_whose_directory_writes_were_dropped_finds_none() {
    let (checked, plain) = written_losing(5_000, |img| {
        let (at, cb) = cluster(img, 2);
        at..at + cb
    });
    assert_eq!(plain.unwrap(), pattern(5_000, 1), "the cache has it");
    assert_eq!(checked, Err(Error::NotFound));
}

/// Invariant: A piece of a file is its bytes from where it is asked, across cluster ends, cut at the file's end, and none from past it.
/// Regression: The piece's place in its first cluster, or its last cluster, is worked out from the file's start, so the wrong bytes come back.
/// Owner: domain
#[test]
fn a_piece_of_a_file_is_its_bytes_from_where_it_is_asked() {
    let file = pattern(3_000, 4);
    let mut v = Volume::open(with_files(&[("piece.bin", &file)])).unwrap();
    for (from, len) in [(0, 10), (500, 30), (1_000, 1_100), (2_990, 50)] {
        let (size, got) = v.read_part("piece.bin", from as u64, len, 1 << 20).unwrap();
        assert_eq!(size, 3_000);
        assert_eq!(got, file[from..(from + len).min(3_000)], "{from}+{len}");
    }
    let (_, none) = v.read_part("piece.bin", 3_000, 10, 1 << 20).unwrap();
    assert!(none.is_empty());
}
