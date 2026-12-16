use faraday_crypto::work::Compute;
use faraday_strings::{EN, fill};
use faraday_tokens::dims as tokens;

use super::canvas::Canvas;
use super::card::qr_grid;
use super::places::places_page;
use super::{MARGIN, PAGE_W, get};
use crate::pdf::{RawPage, raw_document};

/// Costs a picture drawn (through `document`). The PDF of a Krux code's
/// sheet file: `side:` squares (25, 29, 33 or 37) and `places:`.
pub(super) fn krux_sheet(c: &Compute, f: &[(String, String)]) -> Result<Vec<u8>, String> {
    let side: usize = get(f, "side").and_then(|v| v.parse().ok()).unwrap_or(33);
    if ![25, 29, 33, 37].contains(&side) {
        return Err(EN.pdf_krux_size.into());
    }
    let places: usize = get(f, "places")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1)
        .clamp(1, crate::pdf::PLACES_MAX);
    let pages = [krux_page(side), places_page(places)];
    Ok(raw_document(
        c,
        pages
            .into_iter()
            .map(|p| RawPage {
                ops: p.ops,
                size: p.media,
            })
            .collect(),
    ))
}

/// The squares of a Krux code's grid, in points: the sizes of
/// [`tokens`], so the grid is about 462 points wide at every size but 25.
pub(super) fn krux_cell(side: usize) -> f32 {
    match side {
        25 | 29 => tokens::KRUX_CELL_SMALL,
        33 => tokens::KRUX_CELL_33,
        _ => tokens::KRUX_CELL_37,
    }
}

/// The Krux code sheet: lines for what the picture's label says above a
/// grid at true size, the squares every code of the side shares printed
/// as a QR code has them ([`structural_dark`]: dark finder rings and
/// centres, light separators, alternating timing, the alignment square),
/// and the other squares, the format areas included, left blank.
///
/// [`structural_dark`]: crate::pdf::structural_dark
pub(super) fn krux_page(side: usize) -> Canvas {
    let mut p = Canvas::portrait();
    let blocks = side.div_ceil(5);
    let last = char::from(b'A' + u8::try_from(blocks - 1).unwrap_or(0));
    let text = tokens::KRUX_TEXT_SIZE;
    p.sans(
        MARGIN,
        MARGIN,
        tokens::KRUX_TITLE_SIZE,
        true,
        &fill(EN.pdf_krux_title, &[&side.to_string(), &side.to_string()]),
    );
    p.sans(
        MARGIN,
        MARGIN + tokens::KRUX_PASS_Y,
        text,
        false,
        EN.pdf_krux_passphrase,
    );
    p.sans(
        MARGIN,
        MARGIN + tokens::KRUX_HAND_Y,
        text,
        false,
        &fill(EN.pdf_krux_hand, &[&blocks.to_string(), &last.to_string()]),
    );
    let top = MARGIN + tokens::KRUX_FIELDS_Y;
    let right = PAGE_W - MARGIN;
    let fields = [
        (
            EN.pdf_krux_version,
            MARGIN,
            MARGIN + tokens::KRUX_VERSION_END,
        ),
        (
            EN.pdf_krux_rounds,
            MARGIN + tokens::KRUX_ROUNDS_X,
            MARGIN + tokens::KRUX_ROUNDS_END,
        ),
        (EN.pdf_krux_id, MARGIN + tokens::KRUX_ID_X, right),
    ];
    for (label, x0, x1) in fields {
        p.sans(x0, top, text, false, label);
        let y = top + tokens::KRUX_RULE_DROP;
        p.line(
            x0 + tokens::KRUX_LABEL_W,
            y,
            x1,
            y,
            0.5,
            tokens::KRUX_RULE_GREY,
        );
    }
    let cell = krux_cell(side);
    let gy = top + tokens::KRUX_GRID_GAP;
    let gx = MARGIN + (PAGE_W - 2.0 * MARGIN - side as f32 * cell) / 2.0;
    qr_grid(&mut p, gx, gy, cell, side, |x, y| {
        crate::pdf::structural_dark(x, y, side)
    });
    p.sans(
        gx,
        gy + side as f32 * cell + tokens::KRUX_CAPTION_GAP,
        tokens::KRUX_CAPTION_SIZE,
        false,
        EN.pdf_krux_grid,
    );
    p.footer();
    p
}
