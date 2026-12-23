//! The word molecules: a grid of numbered word cells with the pills that offer the words a
//! typed prefix can become, and a seed's words listed in columns (04 §12.1, 09 §3.2).

use faraday_atoms::field::FieldAt;
use faraday_atoms::{Offered, Pressed, Shown, Ui};
use faraday_tokens::dims::{
    BODY_L, BODY_M, BODY_S, FIELD_EDGE, FIELD_EDGE_ACTIVE, GAP, GRID, LABEL_S, PAD, SHAPE_S, TAG_H,
    TOUCH,
};
use faraday_tokens::palette::{Paint, Role};
use faraday_tokens::type_roles::TypeRole;

/// How a grid of cells is set; on a small panel both are three to the row, each word cut to its
/// cell, under the word being typed, which stands whole over them with its pills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// A Latin list's words as typed: four to the row, each word as long as it is.
    Typed,
    /// The words taken on a list's own keyboard: six to the row, each cut to its cell.
    Keyed,
}

/// The tone a cell's word is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// A word taken.
    Taken,
    /// The word being typed.
    Typing,
    /// A word the list does not hold.
    Wrong,
}

/// Where a press on a cell's word lands: the places between its characters, kept for the
/// grid's press, which places the caret there (`docs/TEXT-CURSOR.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Places {
    /// Between each of the word's characters, the first at `first` of the text.
    Chars {
        /// The index in the text of the word's first character.
        first: usize,
    },
    /// At the word's start and its end, the start at `first` of the text.
    Ends {
        /// The index in the text of the word's first character.
        first: usize,
    },
    /// At the word's end alone, at `index` of the text.
    End {
        /// The index in the text of the word's end.
        index: usize,
    },
}

/// One cell of the grid.
pub struct WordCell<'s> {
    /// The word as it is shown: bullets where it is hidden; empty where the cell holds none.
    pub word: Shown<'s>,
    /// The tone it is drawn in.
    pub tone: Tone,
    /// The caret stands in this cell, before the character of the word at this index (the
    /// word's length for its end).
    pub caret: Option<usize>,
    /// Where a press on it lands.
    pub places: Places,
}

/// The words a typed prefix can still become, each a pill that takes it when pressed.
pub struct Pill<'s, A> {
    /// The word.
    pub word: Shown<'s>,
    /// What a press on it does: a word's pill, so the press itself (V11).
    pub press: A,
}

/// A seed's word in the list, with its place and its SeedQR number.
pub struct Listed<'s> {
    /// The word.
    pub word: Shown<'s>,
    /// Its number in the SeedQR; empty for none.
    pub number: Shown<'s>,
}

/// A grid of word cells with the pills of the word being typed, words as pills alone, or a seed's
/// words in columns.
pub enum WordGridModel<'s, A> {
    /// Numbered cells, as many as `boxes`; the cell the typing goes to is `current`.
    Cells {
        /// How the cells are arranged.
        layout: Layout,
        /// How many numbered cells are drawn.
        boxes: usize,
        /// The words typed so far, one per cell.
        cells: Vec<WordCell<'s>>,
        /// The cell typing goes to; its edge is the focused one.
        current: usize,
        /// Where a press on a box with no word puts the caret: the index of the text's end.
        end: usize,
        /// What a press on a cell does: it places the caret there; none where the grid takes
        /// no press.
        offered: Offered<A>,
        /// The line one gap under the grid that says no real seed is typed here; empty for none.
        never: Shown<'s>,
        /// The name of the cell typing goes to ("Word 3"), over the word on a small panel.
        head: Shown<'s>,
        /// The words the one being typed can become, a pill each that takes it when pressed;
        /// empty where there is none.
        pills: Vec<Pill<'s, A>>,
        /// How a key typed in the grid becomes a press (04 §12.6.7).
        keys: faraday_atoms::KeyFn<A>,
    },
    /// Words, a pill each, or `line` where there is none.
    Pills {
        /// What it says where `words` is empty.
        line: Shown<'s>,
        /// The line over the pills that says to press one; empty for none.
        hint: Shown<'s>,
        /// The pills.
        words: Vec<Pill<'s, A>>,
    },
    /// The seed's words in columns, four to the row, two on a small panel.
    Listed(Vec<Listed<'s>>),
}

/// The measures of a grid's cells: columns, the gap between them, their height, the insets of the
/// number and of the word from the cell's left edge, and the room the word is cut to (`None`: as
/// long as it is).
struct Cut {
    cols: usize,
    gap: f32,
    cell_h: f32,
    num_x: f32,
    text_x: f32,
    face: TypeRole,
    over: Option<f32>,
}

impl Cut {
    fn of(layout: Layout, compact: bool) -> Cut {
        let keyed = Cut {
            cols: 6,
            gap: GRID,
            cell_h: 36.0,
            num_x: 8.0,
            text_x: 30.0,
            face: BODY_M.mono(),
            over: Some(36.0),
        };
        match layout {
            // The panel's narrow cells: smaller words, nearer their number.
            _ if compact => Cut {
                cols: 3,
                text_x: 24.0,
                face: BODY_S.mono(),
                over: Some(28.0),
                ..keyed
            },
            Layout::Typed => Cut {
                cols: 4,
                gap: 10.0,
                cell_h: 38.0,
                num_x: 10.0,
                text_x: 36.0,
                over: None,
                ..keyed
            },
            Layout::Keyed => keyed,
        }
    }
}

/// A word cell's edge at (x, y, w, h): outline-variant, or, on the cell typing goes to,
/// Material's focused field indicator, primary and thicker.
fn cell_edge<A: Pressed>(ui: &mut Ui<'_, A>, (x, y, w, h): (f32, f32, f32, f32), current: bool) {
    let (edge, width) = if current {
        (Role::Primary, FIELD_EDGE_ACTIVE)
    } else {
        (Role::OutlineVariant, FIELD_EDGE)
    };
    let rect = ui.rect(x, y, w, h);
    let color = ui.col(Paint::from(edge));
    let f = ui.f;
    ui.c.stroke_rounded_rect(rect, SHAPE_S * f, width * f, color);
}

/// The places a press on a cell can land, `cols` from (x, y) in design units, the first at text
/// index `first`, kept for `press`.
fn edges<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, h): (f32, f32, f32),
    (first, cols): (usize, &[f32]),
    press: &A,
) {
    let edges = cols.iter().map(|c| ui.px(x + c + ui.ox)).collect();
    let band = (ui.py(y), ui.px(y + h + ui.oy) + ui.oy_px);
    ui.fields.push(FieldAt {
        action: press.clone(),
        first,
        edges,
        band: Some(band),
        keys: faraday_atoms::KeyFn::root(faraday_atoms::Typing::Private),
        reach: None,
        caret: None,
    });
}

/// Draws the model from (x, y), `w` wide. Returns its height.
pub fn draw<A: Pressed>(
    m: &WordGridModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    match m {
        WordGridModel::Cells { .. } => cells(m, ui, (x, y, w)),
        WordGridModel::Pills { line, hint, words } => pills(ui, (x, y, w), (line, hint), words),
        WordGridModel::Listed(words) => listed(ui, (x, y, w), words),
    }
}

/// The grid of cells and the pills of the word being typed: under the grid, or on a small panel
/// over it, under the word itself, so that both stand above the on-screen keyboard.
fn cells<A: Pressed>(
    m: &WordGridModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let WordGridModel::Cells {
        layout,
        boxes,
        cells,
        current,
        end,
        offered,
        never,
        head,
        pills: words,
        keys,
    } = m
    else {
        return 0.0;
    };
    let compact = ui.compact;
    let cut = Cut::of(*layout, compact);
    let cellw = (w - (cut.cols - 1) as f32 * cut.gap) / cut.cols as f32;
    let pitch = TOUCH;
    let press = ui.offered(offered, |_, press, _| press);
    let before = ui.fields.len();
    let typing = cells.iter().any(|c| c.caret.is_some());
    let mut cy = y;
    if compact {
        cy += typed_head(ui, (x, y, w), head, cells.get(*current), press.as_ref());
        cy += candidates(ui, (x, cy, w), words, typing) + PAD;
    }
    let grid = cy;
    for k in 0..*boxes {
        let cx = x + (k % cut.cols) as f32 * (cellw + cut.gap);
        let cy = grid + (k / cut.cols) as f32 * pitch;
        // Each cell pressed in the whole of its place, a touch target.
        if let Some(a) = &press {
            ui.press_box(
                cx - cut.gap / 2.0,
                cy - (pitch - cut.cell_h) / 2.0,
                cellw + cut.gap,
                pitch,
                a.clone(),
            );
        }
        let cell_h = cut.cell_h;
        ui.fill(cx, cy, cellw, cell_h, 8.0, Role::SurfaceContainerHighest);
        cell_edge(ui, (cx, cy, cellw, cell_h), k == *current);
        ui.text_mid_as(
            (cx + cut.num_x, cy, cell_h),
            LABEL_S.regular(),
            Role::OnSurfaceVariant,
            &(k + 1).to_string(),
        );
        let noted = ui.fields.len();
        if let Some(cell) = cells.get(k) {
            cell_word(
                ui,
                (cx + cut.text_x, cy, cell_h),
                (cut.face, cut.over.map(|o| cellw - o)),
                cell,
                // The panel's caret is in the word over the cells.
                cell.caret.filter(|_| !compact),
                press.as_ref(),
            );
        } else if let Some(a) = &press {
            edges(ui, (cx + cut.text_x, cy, cell_h), (*end, &[0.0]), a);
        }
        // A press anywhere in a box is that box's.
        let half = cut.gap / 2.0;
        let reach = (ui.px(cx - half + ui.ox), ui.px(cx + cellw + half + ui.ox));
        for f in &mut ui.fields[noted..] {
            f.reach = Some(reach);
        }
    }
    let rows_h = boxes.div_ceil(cut.cols) as f32 * pitch;
    cy = grid + rows_h;
    if !never.as_str().is_empty() {
        cy += ui.showing(never, |ui| {
            ui.wrap_as((x, cy, w), BODY_M, Role::Warning, never.as_str())
        }) + GAP;
    }
    if !compact {
        cy += candidates(ui, (x, cy, w), words, typing);
    }
    for f in &mut ui.fields[before..] {
        f.keys = keys.clone();
    }
    if let (Some(a), true) = (&press, typing) {
        ui.typing_here(a.clone(), keys.clone());
    }
    cy - y
}

/// The word being typed on a small panel, whole, after the name of its cell, with the caret.
/// Returns the height.
fn typed_head<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    head: &Shown<'_>,
    cell: Option<&WordCell<'_>>,
    press: Option<&A>,
) -> f32 {
    let h = TOUCH;
    if let Some(a) = press {
        // As tall as a pill, and grown to a touch target as one is: a box of the whole row would
        // cut the pills' targets under it.
        ui.press_box(x, y + (h - TAG_H) / 2.0, w, TAG_H, a.clone());
    }
    let named = ui.text_mid_as((x, y, h), BODY_S, Role::OnSurfaceVariant, head.as_str());
    if let Some(cell) = cell {
        let at = (x + named + GAP, y, h);
        cell_word(ui, at, (BODY_L.mono(), None), cell, cell.caret, press);
    }
    h
}

/// One cell's word at (x, y), `h` tall, in `face` and cut to `room`, its caret and the places a
/// press on it can land.
fn cell_word<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, h): (f32, f32, f32),
    (face, room): (TypeRole, Option<f32>),
    cell: &WordCell<'_>,
    caret: Option<usize>,
    press: Option<&A>,
) {
    ui.showing(&cell.word, |ui| {
        let ink = match cell.tone {
            Tone::Taken => Role::OnSurface,
            Tone::Typing => Role::Primary,
            Tone::Wrong => Role::Error,
        };
        let full = cell.word.as_str();
        let word = match room {
            None => faraday_text::Text::of(full),
            Some(room) => ui.fit_as(face, full, room),
        };
        let tw = if word.is_empty() {
            0.0
        } else {
            ui.text_mid_as((x, y, h), face, ink, &word)
        };
        let edge = |ui: &Ui<'_, A>, j: usize| {
            let b = word.char_indices().nth(j).map_or(word.len(), |(b, _)| b);
            ui.measure_as(face, &word[..b])
        };
        let left = press.is_some_and(|a| ui.is_left(a));
        if let Some(at) = caret.filter(|_| !left) {
            let at_x = if at >= word.chars().count() {
                tw
            } else {
                edge(ui, at)
            };
            ui.caret(x + 1.0 + at_x, y + (h - 18.0) / 2.0, 18.0);
        }
        if let Some(a) = press {
            match cell.places {
                Places::Chars { first } => {
                    let cols: Vec<f32> = (0..=word.chars().count()).map(|j| edge(ui, j)).collect();
                    edges(ui, (x, y, h), (first, &cols), a);
                }
                Places::Ends { first } => edges(ui, (x, y, h), (first, &[0.0, tw]), a),
                Places::End { index } => edges(ui, (x, y, h), (index, &[tw]), a),
            }
        }
    });
}

/// What the word being typed can become: its pills, one empty row where there is none, so that
/// nothing under them moves as the first is typed. While `typing` they are part of the field
/// typing goes to, kept above the on-screen keyboard with it.
fn candidates<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    words: &[Pill<'_, A>],
    typing: bool,
) -> f32 {
    // Pressed again and again with the keyboard up: each row is a touch target tall.
    let row = ui.touch;
    let h = pill_rows(ui, (x, y, w), words, (row, (row - TAG_H) / 2.0));
    if typing {
        ui.note_focus(x, y, w, h);
    }
    h
}

/// Words as pills under a line saying to press one, or the line that says there is none.
fn pills<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    (line, hint): (&Shown<'_>, &Shown<'_>),
    words: &[Pill<'_, A>],
) -> f32 {
    let mut cy = y;
    if words.is_empty() {
        ui.text_mid_as((x, cy, 30.0), BODY_S, Role::OnSurfaceVariant, line.as_str());
        return 34.0;
    }
    if !hint.as_str().is_empty() {
        ui.text_as(x, cy, BODY_S, Role::OnSurfaceVariant, hint.as_str());
        cy += ui.advance_as(BODY_S, 22.0);
    }
    cy + pill_rows(ui, (x, cy, w), words, (32.0, 0.0)) + 4.0 - y
}

/// The rows of pills, each `row` tall with its pills `inset` from its top, wrapping at `w`: at
/// least one row's height.
fn pill_rows<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    words: &[Pill<'_, A>],
    (row, inset): (f32, f32),
) -> f32 {
    // The candidates over the keys keep their size, as the keys do (`docs/TEXT-SIZE.md` §3).
    ui.fixed_text(|ui| {
        let mut cy = y;
        let mut bx = x;
        for p in words {
            ui.showing(&p.word, |ui| {
                let bw = ui.measure_as(BODY_M.mono(), p.word.as_str()) + 24.0;
                if bx > x && bx + bw > x + w {
                    bx = x;
                    cy += row;
                }
                bx += ui.word_pill(bx, cy + inset, p.word.as_str(), p.press.clone()) + 6.0;
            });
        }
        cy + row - y
    })
}

/// A seed's words, each with its place in the list and its SeedQR number, in four columns, two
/// on a small panel. Returns the height.
fn listed<A: Pressed>(ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32), words: &[Listed<'_>]) -> f32 {
    let cols = if ui.compact { 2 } else { 4 };
    let colw = w / cols as f32;
    let rows = words.len().div_ceil(cols);
    for (i, wd) in words.iter().enumerate() {
        let cx = x + (i / rows) as f32 * colw;
        let ry = y + (i % rows) as f32 * 26.0;
        ui.text_as(
            cx,
            ry,
            BODY_S,
            Role::OnSurfaceVariant,
            &format!("{:>2}", i + 1),
        );
        ui.showing(&wd.word, |ui| {
            ui.showing(&wd.number, |ui| {
                if ui.compact {
                    ui.text_as(
                        cx + 20.0,
                        ry,
                        BODY_S.mono(),
                        Role::OnSurface,
                        wd.word.as_str(),
                    );
                    ui.text_right_as(
                        (cx + colw - 8.0, ry - 3.0, 20.0),
                        LABEL_S.mono(),
                        Role::OnSurfaceVariant,
                        wd.number.as_str(),
                    );
                } else {
                    ui.text_as(
                        cx + 26.0,
                        ry,
                        BODY_M.mono(),
                        Role::OnSurface,
                        wd.word.as_str(),
                    );
                    ui.text_as(
                        cx + 104.0,
                        ry,
                        BODY_S.mono(),
                        Role::OnSurfaceVariant,
                        wd.number.as_str(),
                    );
                }
            });
        });
    }
    rows as f32 * 26.0 + 16.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas};
    use faraday_atoms::{MotionStore, Theme};

    fn typed(press: Offered<P>) -> WordGridModel<'static, P> {
        let cell = |w: &'static str, first: usize, caret: Option<usize>| WordCell {
            word: Shown::plain(w),
            tone: Tone::Taken,
            caret,
            places: Places::Chars { first },
        };
        WordGridModel::Cells {
            layout: Layout::Typed,
            boxes: 12,
            cells: vec![cell("abandon", 0, None), cell("ability", 8, Some(3))],
            current: 1,
            end: 15,
            offered: press,
            never: Shown::plain(""),
            head: Shown::plain("Word 2"),
            pills: Vec::new(),
            keys: faraday_atoms::KeyFn::root(faraday_atoms::Typing::Private),
        }
    }

    /// Invariant: A grid of word cells takes a press over each of its cells, kept with the places between the word's characters so that the press puts the caret there, a cell with no word being the end of the text, and takes none where the grid is not offered.
    /// Regression: A press on a word cell places no caret, or lands at the cell's start whatever character was pressed, or a press on an empty cell goes to the word nearest it, or a grid not offered still takes presses.
    /// Owner: kit
    #[test]
    fn a_press_on_a_word_cell_is_kept_with_the_places_between_its_characters() {
        let run = |offered: Offered<P>| {
            let mut c = canvas(160);
            let mut store = MotionStore::new();
            let pointer = at_rest(None);
            let mut ui: Ui<'_, P> =
                Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
            draw(&typed(offered), &mut ui, (0.0, 0.0, 400.0));
            // Each cell's first place in the typed text and the edges between its characters.
            let places: Vec<(usize, Vec<i32>)> = ui
                .fields
                .iter()
                .map(|f| (f.first, f.edges.clone()))
                .collect();
            (ui.finish().hits.len(), places)
        };
        let (hits, places) = run(Offered::Yes(P(1)));
        assert_eq!(hits, 12);
        // "abandon" from the start and "ability" from the eighth place: seven characters each,
        // so eight places, left to right. Each box with no word is the end of the text.
        let (words, empty) = places.split_at(2);
        assert_eq!(words.iter().map(|p| p.0).collect::<Vec<_>>(), [0, 8]);
        assert_eq!(empty.len(), 10);
        assert!(
            empty
                .iter()
                .all(|(at, edges)| *at == 15 && edges.len() == 1)
        );
        for (_, edges) in words {
            assert_eq!(edges.len(), 8);
            assert!(edges.windows(2).all(|w| w[0] < w[1]), "{edges:?}");
        }
        assert_eq!(run(Offered::No), (0, Vec::new()));
    }

    /// Invariant: A press anywhere in a box puts the caret in that box's word, also where the end of the word in the next box is nearer.
    /// Regression: The nearest edge across took the press, so one at an empty box's left edge went to the end of the word before it.
    /// Owner: kit
    #[test]
    fn a_press_in_a_box_is_that_boxs() {
        let mut c = canvas(160);
        let mut store = MotionStore::new();
        let pointer = at_rest(None);
        let mut ui: Ui<'_, P> = Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
        let mut model = typed(Offered::Yes(P(9)));
        if let WordGridModel::Cells { keys, .. } = &mut model {
            *keys =
                faraday_atoms::KeyFn::root(faraday_atoms::Typing::Private).placed(|p| P(p.to as _));
        }
        draw(&model, &mut ui, (0.0, 0.0, 400.0));
        let out = ui.finish();
        let boxes: Vec<_> = out.hits.iter().map(|h| h.rect).collect();
        // The left and right edge of the first three boxes: "abandon", "ability" and an empty one.
        for (n, places) in [(0, 0..=7), (1, 8..=15), (2, 15..=15)] {
            let r = boxes[n];
            for x in [r.x + 1, r.right() - 2] {
                let at = out.place_at(&P(9), (x, r.y + r.h / 2), false);
                let at = at.expect("the grid keeps its caret").0;
                assert!(places.contains(&(at as usize)), "box {n} at {x}: {at}");
            }
        }
    }

    /// Invariant: On a small panel each pill of the word being typed takes its press on a touch target, whatever stands over and under its rows.
    /// Regression: The row of the word above the pills and the cells below cut into them, so on the smallest panels a press beside a pill took the cell and not the word.
    /// Owner: kit
    #[test]
    fn the_panels_pills_are_touch_targets_between_the_word_and_the_cells() {
        const WORDS: [&str; 8] = [
            "access", "accident", "account", "accuse", "achieve", "acid", "acoustic", "acquire",
        ];
        for scale in [0.67_f32, 1.3375] {
            for shown in [1, 5, 8] {
                let mut c = canvas(160);
                let mut store = MotionStore::new();
                let pointer = at_rest(None);
                let mut ui: Ui<'_, P> =
                    Ui::new(&mut c, Theme::default(), scale, &mut store, &pointer, true);
                ui.compact = true;
                // The small panels' touch floor (F188).
                ui.touch = 44.0;
                let mut model = typed(Offered::Yes(P(1)));
                if let WordGridModel::Cells { pills, .. } = &mut model {
                    pills.extend(WORDS.iter().take(shown).map(|w| Pill {
                        word: Shown::plain(*w),
                        press: P(2),
                    }));
                }
                draw(&model, &mut ui, (16.0, 100.0, 327.0));
                let floor = (ui.touch * scale).round() as i32;
                let out = ui.finish();
                let sizes: Vec<_> = out
                    .hits
                    .iter()
                    .filter(|h| h.press == P(2))
                    .map(|h| (h.target.w, h.target.h, h.cut))
                    .collect();
                assert_eq!(sizes.len(), shown);
                // A pixel is lost where a gap is shared, as the touch-target walk allows.
                assert!(
                    sizes
                        .iter()
                        .all(|&(w, h, _)| w + 1 >= floor && h + 1 >= floor),
                    "{shown} pills at {scale}, a floor of {floor}: {sizes:?}"
                );
            }
        }
    }
}
