//! The word and page readers over damaged input (`docs/spec/07-tests.md` §7.4), as their fuzz
//! targets (`handwriting_crop`, `handwriting_page`) hand it over.
//!
//! The seeds are small on purpose: a case runs the networks, and a push runs one in sixteen.

use faraday_handwriting::{
    BEAM, Extra, INK_HEIGHT, clean_crop, log_softmax, read_crop, read_page_with, word_logits,
    word_scores_in,
};
use faraday_test_support::sweep;

const WORDS: [&str; 4] = ["abandon", "ability", "able", "zoo"];

/// A crop of `width` by `height` as the fuzz target reads it: both sizes as 16 bits, then the
/// grey pixels (strokes of a word-like mark, dark on light paper).
fn crop_seed(width: u16, height: u16) -> Vec<u8> {
    let mut seed = Vec::new();
    seed.extend_from_slice(&width.to_le_bytes());
    seed.extend_from_slice(&height.to_le_bytes());
    for y in 0..usize::from(height) {
        for x in 0..usize::from(width) {
            let mark = (2..usize::from(height) - 2).contains(&y) && x % 6 < 2;
            seed.push(if mark { 30 } else { 230 });
        }
    }
    seed
}

/// Invariant: No damaged copy of a crop makes the cleaning, the word reader or the networks panic or hang.
/// Regression: A size read from the crop indexes past its pixels, or a damaged crop makes a stage loop for ever.
/// Owner: domain
#[test]
fn hostile_handwriting_crop() {
    // The body is read as a crop and as an ink map of the head's width, as the fuzz target does:
    // one seed is a crop of the size its head gives, and one is an ink map three columns wide.
    let crop = crop_seed(12, 8);
    let mut ink_map = vec![3, 0, 0, 0];
    ink_map.extend((0..INK_HEIGHT * 3).map(|i| if i % 5 < 2 { 255 } else { 0 }));
    sweep("handwriting_crop", &[&crop[..], &ink_map[..]], |data| {
        let Some((head, body)) = data.split_first_chunk::<4>() else {
            return;
        };
        let width = usize::from(u16::from_le_bytes([head[0], head[1]]));
        let height = usize::from(u16::from_le_bytes([head[2], head[3]]));
        let Some(n) = width.checked_mul(height).filter(|&n| n <= body.len()) else {
            return;
        };
        let gray = &body[..n];
        let _ = clean_crop(width, height, gray);
        let _ = read_crop(width, height, gray, &WORDS);
        let Some(m) = width.checked_mul(INK_HEIGHT).filter(|&m| m <= body.len()) else {
            return;
        };
        if let Ok(mut logits) = word_logits(&body[..m], width) {
            log_softmax(&mut logits);
            let _ = word_scores_in(&logits, BEAM, &WORDS);
        }
    });
}

/// Invariant: No damaged copy of a page makes the detector, the word reader or the layout panic or hang.
/// Regression: A frame's size or a box found on it indexes past the pixels, or a damaged frame makes a stage loop for ever.
/// Owner: domain
#[test]
fn hostile_handwriting_page() {
    // Twelve by sixteen pixels of four bytes over and over: a frame is the body cycled to
    // its size, as the fuzz target makes it.
    const SEED: &[u8] = &[12, 16, 30, 230, 30, 90];
    sweep("handwriting_page", &[SEED], |data| {
        let Some((head, body)) = data.split_first_chunk::<2>() else {
            return;
        };
        if body.is_empty() {
            return;
        }
        let width = usize::from(head[0]) % 97;
        let height = usize::from(head[1]) % 97;
        let gray: Vec<u8> = body.iter().copied().cycle().take(width * height).collect();
        let extra = Extra {
            words: &WORDS,
            counts: &[4],
        };
        let _ = read_page_with(width, height, &gray, Some(extra));
    });
}
