use faraday_bip::codex32::INDEX_ORDER;
use faraday_strings::{EN, fill};

use super::canvas::{Canvas, Kind};
use super::tables::{derivation_table, draw_table};
use super::{
    CHECKSUM_LEN, HRP_RESIDUE, L_H, L_MARGIN, L_W, SECRET_SHARE, ladder_steps, sum_box,
};

/// The checksum worksheet's pages: the booklet's ladder at its box
/// numbers. At 48 characters one landscape page; at 74, two, the steps
/// shared between them.
pub(super) fn checksum_pages(chars: usize) -> Result<Vec<Canvas>, String> {
    if ![48, 74].contains(&chars) {
        return Err(EN.pdf_c32_length.into());
    }
    let (steps, cl, last) = (ladder_steps(chars), CHECKSUM_LEN, chars - CHECKSUM_LEN);
    let bw = (L_W - 2.0 * L_MARGIN) / chars as f32;
    let (rp, first_page_steps, pages) = if chars == 48 {
        (14.0, steps, 1)
    } else {
        (15.0, 14, 2)
    };
    let size = if chars == 48 { 6.5 } else { 5.0 };
    let bx = |b: usize| L_MARGIN + (b - 1) as f32 * bw;
    let mut out = Vec::new();
    for page in 0..pages {
        let mut p = Canvas::landscape();
        let title = fill(EN.pdf_c32_checksum, &[&chars.to_string()]);
        let title = if pages > 1 {
            fill(
                EN.pdf_c32_page,
                &[&title, &(page + 1).to_string(), &pages.to_string()],
            )
        } else {
            title
        };
        p.sans(L_MARGIN, 20.0, 14.0, true, &title);
        for b in 1..=chars {
            let s = b.to_string();
            let tw = 0.6 * size * s.len() as f32;
            p.mono(bx(b) + (bw - tw) / 2.0, 46.0, size, &s);
        }
        let mut y = 58.0;
        let (from, to) = if page == 0 {
            (0, first_page_steps)
        } else {
            (first_page_steps, steps)
        };
        if page == 0 {
            for b in 1..=chars {
                if b <= 3 {
                    p.cell(bx(b), y, bw, rp - 1.0, Kind::Bold, Some(b"ms1"[b - 1]));
                } else if b > last {
                    p.cell(bx(b), y, bw, rp - 1.0, Kind::Pink, None);
                } else {
                    p.cell(bx(b), y, bw, rp - 1.0, Kind::Bold, None);
                }
            }
            y += rp;
            for (i, &c) in HRP_RESIDUE.iter().enumerate() {
                p.cell(bx(4 + i), y, bw, rp - 1.0, Kind::Plain, Some(c));
            }
            y += rp;
        }
        for j in from..to {
            for i in 0..cl {
                p.cell(bx(sum_box(j) + i), y, bw, rp - 1.0, Kind::Plain, None);
            }
            y += rp;
            for i in 0..cl {
                p.cell(bx(sum_box(j) + 2 + i), y, bw, rp - 1.0, Kind::Grey, None);
            }
            y += rp;
        }
        if page + 1 == pages {
            for (i, &c) in SECRET_SHARE.iter().enumerate() {
                p.cell(
                    bx(sum_box(steps) + i),
                    y,
                    bw,
                    rp - 1.0,
                    Kind::Plain,
                    Some(c),
                );
            }
        }
        // The key.
        let ky = L_H - 40.0;
        let mut kx = L_MARGIN + 160.0;
        for (kind, text) in [
            (Kind::Bold, EN.pdf_c32_key_given),
            (Kind::Pink, EN.pdf_c32_key_checksum),
            (Kind::Grey, EN.pdf_c32_key_lookup),
        ] {
            p.cell(kx, ky, 12.0, 10.0, kind, None);
            p.sans(kx + 16.0, ky, 8.0, false, text);
            kx += 190.0;
        }
        p.footer();
        out.push(p);
    }
    Ok(out)
}


/// The translation worksheet for `k` initial shares at 48 characters:
/// each given string, its symbol, its translated row, and the sum, which
/// is the new share; and the booklet's derivation table for `k`.
pub(super) fn translation(k: usize, chars: usize) -> Canvas {
    let mut p = Canvas::landscape();
    p.sans(
        L_MARGIN,
        20.0,
        14.0,
        true,
        &fill(
            EN.pdf_c32_translation,
            &[&k.to_string(), &chars.to_string()],
        ),
    );
    let gutter = 56.0;
    let bw = (L_W - 2.0 * L_MARGIN - gutter) / chars as f32;
    let bx = |b: usize| L_MARGIN + gutter + (b - 1) as f32 * bw;
    let h = 17.0;
    let size = 6.0;
    for b in 1..=chars {
        let s = b.to_string();
        let tw = 0.6 * size * s.len() as f32;
        p.mono(bx(b) + (bw - tw) / 2.0, 46.0, size, &s);
    }
    let mut y = 58.0;
    for &index in INDEX_ORDER.iter().take(k) {
        let name = char::from(index).to_ascii_uppercase().to_string();
        p.sans(
            L_MARGIN,
            y + 4.0,
            8.0,
            true,
            &fill(EN.pdf_c32_share, &[&name]),
        );
        for b in 1..=chars {
            let c = (b <= 3).then(|| b"ms1"[b - 1]);
            p.cell(bx(b), y, bw, h, Kind::Bold, c);
        }
        y += h + 8.0;
        p.sans(L_MARGIN, y + 4.0, 5.0, false, EN.pdf_c32_symbol);
        p.cell(L_MARGIN + gutter - 30.0, y, 26.0, h, Kind::Plain, None);
        for b in 4..=chars {
            p.cell(bx(b), y, bw, h, Kind::Grey, None);
        }
        y += h + 14.0;
    }
    p.sans(L_MARGIN, y + 4.0, 8.0, true, EN.pdf_c32_new_share);
    for b in 1..=chars {
        let c = (b <= 3).then(|| b"ms1"[b - 1]);
        p.cell(bx(b), y, bw, h, Kind::Bold, c);
    }
    y += h + 26.0;
    // The derivation table for k.
    let t = derivation_table(k);
    p.sans(
        L_MARGIN,
        y,
        9.0,
        true,
        &fill(EN.pdf_c32_derivation, &[&k.to_string()]),
    );
    draw_table(&mut p, L_MARGIN, y + 16.0, 24.0, 18.0, 11.0, &t);
    p.footer();
    p
}
