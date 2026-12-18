//! A vault longer than a frame is read from a stick in pieces; any other
//! file that long is refused, and the frame keeps its limit.

use faraday_codec::vault_file::SIGNATURE;
use faraday_files::proto::{MAX_FRAME, PIECE, Response};
use faraday_files::{MAX_READ, read_part, read_whole};

use crate::oversized::Claimed;

/// Invariant: A piece of a vault read in pieces fits one frame of the disk process's pipe.
/// Regression: The piece is made larger, or the frame's limit smaller, so a long vault's piece is refused by the pipe.
/// Owner: domain
#[test]
fn a_piece_fits_a_frame_whose_limit_is_unchanged() {
    let piece = Response::Part {
        total: 1 << 28,
        bytes: vec![0; PIECE],
    }
    .encode();
    assert!(piece.len() as u32 <= MAX_FRAME);
}

/// Invariant: A file longer than a frame holds is read when it begins as a vault does, and refused otherwise, whole or in pieces.
/// Regression: The limit of a read is taken from the file's name, or is the frame's for every file, so a long vault cannot be read or any long file is.
/// Owner: domain
#[test]
fn only_a_file_that_begins_as_a_vault_is_read_past_a_frames_limit() {
    let mut head = SIGNATURE.to_vec();
    head.extend_from_slice(&[0, 0, 4, 0]);
    let mut stick = Claimed::default();
    stick
        .files
        .insert("savings".into(), (MAX_READ + 1, head.clone()));
    stick
        .files
        .insert("notes.kdbx".into(), (MAX_READ + 1, b"not a vault".to_vec()));
    assert_eq!(read_whole(&mut stick, "savings").unwrap(), head);
    assert!(read_part(&mut stick, "savings", 0, 4).is_ok());
    assert!(read_whole(&mut stick, "notes.kdbx").is_err());
    assert!(read_part(&mut stick, "notes.kdbx", 0, 4).is_err());
}
