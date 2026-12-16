use faraday_bip::codex32::CHARSET as ALPHA;
use faraday_strings::{EN, fill};

use super::canvas::{Canvas, Kind};
use super::{MARGIN, PAGE_W};
use crate::blank::{QR_SIDE, codex32_printed as printed};

/// Which squares of a Codex32QR grid the sheet prints black: the
/// patterns every version 3 code shares
/// ([`printed`]), the same squares the
/// device's copy grid draws grey.
pub fn codex32qr_fixed() -> Vec<(usize, usize)> {
    let n = QR_SIDE;
    (0..n)
        .flat_map(|y| (0..n).map(move |x| (x, y)))
        .filter(|&(x, y)| printed(x, y))
        .collect()
}

/// Whether a square of a Codex32QR grid is printed black.
pub(super) fn codex32_printed(x: usize, y: usize) -> bool {
    printed(x, y)
}

/// The share card: `ms1` printed in boxes 1 to 3, the labelled boxes,
/// every box numbered, rows of eight in groups of four; the fingerprint
/// box; the alphabet at the foot.
pub(super) fn card(chars: usize) -> Canvas {
    let mut p = Canvas::portrait();
    p.sans(
        MARGIN,
        MARGIN,
        18.0,
        true,
        &fill(EN.pdf_c32_card, &[&chars.to_string()]),
    );
    p.sans(MARGIN, MARGIN + 26.0, 9.0, false, EN.pdf_written_by_hand);
    p.sans(MARGIN, MARGIN + 38.0, 9.0, false, EN.pdf_c32_hand);
    let top = 118.0;
    let rows = chars.div_ceil(8);
    let pitch = ((690.0 - top) / rows as f32).min(54.0);
    let bsz = (pitch - 20.0).min(34.0);
    let gap = 12.0;
    let bx = |i: usize| MARGIN + (i % 8) as f32 * bsz + ((i % 8) / 4) as f32 * gap;
    let by = |i: usize| top + (i / 8) as f32 * pitch;
    for i in 0..chars {
        let (x, y) = (bx(i), by(i));
        p.mono(x + 1.0, y - 7.5, 6.0, &(i + 1).to_string());
        if i < 3 {
            p.cell(x, y, bsz, bsz, Kind::Bold, Some(b"ms1"[i]));
        } else {
            p.cell(x, y, bsz, bsz, Kind::Plain, None);
        }
    }
    // Threshold (box 4), Identifier (boxes 5 to 8), Share index (box 9).
    let under = by(0) + bsz + 2.0;
    p.sans(bx(3), under, 6.0, false, EN.pdf_c32_threshold);
    p.line(bx(4), under + 0.5, bx(7) + bsz, under + 0.5, 0.4, 0.4);
    p.sans(bx(4), under + 2.0, 6.0, false, EN.pdf_c32_identifier);
    p.sans(bx(8), by(8) + bsz + 2.0, 6.0, false, EN.pdf_c32_index);
    fingerprint_boxes(&mut p, MARGIN, 692.0, 22.0);
    // The alphabet, 0, 7, S and Z slashed.
    p.sans(MARGIN, 744.0, 8.0, false, EN.pdf_c32_alphabet);
    let pitch = (PAGE_W - 2.0 * MARGIN) / 32.0;
    for (i, c) in ALPHA.iter().enumerate() {
        p.mono_char(
            MARGIN + i as f32 * pitch,
            758.0,
            pitch,
            20.0,
            14.0,
            c.to_ascii_uppercase(),
        );
    }
    p.footer();
    p
}


/// The fingerprint's label and eight boxes of side `bsz`, from (x, y).
pub(super) fn fingerprint_boxes(p: &mut Canvas, x: f32, y: f32, bsz: f32) {
    p.sans(x, y, 9.0, false, EN.pdf_fingerprint);
    for i in 0..8 {
        let bx = x + i as f32 * (bsz + 2.0);
        p.cell(bx, y + 14.0, bsz, bsz, Kind::Plain, None);
    }
}

/// Boxes 1 to 9 of a string, its header, numbered, from (x, y), each of
/// side `bsz`: `ms1` printed in 1 to 3, then the threshold, the
/// identifier and the share index, labelled under them. Returns the
/// height used.
pub(super) fn header_boxes(p: &mut Canvas, x: f32, y: f32, bsz: f32) -> f32 {
    let gap = bsz / 3.0;
    // ms1 · threshold · identifier · share index, a gap between groups.
    let bx = |i: usize| {
        let groups = [0, 3, 4, 8].iter().filter(|&&g| i >= g).count() - 1;
        x + i as f32 * bsz + groups as f32 * gap
    };
    let size = (bsz * 0.3).max(5.0);
    for i in 0..9 {
        p.mono(bx(i) + 1.0, y, size, &(i + 1).to_string());
        let kind = if i < 3 { Kind::Bold } else { Kind::Plain };
        let c = (i < 3).then(|| b"ms1"[i]);
        p.cell(bx(i), y + size + 1.5, bsz, bsz, kind, c);
    }
    let under = y + size + 1.5 + bsz + 2.0;
    p.sans(bx(3), under, size, false, EN.pdf_c32_threshold);
    p.sans(
        bx(4),
        under + size + 1.0,
        size,
        false,
        EN.pdf_c32_identifier,
    );
    p.sans(bx(8), under, size, false, EN.pdf_c32_index);
    under + 2.0 * size + 2.0 - y
}

/// A blank grid of `n` × `n` squares of side `cell`, its top left square
/// at (gx, gy): the squares `fixed` names printed black (for a Codex32QR
/// the squares every version 3 code shares, [`codex32qr_fixed`]), a thin rule round every square
/// and a heavier one every five from the top left, and the blocks named
/// as the device names them, columns 1 to 6 above and rows A to F to the
/// left, in grey outside the grid. True size: printed at 100%, a filled
/// grid is a code a camera reads.
pub(super) fn qr_grid(
    p: &mut Canvas,
    gx: f32,
    gy: f32,
    cell: f32,
    n: usize,
    fixed: impl Fn(usize, usize) -> bool,
) {
    for (x, y) in (0..n).flat_map(|y| (0..n).map(move |x| (x, y))) {
        if fixed(x, y) {
            p.fill(
                gx + x as f32 * cell,
                gy + y as f32 * cell,
                cell,
                cell,
                [0.0, 0.0, 0.0],
            );
        }
    }
    let side = n as f32 * cell;
    for i in 0..=n {
        let block = i % 5 == 0 || i == n;
        let (width, grey) = if block { (0.6, 0.45) } else { (0.3, 0.75) };
        let o = i as f32 * cell;
        p.line(gx + o, gy, gx + o, gy + side, width, grey);
        p.line(gx, gy + o, gx + side, gy + o, width, grey);
    }
    let size = (cell * 0.75).clamp(5.0, 10.0);
    for b in 0..n.div_ceil(5) {
        let o = b as f32 * 5.0 * cell;
        let span = (5.0 * cell).min(side - o);
        let col = (b + 1).to_string();
        let row = char::from(b'A' + u8::try_from(b).unwrap_or(0)).to_string();
        p.sans(
            gx + o + span / 2.0 - size * 0.3,
            gy - size - 3.0,
            size,
            false,
            &col,
        );
        p.sans(
            gx - size - 2.0,
            gy + o + span / 2.0 - size / 2.0,
            size,
            false,
            &row,
        );
    }
}

/// The Codex32QR sheet: one grid at full size (squares of 16 points,
/// about 5.6 mm), the string's header boxes and the fingerprint above
/// it, so the drawn code says which string it is.
pub(super) fn codex32qr_page() -> Canvas {
    let mut p = Canvas::portrait();
    p.sans(MARGIN, MARGIN, 18.0, true, EN.pdf_c32qr_title);
    p.sans(MARGIN, MARGIN + 26.0, 9.0, false, EN.pdf_written_by_hand);
    p.sans(MARGIN, MARGIN + 38.0, 9.0, false, EN.pdf_c32qr_hand);
    let top = MARGIN + 60.0;
    header_boxes(&mut p, MARGIN, top, 24.0);
    fingerprint_boxes(&mut p, MARGIN + 300.0, top, 20.0);
    let cell = 16.0;
    let gy = top + 90.0;
    let gx = MARGIN + (PAGE_W - 2.0 * MARGIN - 29.0 * cell) / 2.0;
    qr_grid(&mut p, gx, gy, cell, 29, codex32_printed);
    p.sans(gx, gy + 29.0 * cell + 6.0, 7.0, false, EN.pdf_c32_grid);
    p.footer();
    p
}

/// Four Codex32QR grids on one page, two by two, each with its string's
/// header boxes under it: smaller squares (7 points, about 2.5 mm), for
/// several strings or a practice copy, as FractalEncrypt's printable
/// cards put four to a page.
pub(super) fn codex32qr_grids_page() -> Canvas {
    let mut p = Canvas::portrait();
    p.sans(MARGIN, MARGIN, 18.0, true, EN.pdf_c32qr_grids_title);
    p.sans(MARGIN, MARGIN + 26.0, 9.0, false, EN.pdf_written_by_hand);
    p.sans(MARGIN, MARGIN + 38.0, 9.0, false, EN.pdf_c32_grid);
    let cell = 7.0;
    let half = (PAGE_W - 2.0 * MARGIN) / 2.0;
    for q in 0..4 {
        let x = MARGIN + (q % 2) as f32 * half + 14.0;
        let y = MARGIN + 80.0 + (q / 2) as f32 * 330.0;
        qr_grid(&mut p, x, y, cell, 29, codex32_printed);
        header_boxes(&mut p, x, y + 29.0 * cell + 14.0, 16.0);
    }
    p.footer();
    p
}
