//! What a PNG file holds beside its drawing: text a picture viewer does not show.

use faraday_codec::png::{beside_the_drawing, grey_png};

/// Invariant: A picture as Faraday writes it holds nothing beside its drawing; a remark's data and bytes after the end chunk are each given, and a chunk cut short is given as it stands.
/// Regression: A text in a picture's file was read by no check, as the picture does not show it.
/// Owner: domain
#[test]
fn a_remark_and_bytes_after_the_end_are_beside_the_drawing() {
    let plain = grey_png(3, 2, &[0; 6]);
    assert!(beside_the_drawing(&plain).is_empty());
    assert!(beside_the_drawing(b"no picture").is_empty());

    let (body, end) = plain.split_at(plain.len() - 12);
    let mut told = body.to_vec();
    told.extend_from_slice(&5u32.to_be_bytes());
    told.extend_from_slice(b"tEXta\0one");
    let cut = told.clone();
    told.extend_from_slice(&[0; 4]);
    told.extend_from_slice(end);
    told.extend_from_slice(b"two");
    assert_eq!(beside_the_drawing(&told), [&b"a\0one"[..], b"two"]);
    // With no sum after its data the chunk is not whole: it and its head are given.
    assert_eq!(beside_the_drawing(&cut), [&b"\0\0\0\x05tEXta\0one"[..]]);
}
