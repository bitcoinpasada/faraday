use faraday_strings::EN;

use super::canvas::Canvas;
use super::{MARGIN, PAGE_W};

/// The places page, as the words template has it.
pub(super) fn places_page(places: usize) -> Canvas {
    let mut q = Canvas::portrait();
    q.sans(MARGIN, MARGIN, 18.0, true, EN.pdf_places);
    q.footer();
    let right = PAGE_W - MARGIN;
    let mut y = MARGIN + 40.0;
    for _ in 0..places {
        q.sans(MARGIN, y, 11.0, false, EN.pdf_place);
        q.line(MARGIN + 36.0, y + 12.0, MARGIN + 196.0, y + 12.0, 0.5, 0.55);
        q.sans(MARGIN + 204.0, y, 11.0, false, EN.pdf_holds);
        q.line(MARGIN + 238.0, y + 12.0, right, y + 12.0, 0.5, 0.55);
        q.line(MARGIN + 238.0, y + 34.0, right, y + 34.0, 0.5, 0.55);
        y += 56.0;
    }
    q
}
