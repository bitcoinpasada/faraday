//! The open cell's working (`docs/CODEX32.md` §7.4): its name and the lines that work it out,
//! as a dialog over the flow. Every value is read from the kept worksheet; opening it computes
//! nothing (A30). `main`'s `codex32/screen.rs` `cell_sheet`.

use faraday_bip::codex32::SYMBOL_GLYPHS;
use faraday_keys::{Reveal, WorkSet};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, Head, SheetModel};
use faraday_organisms::{BODY_M, ButtonModel, ButtonsModel, FlowText, Offered, Shown, Style};
use faraday_port::values::Anchor;
use faraday_present::worksheet::char_of;
use faraday_strings::EN;
use faraday_text::secret::SecretText;
use faraday_text::{Num, Text};

use crate::Press;
use crate::make::Make;
use crate::types::Cell;

/// The working's scroll.
pub(crate) const CELL: Anchor = Anchor {
    scope: "codex_shares.Cell",
    n: 0,
};

fn num(v: impl Into<usize>) -> Num {
    Text::num(v.into() as u64)
}

/// The dot a box with no character yet shows.
fn dot() -> Text {
    Text::of("\u{b7}")
}

/// One character as text.
fn letter(c: char) -> Text {
    let mut out = Text::with_room(4);
    out.push(c);
    out
}

/// A share index as the capital letter the booklet writes it with.
fn upper(index: u8) -> Text {
    letter(char::from(index.to_ascii_uppercase()))
}

/// Symbol `v` of the booklet's second alphabet, drawn as its glyph (§7.2).
fn glyph(v: u8) -> Text {
    letter(SYMBOL_GLYPHS[usize::from(v & 31)])
}

fn digits(bits: &[u8]) -> Text {
    let mut out = Text::with_room(bits.len());
    for &b in bits {
        out.push_str(&num(b));
    }
    out
}

/// The sheet over the flow, where a cell's working is open.
pub(crate) fn dialog<'s>(m: &'s Make) -> Option<DialogModel<'s, Press>> {
    let (Some(cell), Some(work)) = (m.cell(), m.work()) else {
        return None;
    };
    let button = |label: &'static str, style, press| ButtonModel {
        label: Shown::plain(label),
        style,
        offered: Offered::Yes(press),
        chosen: false,
        icon: None,
    };
    // The characters, rolls and bits a cell is worked from are a share's.
    let body = m
        .cell_lines()
        .iter()
        .map(|l| {
            Block::Para(FlowText {
                runs: vec![(faraday_present::reveal::or_masked(None, l), false)],
                role: BODY_M,
            })
        })
        .collect();
    Some(DialogModel {
        sheet: SheetModel {
            head: Some(Head {
                icon: faraday_organisms::Icon::Info.into(),
                tone: faraday_organisms::Role::Primary.paint(),
                title: Shown::made(cell_name(work, cell)),
            }),
            body: Content(body),
            foot: ButtonsModel::row(vec![
                button(EN.codex32_previous, Style::Tonal, Press::CellStep(-1)),
                button(EN.codex32_next, Style::Tonal, Press::CellStep(1)),
                button(EN.codex32_done_button, Style::Filled, Press::CellClose),
            ]),
            beside: Some(Press::CellClose),
            close: faraday_organisms::Close::Press(Press::CellClose),
            scroll: CELL,
        },
        want: 0.0,
    })
}

fn cell_name(work: &WorkSet, cell: Cell) -> Text {
    let at = |sheet: u8, j: usize, i: u8, sum: bool| {
        work.worksheet(usize::from(sheet), Reveal::PaperForm)
            .map_or(
                0,
                |s| if sum { s.sum_box(j) } else { s.lookup_box(j) } + usize::from(i),
            )
    };
    match cell {
        Cell::Given { b, .. } => Text::fill(EN.codex32_cell_box, &[&num(b)]),
        Cell::Hrp { i, .. } => Text::fill(EN.codex32_cell_ms, &[&num(usize::from(i) + 4)]),
        Cell::Sum { sheet, j, i } => Text::fill(
            EN.codex32_cell_sum,
            &[
                &num(at(sheet, usize::from(j), i, true)),
                &num(usize::from(j) + 1),
            ],
        ),
        Cell::Lookup { sheet, j, i } => Text::fill(
            EN.codex32_cell_lookup,
            &[
                &num(at(sheet, usize::from(j), i, false)),
                &num(usize::from(j) + 1),
            ],
        ),
        Cell::Symbol { .. } => Text::of(EN.codex32_translation_symbols),
        Cell::Translated { b, .. } | Cell::TSum { b, .. } => {
            Text::fill(EN.codex32_cell_box, &[&num(b)])
        }
    }
}

/// "Sum row 4, box 38: 3": a cell named so it can be found on paper.
fn named(row: &str, b: usize, v: Option<u8>) -> Text {
    Text::fill(
        EN.codex32_named_cell,
        &[row, &num(b), &v.map_or_else(dot, |v| letter(char_of(v)))],
    )
}

/// The lines of the working open, held by the flow as long as the cell is.
pub(crate) fn lines(m: &Make) -> Vec<SecretText> {
    let (Some(cell), Some(work)) = (m.cell(), m.work()) else {
        return Vec::new();
    };
    working(m, work, cell)
        .iter()
        .map(|l| SecretText::of(l))
        .collect()
}

/// The working of `cell` as lines: its inputs, each naming its own
/// cell, and the rule (§7.4). Read from the kept worksheet: opening it
/// computes nothing.
fn working(m: &Make, work: &WorkSet, cell: Cell) -> Vec<Text> {
    match cell {
        Cell::Given { sheet, b } => given_working(m, work, usize::from(sheet), usize::from(b)),
        Cell::Hrp { sheet, .. } => {
            let row: Text = work
                .worksheet(usize::from(sheet), Reveal::PaperForm)
                .map(|s| s.hrp_row().iter().map(|&v| char_of(v)).collect())
                .unwrap_or_default();
            vec![Text::of(EN.codex32_ms_residue), row]
        }
        Cell::Sum { sheet, j, i } => {
            sum_working(work, usize::from(sheet), usize::from(j), usize::from(i))
        }
        Cell::Lookup { sheet, j, i } => {
            lookup_working(work, usize::from(sheet), usize::from(j), usize::from(i))
        }
        Cell::Symbol { sheet, i } => symbol_working(work, usize::from(sheet), usize::from(i)),
        Cell::Translated { sheet, i, b } => {
            let Some(ts) = work.live_translation(usize::from(sheet), Reveal::PaperForm) else {
                return Vec::new();
            };
            let (i, b) = (usize::from(i), usize::from(b));
            let sym = &glyph(ts.symbol(i));
            let input = upper(ts.input_index(i));
            let show = |v: Option<u8>| v.map_or_else(dot, |v| letter(char_of(v)));
            let mut out = vec![Text::fill(
                EN.codex32_translated_is,
                &[
                    &input,
                    &num(b),
                    &show(ts.given_cell(i, b)),
                    sym,
                    &show(ts.translated_cell(i, b)),
                ],
            )];
            out.push(Text::fill(EN.codex32_wheel_set_to, &[sym]));
            out.extend(symbol_working(work, usize::from(sheet), i));
            out
        }
        Cell::TSum { sheet, b } => {
            let Some(ts) = work.live_translation(usize::from(sheet), Reveal::PaperForm) else {
                return Vec::new();
            };
            let b = usize::from(b);
            let parts: Vec<Text> = (0..ts.threshold())
                .map(|i| {
                    ts.translated_cell(i, b)
                        .map_or_else(dot, |v| letter(char_of(v)))
                })
                .collect();
            let sum = ts.sum_cell(b).map_or_else(dot, |v| letter(char_of(v)));
            vec![
                Text::fill(EN.codex32_sum_is, &[&Text::joined(&parts, " + "), &sum]),
                Text::of(EN.codex32_addition_wheel),
            ]
        }
    }
}

/// A given box's working: the header as chosen, a data character's dice
/// rows and path (or "Typed"), a checksum character worked from below.
fn given_working(m: &Make, work: &WorkSet, share: usize, b: usize) -> Vec<Text> {
    let Some(sh) = work.worksheet(share, Reveal::PaperForm) else {
        return Vec::new();
    };
    let v = sh.symbol(b).map_or_else(dot, |v| letter(char_of(v)));
    match b {
        4 => vec![Text::fill(EN.codex32_header_threshold, &[&v])],
        5..=8 => vec![Text::fill(EN.codex32_header_identifier, &[&m.identifier()])],
        9 => vec![Text::fill(EN.codex32_header_index, &[&v])],
        _ if b <= sh.last_data_box() => match m.made_of(share, b - 10) {
            Some(made) if made.typed() => vec![Text::of(EN.codex32_typed)],
            Some(made) => {
                let mut out: Vec<Text> = made
                    .rows()
                    .iter()
                    .map(|r| {
                        let die = num(usize::from(r.die) + 1);
                        match r.bit() {
                            Some(bit) => Text::fill(
                                EN.codex32_die_row,
                                &[&die, &num(r.first), &num(r.second), &num(bit)],
                            ),
                            None => Text::fill(
                                EN.codex32_die_equal,
                                &[&die, &num(r.first), &num(r.second)],
                            ),
                        }
                    })
                    .collect();
                let bits = digits(&made.bits());
                out.push(Text::fill(
                    EN.codex32_path_leaf,
                    &[&bits, &num(made.value()), &letter(char_of(made.value()))],
                ));
                out
            }
            None => Vec::new(),
        },
        _ => {
            // Worked from below: the first sum row that holds this column
            // takes the character, with the lookup row above it.
            let steps = sh.steps();
            let len = sh.checksum_len();
            let Some(j) = (1..=steps).find(|&j| (sh.sum_box(j)..sh.sum_box(j) + len).contains(&b))
            else {
                return Vec::new();
            };
            let below = sh.sum_cell(j, b - sh.sum_box(j));
            let look = sh.lookup_cell(j - 1, b - sh.lookup_box(j - 1));
            let row = |n: usize| Text::fill(EN.codex32_row_sum, &[&num(n + 1)]);
            let lrow = Text::fill(EN.codex32_row_lookup, &[&num(j)]);
            vec![
                named(&row(j), b, below),
                named(&lrow, b, look),
                Text::fill(EN.codex32_this_is, &[&v]),
                Text::of(EN.codex32_worked_from_below),
            ]
        }
    }
}

/// A sum cell's working: the cell above (or the string's character) and
/// the lookup cell, added; the final row against what it must read.
fn sum_working(work: &WorkSet, share: usize, j: usize, i: usize) -> Vec<Text> {
    let Some(sh) = work.worksheet(share, Reveal::PaperForm) else {
        return Vec::new();
    };
    let b = sh.sum_box(j) + i;
    let this = sh.sum_cell(j, i);
    let mut out = Vec::new();
    if j == 0 {
        out.push(named(EN.codex32_row_string, b, sh.symbol(b)));
        out.push(named(EN.codex32_row_ms, b, sh.hrp_row().get(i).copied()));
    } else {
        let w = sh.step_width(j - 1);
        let above = if i + w < sh.checksum_len() {
            named(
                &Text::fill(EN.codex32_row_sum, &[&num(j)]),
                b,
                sh.sum_cell(j - 1, i + w),
            )
        } else {
            named(EN.codex32_row_string, b, sh.symbol(b))
        };
        out.push(above);
        out.push(named(
            &Text::fill(EN.codex32_row_lookup, &[&num(j)]),
            b,
            sh.lookup_cell(j - 1, i),
        ));
    }
    out.push(Text::fill(
        EN.codex32_this_is,
        &[&this.map_or_else(dot, |v| letter(char_of(v)))],
    ));
    out.push(Text::of(EN.codex32_addition_wheel));
    if j == sh.steps() {
        let want = letter(char::to_ascii_uppercase(&char_of(sh.target()[i])));
        let holds = this == Some(sh.target()[i]);
        out.push(Text::fill(
            if holds {
                EN.codex32_should_read_does
            } else {
                EN.codex32_should_read_not
            },
            &[&want],
        ));
    }
    out
}

/// A lookup cell's working: the leading pair of the sum row above that
/// selects the checksum table's row, and that row, this cell marked.
fn lookup_working(work: &WorkSet, share: usize, j: usize, i: usize) -> Vec<Text> {
    let Some(sh) = work.worksheet(share, Reveal::PaperForm) else {
        return Vec::new();
    };
    let w = sh.step_width(j);
    let lead: Vec<Text> = (0..w)
        .map(|n| {
            sh.sum_cell(j, n)
                .map_or_else(dot, |v| Text::from_char_uppercase(char_of(v)))
        })
        .collect();
    let lead = Text::joined(&lead, " ");
    let row: Vec<Text> = (0..sh.checksum_len())
        .map(|n| {
            let c = sh
                .lookup_cell(j, n)
                .map_or_else(dot, |v| letter(char_of(v)));
            if n == i {
                Text::fill("[{}]", &[&*c])
            } else {
                c
            }
        })
        .collect();
    vec![
        Text::fill(EN.codex32_sum_starts, &[&num(j + 1), &lead]),
        Text::fill(
            EN.codex32_table_row,
            &[&lead, &num(i + 1), &num(sh.checksum_len())],
        ),
        Text::joined(&row, " "),
    ]
}

/// A translation symbol: its value and name, and the pair symbols it is
/// the fusion of (§7.3).
fn symbol_working(work: &WorkSet, sheet: usize, i: usize) -> Vec<Text> {
    let Some(ts) = work.live_translation(sheet, Reveal::PaperForm) else {
        return Vec::new();
    };
    let v = ts.symbol(i);
    let mut out = vec![Text::fill(EN.codex32_symbol_value, &[&glyph(v), &num(v)])];
    let pairs: Vec<Text> = (0..ts.threshold())
        .filter(|&j| j != i)
        .map(|j| glyph(ts.pair(i, j)))
        .collect();
    let kind = if ts.is_recovery() {
        EN.codex32_recovery_symbols
    } else {
        EN.codex32_pair_symbols
    };
    out.push(Text::fill(
        EN.codex32_fused_from,
        &[kind, &Text::joined(&pairs, " × ")],
    ));
    out
}
