use faraday_bip::codex32::{
    INDEX_ORDER, SYMBOL_GLYPHS, checksum_table, gf_mul, pair_symbol, translation_symbols,
};
use faraday_strings::{EN, fill};

use super::canvas::Canvas;
use super::{BOOK, GREY, MARGIN, up, val};

/// One entry of a booklet table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Entry {
    /// A character of the first alphabet (upper case).
    Char(u8),
    /// A symbol of the second alphabet, by value.
    Symbol(u8),
}

impl Entry {
    /// The entry as the booklet's text has it.
    pub fn text(self) -> char {
        match self {
            Entry::Char(c) => char::from(c),
            Entry::Symbol(v) => SYMBOL_GLYPHS[usize::from(v & 31)],
        }
    }
}

/// A table of the booklet: its column heads, and its rows each with a
/// head.
#[derive(Debug)]
pub struct Table {
    /// The column heads.
    pub columns: Vec<Entry>,
    /// The rows: a head and the entries.
    pub rows: Vec<(Entry, Vec<Entry>)>,
}

impl Table {
    /// The column heads as a string.
    pub fn column_text(&self) -> String {
        self.columns.iter().map(|e| e.text()).collect()
    }

    /// Each row as its head and its entries' text.
    pub fn row_text(&self) -> Vec<(char, String)> {
        self.rows
            .iter()
            .map(|(h, r)| (h.text(), r.iter().map(|e| e.text()).collect()))
            .collect()
    }
}

/// Cheap: the four principal tables of the booklet's page 4, in the
/// order Addition, Translation, Recovery, Fusion, worked out from BIP
/// 93's field.
pub fn principal_tables() -> [Table; 4] {
    let chars: Vec<u8> = BOOK.to_vec();
    let others: Vec<u8> = BOOK.iter().copied().filter(|&c| c != b'S').collect();
    let symbols: Vec<u8> = (1..32).collect();
    let addition = Table {
        columns: chars.iter().map(|&c| Entry::Char(c)).collect(),
        rows: chars
            .iter()
            .map(|&r| {
                (
                    Entry::Char(r),
                    chars
                        .iter()
                        .map(|&c| Entry::Char(up(val(r) ^ val(c))))
                        .collect(),
                )
            })
            .collect(),
    };
    let translation = Table {
        columns: symbols.iter().map(|&s| Entry::Symbol(s)).collect(),
        rows: chars
            .iter()
            .map(|&r| {
                (
                    Entry::Char(r),
                    symbols
                        .iter()
                        .map(|&s| Entry::Char(up(gf_mul(val(r), s))))
                        .collect(),
                )
            })
            .collect(),
    };
    let recovery = Table {
        columns: others.iter().map(|&c| Entry::Char(c)).collect(),
        rows: others
            .iter()
            .map(|&other| {
                (
                    Entry::Char(other),
                    others
                        .iter()
                        .map(|&own| {
                            Entry::Symbol(
                                pair_symbol(
                                    own.to_ascii_lowercase(),
                                    other.to_ascii_lowercase(),
                                    b's',
                                )
                                .unwrap_or(0),
                            )
                        })
                        .collect(),
                )
            })
            .collect(),
    };
    let fusion = Table {
        columns: symbols.iter().map(|&s| Entry::Symbol(s)).collect(),
        rows: symbols
            .iter()
            .map(|&r| {
                (
                    Entry::Symbol(r),
                    symbols
                        .iter()
                        .map(|&s| Entry::Symbol(gf_mul(r, s)))
                        .collect(),
                )
            })
            .collect(),
    };
    [addition, translation, recovery, fusion]
}

/// Cheap: the booklet's derivation table for `k` initial shares (A, C,
/// D, ...): for each initial share, the translation symbol it takes
/// towards each other share index.
pub fn derivation_table(k: usize) -> Table {
    let k = k.clamp(2, 8);
    let initial = &INDEX_ORDER[..k];
    let targets = &INDEX_ORDER[k..];
    let mut rows: Vec<(Entry, Vec<Entry>)> = initial
        .iter()
        .map(|&i| (Entry::Char(i.to_ascii_uppercase()), Vec::new()))
        .collect();
    for &t in targets {
        let mut out = [0u8; 8];
        if translation_symbols(initial, t, &mut out[..k]).is_ok() {
            for (row, &v) in rows.iter_mut().zip(&out[..k]) {
                row.1.push(Entry::Symbol(v));
            }
        }
    }
    Table {
        columns: targets
            .iter()
            .map(|&t| Entry::Char(t.to_ascii_uppercase()))
            .collect(),
        rows,
    }
}

/// Costs 1,024 small residue steps. The booklet's checksum table (its
/// pages 15 and 16): for each leading pair, in the booklet's order, the
/// 13 characters it selects.
pub fn checksum_rows() -> Vec<(String, String)> {
    let mut order: Vec<u8> = BOOK.to_vec();
    order.sort_unstable();
    let mut out = Vec::with_capacity(1024);
    for &a in &order {
        for &b in &order {
            let row = checksum_table(val(a), val(b));
            out.push((
                format!("{}{}", char::from(a), char::from(b)),
                row.iter().map(|&v| char::from(up(v))).collect(),
            ));
        }
    }
    out
}

/// Draws `t` with its heads at (x, y), cells of `cw` by `ch`.
pub(super) fn draw_table(p: &mut Canvas, x: f32, y: f32, cw: f32, ch: f32, size: f32, t: &Table) {
    fn put(p: &mut Canvas, g: (f32, f32, f32, f32, f32), e: Entry) {
        match e {
            // A table is read, not handwritten: no slashes.
            Entry::Char(c) => p.raw(
                g.0 + (g.2 - 0.6 * g.4) / 2.0,
                g.1 + (g.3 - g.4) / 2.0,
                g.4,
                "F3",
                &[c],
            ),
            Entry::Symbol(v) => p.glyph(g.0, g.1, g.2, g.3, g.4, v),
        }
    }
    p.fill(x, y, cw * (t.columns.len() + 1) as f32, ch, GREY);
    for (j, &e) in t.columns.iter().enumerate() {
        put(p, (x + (j + 1) as f32 * cw, y, cw, ch, size), e);
    }
    for (i, (head, row)) in t.rows.iter().enumerate() {
        let ry = y + (i + 1) as f32 * ch;
        p.fill(x, ry, cw, ch, GREY);
        put(p, (x, ry, cw, ch, size), *head);
        for (j, &e) in row.iter().enumerate() {
            put(p, (x + (j + 1) as f32 * cw, ry, cw, ch, size), e);
        }
    }
    let (w, h) = (
        cw * (t.columns.len() + 1) as f32,
        ch * (t.rows.len() + 1) as f32,
    );
    p.frame(x, y, w, h, 0.4, 0.3);
    p.line(x + cw, y, x + cw, y + h, 0.4, 0.3);
    p.line(x, y + ch, x + w, y + ch, 0.4, 0.3);
}

/// The booklet's four principal tables on one page.
pub(super) fn principal_page() -> Canvas {
    let mut p = Canvas::portrait();
    p.sans(MARGIN, MARGIN, 18.0, true, EN.pdf_c32_tables);
    let tables = principal_tables();
    let names = [
        EN.pdf_c32_addition,
        EN.pdf_c32_translation_table,
        EN.pdf_c32_recovery,
        EN.pdf_c32_fusion,
    ];
    for (i, (t, name)) in tables.iter().zip(names).enumerate() {
        let x = MARGIN + (i % 2) as f32 * 256.0;
        let y = 100.0 + (i / 2) as f32 * 300.0;
        p.sans(x, y - 14.0, 9.0, true, name);
        draw_table(&mut p, x, y, 7.1, 8.0, 5.5, t);
    }
    p.footer();
    p
}

/// The checksum table on two pages, seven columns each.
pub(super) fn checksum_table_pages() -> Vec<Canvas> {
    let rows = checksum_rows();
    let mut out = Vec::new();
    for (n, chunk) in rows.chunks(512).enumerate() {
        let mut p = Canvas::portrait();
        p.sans(
            MARGIN,
            MARGIN,
            14.0,
            true,
            &fill(EN.pdf_c32_checksum_table, &[&(n + 1).to_string(), "2"]),
        );
        for (i, (key, row)) in chunk.iter().enumerate() {
            let (col, r) = (i / 74, i % 74);
            p.mono(
                MARGIN + col as f32 * 71.0,
                80.0 + r as f32 * 9.0,
                7.0,
                &format!("{key} {row}"),
            );
        }
        p.footer();
        out.push(p);
    }
    out
}
