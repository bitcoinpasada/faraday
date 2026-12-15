//! Files' two cards on a wide window: both stand from under the top bar down to a page margin
//! above the page's foot, whatever they hold. Read from the picture the page drew.

use super::{Run, go_to};

/// How many pixels of the picture's row `y` are `color`, across a display `w` wide.
fn count(rgba: &[u8], (w, y): (usize, usize), color: [u8; 3]) -> usize {
    // From past the navigation, which is the cards' colour too.
    (200..w)
        .filter(|&x| rgba[(y * w + x) * 4..(y * w + x) * 4 + 3] == color)
        .count()
}

/// Invariant: With a session that holds nothing and no stick, Files' two cards on the wide window stand down to a margin above the window's foot: the row just over the margin is as much card as the middle row is, and the margin under them is the page's.
/// Regression: The cards stopped where their content did, a short card standing a few rows high with the page's empty background under it.
/// Owner: app
#[test]
fn files_two_cards_reach_the_page_s_foot_on_a_wide_window() {
    let (w, h) = (1366_usize, 768_usize);
    let mut run = Run::start_at(1366, 768, 96);
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    run.paint();
    let rgba = run.last().to_vec();
    let pixel = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        [rgba[i], rgba[i + 1], rgba[i + 2]]
    };
    // The page's own colour is the one at its right margin; the cards' is the commonest other.
    let page = pixel(w - 3, h / 2);
    let mut seen: Vec<([u8; 3], usize)> = Vec::new();
    for x in 0..w {
        let c = pixel(x, h / 2);
        match seen.iter_mut().find(|(k, _)| *k == c) {
            Some(n) => n.1 += 1,
            None => seen.push((c, 1)),
        }
    }
    let card = seen
        .iter()
        .filter(|(c, _)| *c != page)
        .max_by_key(|(_, n)| *n)
        .map(|(c, _)| *c)
        .expect("the cards' colour");
    let middle = count(&rgba, (w, h / 2), card);
    assert!(
        middle > 300,
        "the cards are drawn at the middle of the page"
    );
    // A margin of 24 dp is 14 px at 96 dpi: the row 20 px up is in the cards, the row 3 px up is
    // in the margin.
    let in_the_cards = count(&rgba, (w, h - 20), card);
    let in_the_margin = count(&rgba, (w, h - 3), card);
    assert!(
        in_the_cards * 3 >= middle * 2,
        "the cards reach the foot: {in_the_cards} of {middle}"
    );
    assert_eq!(in_the_margin, 0, "the margin under the cards is the page's");
}
