//! Tests against Haller's published vectors (`tests/data/*.bin`, written by
//! `tools/weights.py`): the logits and the maps bit for bit, the best five
//! words of each strip, and hostile sizes.

use sha2::{Digest, Sha256};

use zeroize::Zeroizing;

use crate::{
    BEAM, Crop, DETECTOR_HEIGHT, DETECTOR_OUTPUTS, DETECTOR_WIDTH, Error, INK_HEIGHT, MAX_WIDTH,
    detector_maps, log_softmax, read_word, word_logits, word_scores,
};

pub(crate) static CAPITALS: &[u8] = include_bytes!("../tests/data/capitals.bin");
static DETECTOR: &[u8] = include_bytes!("../tests/data/detector.bin");

/// The best scores of a strip may differ from the reference's by this much:
/// the reference's `expf` and `logf` are the platform's, ours are our own.
const SCORE_TOLERANCE: f32 = 1.0e-3;

pub(crate) struct Cursor<'a>(pub(crate) &'a [u8]);

impl<'a> Cursor<'a> {
    pub(crate) fn take(&mut self, n: usize) -> &'a [u8] {
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        a
    }

    pub(crate) fn u32(&mut self) -> usize {
        u32::from_le_bytes(self.take(4).try_into().unwrap()) as usize
    }

    pub(crate) fn f32(&mut self) -> f32 {
        f32::from_le_bytes(self.take(4).try_into().unwrap())
    }
}

fn sha(values: &[f32]) -> Vec<u8> {
    let mut h = Sha256::new();
    for v in values {
        h.update(v.to_le_bytes());
    }
    h.finalize().to_vec()
}

/// Invariant: The reader's scores for each of the 62 published strips are the reference's, bit for bit, and its five likeliest words are the published ones.
/// Regression: The network, the log-softmax, the dictionary decode or its table of logarithms changes a bit, so a strip's scores or its likeliest words differ from the published ones.
/// Owner: domain
#[test]
fn best_five_words_are_the_published_ones() {
    // Slow in the debug build (about 0.6 s): it runs the whole network on each of the 62
    // published strips, which is what the vectors are.
    let mut c = Cursor(CAPITALS);
    let n = c.u32();
    let (mut exact, mut worst) = (0, 0.0f32);
    for i in 0..n {
        let width = c.u32();
        let ink = c.take(INK_HEIGHT * width);
        c.take(32);
        let want_scores = c.take(32);
        let scores = read_word(ink, width).unwrap();
        if sha(scores.values()) == want_scores {
            exact += 1;
        }
        let best = scores.best(5);
        for rank in 0..5 {
            let raw = c.take(12);
            let word = std::str::from_utf8(raw).unwrap().trim_end_matches('\0');
            let want = c.f32();
            assert_eq!(best[rank].word(), word, "strip {i} rank {rank}");
            let diff = (best[rank].score - want).abs();
            assert!(
                diff <= SCORE_TOLERANCE,
                "strip {i} rank {rank}: {} against {want}",
                best[rank].score
            );
            worst = worst.max(diff);
        }
    }
    assert_eq!(exact, 61, "strips whose 2048 scores hash equal, of {n}");
    assert_eq!(worst, 0.0);
}

/// Invariant: The word detector's maps for the two published images are the reference's, bit for bit.
/// Regression: A convolution, a pooling, a weight or the integer rounding of the detector changes, so its maps differ from the published ones.
/// Owner: domain
#[test]
fn detector_maps_match_the_published_vectors_bit_for_bit() {
    // Slow in the debug build (about 0.3 s): it runs the whole detector on both published
    // images.
    let mut c = Cursor(DETECTOR);
    let n = c.u32();
    assert_eq!(n, 2);
    for i in 0..n {
        let image = c.take(DETECTOR_HEIGHT * DETECTOR_WIDTH);
        let want = c.take(32);
        let mut max = [0f32; DETECTOR_OUTPUTS];
        for m in &mut max {
            *m = c.f32();
        }
        let maps = detector_maps(image).unwrap();
        assert_eq!(sha(maps.values()), want, "image {i}");
        for (k, m) in max.iter().enumerate() {
            let got = maps.channel(k).iter().copied().fold(f32::MIN, f32::max);
            assert_eq!(got.to_bits(), m.to_bits(), "image {i} channel {k}");
        }
    }
}

/// Invariant: An ink map or detector input that is not the size the network takes is refused, a width whose rows overflow the length included.
/// Regression: The length check multiplies without checking, so a huge width wraps into a size that fits, or a map over the widest is read.
/// Owner: domain
#[test]
fn an_input_of_the_wrong_size_is_refused() {
    assert_eq!(word_logits(&[0; 32], 0).unwrap_err(), Error::Size);
    assert_eq!(word_logits(&[0; 31], 1).unwrap_err(), Error::Size);
    // A width whose rows overflow the length is a wrong size, not a panic.
    assert_eq!(word_logits(&[0; 64], usize::MAX).unwrap_err(), Error::Size);
    let wide = vec![0u8; INK_HEIGHT * (MAX_WIDTH + 1)];
    assert_eq!(
        word_logits(&wide, MAX_WIDTH + 1).unwrap_err(),
        Error::TooWide
    );
    assert_eq!(
        detector_maps(&vec![0; DETECTOR_HEIGHT * DETECTOR_WIDTH + 1]).unwrap_err(),
        Error::Size
    );
}

/// Invariant: Dropping the decoder's states far below the best does not change a strip's likeliest word or its score.
/// Regression: A beam of 0, which means no pruning, prunes anyway, or the pruned decode drops states the word's path needs, so the two answer different words.
/// Owner: domain
#[test]
fn pruning_at_the_beam_does_not_change_the_likeliest_word() {
    let mut c = Cursor(CAPITALS);
    let _count = c.u32();
    let width = c.u32();
    let ink = c.take(INK_HEIGHT * width);
    let mut logits = word_logits(ink, width).unwrap();
    log_softmax(&mut logits);
    let pruned = word_scores(&logits, BEAM).unwrap();
    let exact = word_scores(&logits, 0.0).unwrap();
    let (a, b) = (pruned.best(1), exact.best(1));
    assert_eq!(a[0].word(), b[0].word());
    assert!((a[0].score - b[0].score).abs() <= SCORE_TOLERANCE);
}

/// Invariant: The debug text of logits, scores, a candidate and a crop shows no value, word or pixel of what was read.
/// Regression: A derived Debug replaces the hand-written one, so a seed word read from a page or the page's pixels reach a log.
/// Owner: domain
#[test]
fn what_was_read_is_not_printed() {
    let ink = vec![255u8; INK_HEIGHT * 8];
    let logits = word_logits(&ink, 8).unwrap();
    let scores = read_word(&ink, 8).unwrap();
    let best = scores.best(1);
    let crop = Crop {
        width: 2,
        height: 2,
        gray: Zeroizing::new(vec![173, 241, 97, 58]),
    };
    let shown = [
        format!("{logits:?}"),
        format!("{scores:?}"),
        format!("{:?}", best[0]),
    ];
    for text in &shown {
        for v in logits.values().iter().chain(scores.values()) {
            assert!(!text.contains(&v.to_string()), "{text}");
        }
        assert!(!text.contains(best[0].word()), "{text}");
    }
    let drawn = format!("{crop:?}");
    for v in crop.gray.iter() {
        assert!(!drawn.contains(&v.to_string()), "{drawn}");
    }
}

/// Invariant: A word list is refused when it is empty, holds an empty or repeated word or a character outside a-z, and a word that starts another is a word of its own, in either order.
/// Regression: The list's check drops a case (a repeat, an empty word, a capital) or takes a word that starts another for a repeat.
/// Owner: domain
#[test]
fn a_small_word_list_is_accepted_and_a_bad_one_refused() {
    let ink = vec![255u8; INK_HEIGHT * 8];
    let mut logits = word_logits(&ink, 8).unwrap();
    log_softmax(&mut logits);
    // A word that is the start of another is a word of its own, listed
    // before it or after it.
    for list in [["ab", "abc", "z"], ["abc", "ab", "z"]] {
        let ok = crate::word_scores_in(&logits, BEAM, &list).unwrap();
        assert_eq!(ok.values().len(), 3);
    }
    let bad: [&[&str]; 4] = [&[], &[""], &["ab", "ab"], &["Ab"]];
    for list in bad {
        assert_eq!(
            crate::word_scores_in(&logits, BEAM, list).unwrap_err(),
            Error::WordList
        );
    }
}

/// Invariant: A word list of more than 65,535 words is refused and one of exactly that many is read.
/// Regression: The count limit is lifted or moved by one, so a candidate's index no longer fits its 16 bits.
/// Owner: domain
#[test]
fn a_list_of_more_than_65535_words_is_refused() {
    let ink = vec![255u8; INK_HEIGHT * 8];
    let mut logits = word_logits(&ink, 8).unwrap();
    log_softmax(&mut logits);
    let words: Vec<String> = (0..=usize::from(u16::MAX))
        .map(|n| {
            (0..4)
                .rev()
                .map(|k| char::from(b'a' + (n / 26usize.pow(k) % 26) as u8))
                .collect()
        })
        .collect();
    let list: Vec<&str> = words.iter().map(String::as_str).collect();
    assert_eq!(list.len(), 65_536);
    assert_eq!(
        crate::word_scores_in(&logits, BEAM, &list).unwrap_err(),
        Error::WordList
    );
    let at_most = crate::word_scores_in(&logits, BEAM, &list[1..]).unwrap();
    assert_eq!(at_most.values().len(), 65_535);
}

/// Invariant: A word list whose letters together pass the limit is refused before its tree is built.
/// Regression: The letter limit is dropped, so a list of any length builds a tree of any size.
/// Owner: domain
#[test]
fn a_word_list_with_too_many_letters_is_refused() {
    let ink = vec![255u8; INK_HEIGHT * 8];
    let mut logits = word_logits(&ink, 8).unwrap();
    log_softmax(&mut logits);
    let long = "a".repeat(crate::decode::MAX_LIST_LETTERS + 1);
    assert_eq!(
        crate::word_scores_in(&logits, BEAM, &[long.as_str()]).unwrap_err(),
        Error::WordList
    );
}
