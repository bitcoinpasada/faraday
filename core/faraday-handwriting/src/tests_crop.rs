//! Tests of the image clean-up, of reading a crop, and of the word lists:
//! synthetic crops (a dark word-like mark on light paper), hostile sizes, and
//! the published strips run through the crop path.

use crate::tests::{CAPITALS, Cursor};
use crate::{BEAM, Cleaned, Error, INK_HEIGHT, MAX_INK_WIDTH, Reading};
use crate::{bip39_words, clean_crop, log_softmax, read_crop, unread_ink};
use crate::{word_logits, word_scores_in};

// --- Scores name the words of their own list -------------------------------

/// Invariant: A candidate is named from the word list its scores were made from, not from the English list.
/// Regression: `Scores::best` takes its words from the BIP-39 list, so a read against another list names the wrong word.
/// Owner: domain
#[test]
fn best_names_words_of_the_list_the_scores_were_made_from() {
    let ink = vec![255u8; INK_HEIGHT * 40];
    let mut logits = word_logits(&ink, 40).unwrap();
    log_softmax(&mut logits);
    let list = ["ab", "abc", "z"];
    let small = word_scores_in(&logits, BEAM, &list).unwrap();
    let best = small.best(10);
    assert_eq!(best.len(), 3);
    for c in best.iter() {
        assert_eq!(c.word(), list[usize::from(c.index)]);
    }
}

// --- Image clean-up ---------------------------------------------------------

type Box4 = (usize, usize, usize, usize);

/// A grey crop filled with `paper`.
fn paper(width: usize, height: usize, paper: u8) -> Vec<u8> {
    vec![paper; width * height]
}

/// A word-like mark in `x0..x1` by `y0..y1`: upright strokes and bars, drawn
/// in `dark`.
fn mark(crop: &mut [u8], width: usize, area: Box4, dark: u8) {
    mark_scaled(crop, width, area, dark, 1);
}

/// The same mark with strokes `s` times as thick and as far apart.
fn mark_scaled(crop: &mut [u8], width: usize, (x0, y0, x1, y1): Box4, dark: u8, s: usize) {
    let mid = (y0 + y1) / 2;
    for y in y0..y1 {
        for x in x0..x1 {
            let stroke = (x - x0) % (12 * s) < 3 * s;
            let bar = (mid..mid + 2 * s).contains(&y) && (x - x0) % (24 * s) < 14 * s;
            if stroke || bar {
                crop[y * width + x] = dark;
            }
        }
    }
}

fn find(width: usize, height: usize, crop: &[u8]) -> Cleaned {
    clean_crop(width, height, crop).unwrap().unwrap()
}

fn assert_encloses(c: &Cleaned, (x0, y0, x1, y1): Box4) {
    let (l, t, r, b) = c.bounds();
    assert!(l <= x0 && t <= y0 && r >= x1 && b >= y1, "{:?}", c.bounds());
    // Not far wider than the word: the margins are a fifth of its height.
    assert!(l + 40 >= x0 && r <= x1 + 40, "{:?}", c.bounds());
}

/// The box holds the word and reaches at most a third of the word's height
/// beyond it on any side (the reduction of a big crop moves edges by a few
/// blocks), so a box of the whole crop fails.
fn assert_tight(c: &Cleaned, (x0, y0, x1, y1): Box4) {
    let (l, t, r, b) = c.bounds();
    let slack = (y1 - y0) / 3;
    assert!(l <= x0 && t <= y0 && r >= x1 && b >= y1, "{:?}", c.bounds());
    assert!(
        l + slack >= x0 && t + slack >= y0 && r <= x1 + slack && b <= y1 + slack,
        "{:?}",
        c.bounds()
    );
}

/// Invariant: A dark word on light paper is found, its box in the crop encloses it, and its ink map keeps the ink and a blank margin.
/// Regression: The ink is taken the wrong way round, the box is cut inside the word, or the margin of the map is filled.
/// Owner: domain
#[test]
fn a_dark_mark_on_light_paper_is_found_and_scaled() {
    let (w, h) = (300, 80);
    let word = (60, 20, 240, 60);
    let mut crop = paper(w, h, 230);
    mark(&mut crop, w, word, 30);
    let c = find(w, h, &crop);
    assert_encloses(&c, word);
    assert!(c.ink().iter().any(|&v| v > 200));
    for y in 0..INK_HEIGHT {
        assert_eq!(c.ink()[y * c.width()], 0, "the margin stays paper");
    }
}

/// Invariant: The ink map of a word is at least 8 and at most 256 columns wide, however wide or narrow the word is.
/// Regression: A bound of the width clamp is dropped, so a narrow strip or a very wide word reaches the network at a width it was not made for.
/// Owner: domain
#[test]
fn a_word_of_any_shape_gets_an_ink_map_of_8_to_256_columns() {
    // Eight times as wide as it is high and more: the widest map.
    let (w, h) = (400, 40);
    let mut crop = paper(w, h, 230);
    mark(&mut crop, w, (20, 10, 380, 30), 30);
    assert_eq!(find(w, h, &crop).width(), MAX_INK_WIDTH);
    // A crop narrower than a quarter of its height: the narrowest.
    let (w, h) = (6, 60);
    let mut crop = paper(w, h, 230);
    mark(&mut crop, w, (1, 4, 4, 56), 30);
    assert_eq!(find(w, h, &crop).width(), 8);
}

/// Invariant: A word on paper that is lighter on one side than the other is still found.
/// Regression: The paper's brightness is taken as one value for the crop instead of the local mean, so the dark side hides the mark.
/// Owner: domain
#[test]
fn uneven_light_does_not_hide_the_mark() {
    let (w, h) = (300, 80);
    let word = (60, 20, 240, 60);
    let mut crop = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            crop[y * w + x] = (250 - x * 140 / w) as u8;
        }
    }
    mark(&mut crop, w, word, 40);
    assert_encloses(&find(w, h, &crop), word);
}

/// Invariant: A ruled line under a word is taken out of the ink map and the word's box stops above it.
/// Regression: The long horizontal runs are no longer taken off the ink, so the line joins the word and fills a row of its map.
/// Owner: domain
#[test]
fn a_ruled_line_is_left_out_of_the_word() {
    let (w, h) = (300, 100);
    let word = (60, 20, 240, 60);
    let mut crop = paper(w, h, 235);
    mark(&mut crop, w, word, 30);
    for y in 80..82 {
        for x in 0..w {
            crop[y * w + x] = 120;
        }
    }
    let c = find(w, h, &crop);
    assert_encloses(&c, word);
    let (_, _, _, bottom) = c.bounds();
    assert!(bottom < 80, "the box reaches the line: {:?}", c.bounds());
    for row in c.ink().chunks(c.width()) {
        assert!(row.iter().filter(|&&v| v > 100).count() < c.width() * 9 / 10);
    }
}

/// Invariant: A word that runs to the crop's edge is read from the edge, its box clamped to the crop.
/// Regression: A margin is subtracted from a box at the crop's edge without saturating, so the box starts outside the crop or the read panics.
/// Owner: domain
#[test]
fn a_mark_cut_by_the_edge_is_read_from_the_edge() {
    let (w, h) = (200, 70);
    let mut crop = paper(w, h, 225);
    mark(&mut crop, w, (0, 0, 120, 40), 25);
    let c = find(w, h, &crop);
    let (l, t, r, _) = c.bounds();
    assert_eq!((l, t), (0, 0));
    assert!(r >= 120);
}

/// Invariant: A crop taller than the working height is reduced for the work and the word's box is still in the crop's own pixels.
/// Regression: The box is returned in the reduced pixels, or the reduction factor is applied to one side only.
/// Owner: domain
#[test]
fn a_tall_crop_is_reduced_and_its_box_is_in_crop_coordinates() {
    let (w, h) = (900, 400);
    let word = (200, 100, 700, 300);
    let mut crop = paper(w, h, 220);
    mark(&mut crop, w, word, 20);
    let c = find(w, h, &crop);
    assert_tight(&c, word);
}

/// Invariant: A crop whose bytes are not its width times its height is refused, a product that overflows included.
/// Regression: The size check multiplies without checking, so an overflowing size wraps into one that fits.
/// Owner: domain
#[test]
fn a_crop_of_another_size_than_given_is_refused() {
    assert_eq!(clean_crop(3, 3, &[0; 8]).unwrap_err(), Error::Size);
    // A size whose product overflows is a wrong size, not a panic.
    assert_eq!(clean_crop(usize::MAX, 2, &[0; 8]).unwrap_err(), Error::Size);
    assert_eq!(unread_ink(3, 3, &[]).unwrap_err(), Error::Size);
}

/// Invariant: A crop with no ink worth reading has no word and no unread ink.
/// Regression: The threshold on the darkest strokes is dropped, so paper's noise is read as a word.
/// Owner: domain
#[test]
fn a_crop_with_no_ink_holds_no_word() {
    let blank = paper(50, 40, 230);
    assert!(clean_crop(50, 40, &blank).unwrap().is_none());
    assert_eq!(unread_ink(50, 40, &blank).unwrap(), None);
}

/// Invariant: A crop wider than the working width is reduced for the work and the word's box is still in the crop's own pixels.
/// Regression: Only the height is reduced, so a very wide crop is worked at its full width, or its box is in the reduced pixels.
/// Owner: domain
#[test]
fn a_crop_wider_than_the_working_width_is_reduced_and_its_box_is_in_crop_coordinates() {
    // 4,400 columns: over the 4,096 a crop is worked at, so every block is
    // two columns wide.
    let (w, h) = (4400, 60);
    let word = (400, 10, 4000, 50);
    let mut crop = paper(w, h, 230);
    mark_scaled(&mut crop, w, word, 20, 4);
    assert_tight(&find(w, h, &crop), word);
}

/// Invariant: Pale strokes left out beside a word are reported in heights of the text, and a word with none reports zero.
/// Regression: The faint ink is counted into the word or never counted, so a word with a pale part beside it reads as whole.
/// Owner: domain
#[test]
fn faint_ink_beside_the_word_is_reported_and_none_is_zero() {
    let (w, h) = (400, 80);
    let mut crop = paper(w, h, 240);
    mark(&mut crop, w, (60, 20, 240, 60), 20);
    assert_eq!(unread_ink(w, h, &crop).unwrap(), Some(0.0));
    // Pale strokes just after the word, too light to be read as ink.
    mark(&mut crop, w, (250, 20, 290, 60), 205);
    let unread = unread_ink(w, h, &crop).unwrap().unwrap();
    assert!(unread > 0.5, "{unread}");
}

/// Invariant: When a removed line stands on the rows of the word the unread ink is not known.
/// Regression: The line's rows are no longer compared with the word's, so a word cut in two by a line is judged by its larger part.
/// Owner: domain
#[test]
fn a_ruled_line_through_the_word_leaves_the_unread_ink_unknown() {
    let (w, h) = (400, 80);
    let mut crop = paper(w, h, 240);
    mark(&mut crop, w, (60, 20, 240, 60), 20);
    for px in crop.iter_mut().skip(45 * w).take(2 * w) {
        *px = 20;
    }
    assert_eq!(unread_ink(w, h, &crop).unwrap(), None);
}

/// Invariant: When the rows the unread ink is judged on are not the rows the word is read from, the unread ink is not known.
/// Regression: The two row choices are no longer compared, so a faint line that is whole only in one of them leaves the word judged on the wrong part.
/// Owner: domain
#[test]
fn a_dashed_line_far_below_the_word_leaves_the_unread_ink_unknown() {
    let (w, h) = (400, 80);
    let mut crop = paper(w, h, 240);
    mark(&mut crop, w, (60, 10, 240, 40), 20);
    // Dashes of 40 columns, shorter than a quarter of the crop, every 60,
    // dark; between them a trace of ink (0.14 of the strongest): too faint
    // for the line to stay whole where the word is read, whole where the
    // faint ink is counted.
    for y in 62..72 {
        for x in 0..w {
            crop[y * w + x] = if x % 60 < 40 { 20 } else { 190 };
        }
    }
    // The word is read from the line's rows ...
    let found = find(w, h, &crop);
    let (_, top, _, _) = found.bounds();
    assert!(top >= 55, "the word box starts at row {top}");
    // ... so the faint ink of the other part is not the word's: unknown.
    assert_eq!(unread_ink(w, h, &crop).unwrap(), None);
}

// --- The likeliest alignment ------------------------------------------------

/// Log-likelihoods of `frames` frames where the named class has the given
/// value at its frame and every other class -20.
fn logits_of(frames: usize, likely: &[(usize, usize, f32)]) -> crate::Logits {
    let mut data = vec![-20.0f32; crate::CLASSES * frames];
    for &(k, t, v) in likely {
        data[k * frames + t] = v;
    }
    crate::Logits {
        data: zeroize::Zeroizing::new(data),
        frames,
    }
}

/// Invariant: The likeliest alignment of a repeated letter needs a blank between the two, and a word needs enough frames for its letters.
/// Regression: A repeat is allowed with no blank, or a word longer than its frames still gets a path.
/// Owner: domain
#[test]
fn a_repeated_letter_needs_a_blank_between() {
    use crate::read::{best_path, path_gap};
    // "aa" over a, blank, a: the likely path, with nothing lost.
    let lp = logits_of(3, &[(1, 0, -1.0), (0, 1, -2.0), (1, 2, -3.0)]);
    assert_eq!(best_path(&lp, &[1, 1], false), -6.0);
    assert_eq!(path_gap(&lp, -6.0, &[1, 1], false), Some(0.0));
    // "a" alone has to leave one of the a's: far below the free reading.
    assert!(path_gap(&lp, -6.0, &[1], false).unwrap() > 10.0);
    // Two frames are too few for "aa".
    let two = logits_of(2, &[(1, 0, -1.0), (1, 1, -1.0)]);
    assert_eq!(path_gap(&two, -2.0, &[1, 1], false), None);
}

/// Invariant: A digit before a word counts in its alignment only where line numbers are allowed.
/// Regression: Digits are accepted before the word everywhere, so a number read into a word's ink is taken as part of a clear word.
/// Owner: domain
#[test]
fn a_number_may_stand_before_a_word_only_where_numbers_are_allowed() {
    use crate::read::best_path;
    // A digit (class 28) before the word counts only with digits allowed.
    let numbered = logits_of(2, &[(28, 0, -1.0), (1, 1, -1.0)]);
    assert_eq!(best_path(&numbered, &[1], true), -2.0);
    assert!(best_path(&numbered, &[1], false) < -20.0);
}

// --- Reading a crop ---------------------------------------------------------

/// Invariant: A crop with no word reads as unclear with no candidate, and a bad list is refused even then.
/// Regression: The list is checked only after a word is found, so a bad list is accepted on a blank crop.
/// Owner: domain
#[test]
fn a_crop_with_no_word_reads_as_unclear_and_empty() {
    let words = bip39_words();
    let blank = paper(100, 50, 240);
    match read_crop(100, 50, &blank, words).unwrap() {
        Reading::Unclear(list) => assert!(list.is_empty()),
        Reading::Clear(_) => panic!("a blank crop read as a word"),
    }
    // A bad list is refused even for a crop without ink.
    assert_eq!(
        read_crop(100, 50, &blank, &[]).unwrap_err(),
        Error::WordList
    );
}

/// Invariant: A mark that is no word is not clear and lists its candidates likeliest first, named from the list.
/// Regression: The clear rule is loosened, so a stripe pattern is read as a word.
/// Owner: domain
#[test]
fn a_mark_that_is_no_word_is_not_clear_and_lists_candidates() {
    let (w, h) = (300, 80);
    let mut crop = paper(w, h, 230);
    mark(&mut crop, w, (60, 20, 240, 60), 30);
    let words = bip39_words();
    match read_crop(w, h, &crop, words).unwrap() {
        Reading::Unclear(list) => {
            assert_eq!(list.len(), crate::UNCLEAR_CANDIDATES);
            for pair in list.windows(2) {
                assert!(pair[0].score >= pair[1].score);
            }
            for c in list.iter() {
                assert_eq!(c.word(), words[usize::from(c.index)]);
            }
        }
        Reading::Clear(c) => panic!("a stripe pattern read as {}", c.word()),
    }
}

/// The published strips as grey crops (ink dark on white), with what each
/// strip was written as: the label, a line number possibly before the word,
/// or nothing for noise.
fn published_strips() -> Vec<(usize, Vec<u8>, &'static str)> {
    let mut c = Cursor(CAPITALS);
    let n = c.u32();
    let mut strips = Vec::new();
    for _ in 0..n {
        let width = c.u32();
        let gray: Vec<u8> = c
            .take(INK_HEIGHT * width)
            .iter()
            .map(|&v| 255 - v)
            .collect();
        c.take(64 + 5 * 16);
        strips.push((width, gray, ""));
    }
    for strip in &mut strips {
        let raw = c.take(12);
        let label = std::str::from_utf8(raw).unwrap().trim_end_matches('\0');
        strip.2 = label.trim_start_matches(|ch: char| ch.is_ascii_digit());
    }
    assert!(c.0.is_empty());
    strips
}

/// Invariant: Every clear reading of a published strip is the word it was written as, and a third of the strips or more read clearly.
/// Regression: The margin, the free-reading gap or the unread-ink limit is loosened, so a wrong word reads as clear.
/// Owner: domain
///
/// A strip whose label is no BIP39 word, or that holds noise, never reads
/// clearly. The rule's constants are set on these strips.
#[test]
fn a_clear_reading_of_a_published_strip_is_what_was_written() {
    // Slow in the debug build (over 0.1 s): it reads each of the 62 published strips through the whole crop reader.
    let words = bip39_words();
    let (mut clear, mut wrong, mut unlisted) = (0, Vec::new(), 0);
    let strips = published_strips();
    for (i, (width, gray, label)) in strips.iter().enumerate() {
        let listed = words.contains(label);
        if !listed {
            unlisted += 1;
        }
        if let Reading::Clear(got) = read_crop(*width, INK_HEIGHT, gray, words).unwrap() {
            clear += 1;
            if got.word() != *label {
                let read = words.iter().find(|w| **w == got.word());
                wrong.push((i, *label, read));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "a clear reading was not what was written: {wrong:?}"
    );
    assert!(
        clear * 3 >= strips.len(),
        "only {clear} of {} strips read clearly ({unlisted} unlisted)",
        strips.len()
    );
}

/// Invariant: A word list of one word never gives a clear reading.
/// Regression: The clear rule treats a missing second word as an infinite margin, so any crop reads as the one listed word.
/// Owner: domain
#[test]
fn a_list_of_one_word_is_never_clear() {
    let words = bip39_words();
    let strips = published_strips();
    let (width, gray, word) = strips
        .iter()
        .find_map(
            |(width, gray, _)| match read_crop(*width, INK_HEIGHT, gray, words) {
                Ok(Reading::Clear(c)) => Some((*width, gray, c.word().to_string())),
                _ => None,
            },
        )
        .expect("a published strip reads clearly");
    match read_crop(width, INK_HEIGHT, gray, &[word.as_str()]).unwrap() {
        Reading::Unclear(list) => assert_eq!(list.len(), 1),
        Reading::Clear(_) => panic!("the only word of a list read as clear"),
    }
}
