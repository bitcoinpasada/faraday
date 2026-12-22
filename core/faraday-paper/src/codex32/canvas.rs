use faraday_bip::codex32::SYMBOL_GLYPHS;
use faraday_strings::EN;

use super::{GREY, L_H, L_MARGIN, L_W, PAGE_H, PINK, SLASHED};
use crate::pdf::pdf_text;

/// How a box is drawn.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    /// A thin rule round white: a cell to fill in.
    Plain,
    /// A heavier outline: the given data.
    Bold,
    /// Pink and bold: the checksum.
    Pink,
    /// Grey: a row read from a table.
    Grey,
}

/// One page and its height, drawn from the top left, y going down.
pub(super) struct Canvas {
    pub(super) ops: Vec<u8>,
    pub(super) media: Option<(f32, f32)>,
    pub(super) h: f32,
}

impl Canvas {
    pub(super) fn portrait() -> Self {
        Canvas {
            ops: Vec::new(),
            media: None,
            h: PAGE_H,
        }
    }

    pub(super) fn landscape() -> Self {
        Canvas {
            ops: Vec::new(),
            media: Some((L_W, L_H)),
            h: L_H,
        }
    }

    pub(super) fn op(&mut self, s: &str) {
        self.ops.extend_from_slice(s.as_bytes());
        self.ops.push(b'\n');
    }

    /// Text already escaped for a PDF string, in font `font` (`F1` to `F4`).
    pub(super) fn raw(&mut self, x: f32, y: f32, size: f32, font: &str, escaped: &[u8]) {
        let head = format!(
            "0 g BT /{font} {size} Tf {x:.2} {:.2} Td (",
            self.h - y - size
        );
        self.ops.extend_from_slice(head.as_bytes());
        self.ops.extend_from_slice(escaped);
        self.ops.extend_from_slice(b") Tj ET\n");
    }

    pub(super) fn sans(&mut self, x: f32, y: f32, size: f32, bold: bool, s: &str) {
        let font = if bold { "F2" } else { "F1" };
        self.raw(x, y, size, font, &pdf_text(s));
    }

    pub(super) fn mono(&mut self, x: f32, y: f32, size: f32, s: &str) {
        self.raw(x, y, size, "F3", &pdf_text(s));
    }

    /// One Courier character centred in a box, slashed where the booklet
    /// asks handwriting to be (0, 7, S and Z): standard Courier has no
    /// slashed zero, so the slash is a stroke over the glyph.
    pub(super) fn mono_char(&mut self, x: f32, y: f32, w: f32, h: f32, size: f32, c: u8) {
        let gx = x + (w - 0.6 * size) / 2.0;
        let gy = y + (h - size) / 2.0;
        self.raw(gx, gy, size, "F3", &pdf_text(&char::from(c).to_string()));
        if SLASHED.contains(&c) {
            let base = gy + size * 0.93;
            self.line(
                gx + 0.05 * size,
                base,
                gx + 0.55 * size,
                base - 0.62 * size,
                0.5,
                0.0,
            );
        }
    }

    /// A symbol of the booklet's second alphabet, centred in a box.
    pub(super) fn glyph(&mut self, x: f32, y: f32, w: f32, h: f32, size: f32, v: u8) {
        let (font, byte) = glyph_bytes(v);
        let gx = x + (w - 0.55 * size) / 2.0;
        let gy = y + (h - size) / 2.0;
        self.raw(gx, gy, size, font, &[byte]);
    }

    pub(super) fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: [f32; 3]) {
        self.op(&format!(
            "{:.2} {:.2} {:.2} rg {x:.2} {:.2} {w:.2} {h:.2} re f",
            rgb[0],
            rgb[1],
            rgb[2],
            self.h - y - h
        ));
    }

    pub(super) fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, width: f32, grey: f32) {
        self.op(&format!(
            "{grey:.2} G {width:.2} w {x:.2} {:.2} {w:.2} {h:.2} re S",
            self.h - y - h
        ));
    }

    pub(super) fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, grey: f32) {
        self.op(&format!(
            "{grey:.2} G {width:.2} w {x1:.2} {:.2} m {x2:.2} {:.2} l S",
            self.h - y1,
            self.h - y2
        ));
    }

    /// A box of `kind`, with `c` printed in it if given.
    pub(super) fn cell(&mut self, x: f32, y: f32, w: f32, h: f32, kind: Kind, c: Option<u8>) {
        match kind {
            Kind::Pink => self.fill(x, y, w, h, PINK),
            Kind::Grey => self.fill(x, y, w, h, GREY),
            Kind::Plain | Kind::Bold => {}
        }
        let (width, grey) = match kind {
            Kind::Plain | Kind::Grey => (0.4, 0.25),
            Kind::Bold | Kind::Pink => (1.3, 0.0),
        };
        self.frame(x, y, w, h, width, grey);
        if let Some(c) = c {
            let size = (h * 0.62).min(w * 0.9 / 0.6).min(14.0);
            self.mono_char(x, y, w, h, size, c);
        }
    }

    /// The footer every page carries.
    pub(super) fn footer(&mut self) {
        let y = self.h - 22.0;
        self.sans(L_MARGIN, y, 8.0, false, EN.pdf_print_actual_size);
    }
}

/// The font and byte of the symbol of value `v` in the booklet's second
/// alphabet: the Symbol font for Greek, aleph, the circled plus, the
/// diamond and the heart; Helvetica's WinAnsi for the rest.
fn glyph_bytes(v: u8) -> (&'static str, u8) {
    match SYMBOL_GLYPHS[usize::from(v & 31)] {
        '×' => ("F1", 0xD7),
        'ℵ' => ("F4", 0xC0),
        'α' => ("F4", b'a'),
        'β' => ("F4", b'b'),
        'Γ' => ("F4", b'G'),
        'Δ' => ("F4", b'D'),
        'ε' => ("F4", b'e'),
        'η' => ("F4", b'h'),
        'Θ' => ("F4", b'Q'),
        'Λ' => ("F4", b'L'),
        'μ' => ("F4", b'm'),
        'Ξ' => ("F4", b'X'),
        'Π' => ("F4", b'P'),
        'ρ' => ("F4", b'r'),
        'Σ' => ("F4", b'S'),
        'Φ' => ("F4", b'F'),
        'Ψ' => ("F4", b'Y'),
        'Ω' => ("F4", b'W'),
        '@' => ("F1", b'@'),
        '#' => ("F1", b'#'),
        '%' => ("F1", b'%'),
        '¢' => ("F1", 0xA2),
        '¥' => ("F1", 0xA5),
        '€' => ("F1", 0x80),
        '¤' => ("F1", 0xA4),
        '⊕' => ("F4", 0xC5),
        '†' => ("F1", 0x86),
        '‡' => ("F1", 0x87),
        '§' => ("F1", 0xA7),
        '¶' => ("F1", 0xB6),
        '♦' => ("F4", 0xA8),
        '♥' => ("F4", 0xA9),
        _ => ("F1", b'?'),
    }
}
