//! The appearance molecule: Settings' Appearance rows, drawn the same in Faraday and the Starter
//! (09 §3.2; `docs/THEMES.md` §12, §14): Theme as chips, each filled in that theme's own
//! colours, Mode and Contrast as segmented buttons, and the general segmented row.

use faraday_atoms::{Pressed, Shown, Ui};
use faraday_tokens::dims::{
    APPEARANCE_LABEL_GAP, APPEARANCE_LABEL_W, APPEARANCE_ROW_GAP, BODY_M, FILTER_CHIP_H, LABEL_L,
    SEGMENTED_H,
};
use faraday_tokens::palette::Role;

use crate::chips::{self, ChipsModel};

/// One row of segmented choices: the words of each segment, what a press on it sends and which
/// is the chosen one.
pub struct Segments<'s, A> {
    /// The segments, each with its words and press.
    pub items: Vec<(Shown<'s>, A)>,
    /// The index chosen, if any.
    pub chosen: Option<usize>,
}

/// Theme, Mode and Contrast (`docs/THEMES.md` §12).
pub struct AppearanceModel<'s, A> {
    /// The words of the three rows: Theme, Mode and Contrast.
    pub labels: [Shown<'s>; 3],
    /// The theme chips.
    pub themes: ChipsModel<'s, A>,
    /// The Mode segments.
    pub modes: Segments<'s, A>,
    /// The Contrast segments.
    pub contrasts: Segments<'s, A>,
    /// Each row's label in a column (`APPEARANCE_LABEL_W`) with its control beside it, where the
    /// panel is not compact; false, or a compact panel, puts it over the control.
    pub label_beside: bool,
}

/// One labelled row of segmented choices, one of two to five; the label is optional.
pub struct SegmentedRowModel<'s, A> {
    /// The text shown; none draws the segments from the row's top, at its x.
    pub label: Option<Shown<'s>>,
    /// The segments.
    pub segments: Segments<'s, A>,
    /// The label's column, as [`AppearanceModel::label_beside`].
    pub label_beside: bool,
    /// Every choice is drawn dimmed and takes no press (a choice that does not apply while another is off).
    pub dim: bool,
}

/// Where a row's control goes: its x, its width and its top, with the row's label drawn.
fn row_label<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    label_beside: bool,
    label: &Shown<'_>,
    first_line: f32,
) -> (f32, f32, f32) {
    let beside = (label_beside && !ui.compact).then_some(APPEARANCE_LABEL_W);
    ui.showing(label, |ui| match beside {
        // The label level with the control's first line.
        Some(lw) => {
            let at = (x, y, first_line);
            ui.text_mid_as(at, BODY_M, Role::OnSurfaceVariant, label.as_str());
            (x + lw, w - lw, y)
        }
        None => {
            ui.text_as(x, y, BODY_M, Role::OnSurfaceVariant, label.as_str());
            (x, w, y + ui.line_as(BODY_M) + APPEARANCE_LABEL_GAP)
        }
    })
}

/// Draws a row of segmented choices at (x, y, w). Returns its height.
fn segments<A: Pressed>(s: &Segments<'_, A>, ui: &mut Ui<'_, A>, at: (f32, f32, f32)) -> f32 {
    let options: Vec<(&str, A)> = s
        .items
        .iter()
        .map(|(l, a)| (l.as_str(), a.clone()))
        .collect();
    let (x, y, w) = at;
    ui.choices((x, y, w, SEGMENTED_H), LABEL_L.size, &options, s.chosen)
}

/// Draws the rows from (x, y), `w` wide. Returns the height used.
pub fn draw<A: Pressed>(
    m: &AppearanceModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let mut at = y;
    for (i, label) in m.labels.iter().enumerate() {
        if i > 0 {
            at += APPEARANCE_ROW_GAP;
        }
        let line = if i == 0 {
            FILTER_CHIP_H
        } else {
            ui.button_height(SEGMENTED_H)
        };
        let (cx, cw, top) = row_label(ui, (x, at, w), m.label_beside, label, line);
        let used = match i {
            0 => chips::draw(&m.themes, ui, (cx, top, cw)),
            1 => segments(&m.modes, ui, (cx, top, cw)),
            _ => segments(&m.contrasts, ui, (cx, top, cw)),
        };
        at = top + used;
    }
    at - y
}

/// Draws a segmented row from (x, y), `w` wide. Returns the height used.
pub fn draw_segmented_row<A: Pressed>(
    m: &SegmentedRowModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let line = ui.button_height(SEGMENTED_H);
    let (cx, cw, top) = match &m.label {
        Some(label) => row_label(ui, (x, y, w), m.label_beside, label, line),
        None => (x, w, y),
    };
    let used = if m.dim {
        let options: Vec<(&str, A)> = m
            .segments
            .items
            .iter()
            .map(|(l, a)| (l.as_str(), a.clone()))
            .collect();
        let off = vec![true; options.len()];
        ui.choices_with(
            (cx, top, cw, SEGMENTED_H),
            LABEL_L.size,
            &options,
            m.segments.chosen,
            &off,
        )
    } else {
        segments(&m.segments, ui, (cx, top, cw))
    };
    top + used - y
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chips::ThemeChip;
    use faraday_atoms::Theme;
    use faraday_atoms::ui::testing::*;
    use faraday_text::Text;

    fn segs(words: &'static [&'static str], chosen: usize, base: u8) -> Segments<'static, P> {
        Segments {
            items: words
                .iter()
                .enumerate()
                .map(|(i, w)| (Shown::plain(*w), P(base + i as u8)))
                .collect(),
            chosen: Some(chosen),
        }
    }

    /// Invariant: The three rows come one under another and every choice in them takes a press: each theme chip, each mode and each contrast.
    /// Regression: A row of the settings overlaps the next, or one of its choices takes no press.
    /// Owner: kit
    #[test]
    fn the_rows_stack_and_every_choice_is_a_press() {
        let current = Theme::default();
        let names: Vec<Text> = Theme::all()
            .filter(|t| t.mode == current.mode && t.contrast == current.contrast)
            .map(|t| Text::of(&format!("{:?}", t.name)))
            .collect();
        let items = Theme::all()
            .filter(|t| t.mode == current.mode && t.contrast == current.contrast)
            .enumerate()
            .map(|(i, t)| ThemeChip {
                name: t.name,
                label: Shown::plain(&names[i]),
                press: P(i as u8),
            })
            .collect();
        let m = AppearanceModel {
            labels: [
                Shown::plain("Theme"),
                Shown::plain("Mode"),
                Shown::plain("Contrast"),
            ],
            themes: ChipsModel {
                current,
                items,
                default_mark: Shown::plain("Default"),
            },
            modes: segs(&["Light", "Dark"], 0, 20),
            contrasts: segs(&["Standard", "Medium", "High"], 0, 30),
            label_beside: false,
        };
        let mut canvas = canvas(160);
        let mut h = 0.0;
        let out = frame(&mut canvas, &at_rest(None), |ui| {
            ui.clear(page());
            h = draw(&m, ui, (8.0, 8.0, 320.0));
        });
        let mut got: Vec<u8> = out.hits.iter().map(|h| h.press.0).collect();
        got.sort_unstable();
        let want: Vec<u8> = (0..10).chain(20..22).chain(30..33).collect();
        assert_eq!(got, want);
        assert!(h > 150.0, "the rows share a place: {h}");
    }

    /// Invariant: A labelled row of choices sends a press for each choice, and none while it is dimmed.
    /// Regression: A dimmed choice stays pressable, or a live row loses a choice.
    /// Owner: kit
    #[test]
    fn a_dimmed_row_takes_no_press() {
        let row = |dim| SegmentedRowModel {
            label: Some(Shown::plain("Speed")),
            segments: segs(&["Quick", "Medium", "Relaxed"], 1, 40),
            label_beside: false,
            dim,
        };
        let presses = |dim| {
            let m = row(dim);
            let mut canvas = canvas(120);
            let out = frame(&mut canvas, &at_rest(None), |ui| {
                ui.clear(page());
                draw_segmented_row(&m, ui, (8.0, 8.0, 320.0));
            });
            out.hits.iter().map(|h| h.press.0).collect::<Vec<u8>>()
        };
        assert_eq!(presses(false), [40, 41, 42]);
        assert!(presses(true).is_empty());
    }

    /// Invariant: A row's label stands in its column beside the control on a wide panel and over the control on a compact one.
    /// Regression: The label column is dropped on the wide layout, or kept on a small panel where it leaves the choices no room.
    /// Owner: kit
    #[test]
    fn the_label_column_is_beside_the_control_only_where_the_panel_is_wide() {
        let first_x = |compact: bool, label_beside: bool| {
            let m = SegmentedRowModel {
                label: Some(Shown::plain("Speed")),
                segments: segs(&["Quick", "Medium", "Relaxed"], 1, 40),
                label_beside,
                dim: false,
            };
            let mut canvas = canvas(120);
            let out = frame(&mut canvas, &at_rest(None), |ui| {
                ui.compact = compact;
                ui.clear(page());
                draw_segmented_row(&m, ui, (8.0, 8.0, 320.0));
            });
            out.hits.iter().map(|h| h.rect.x).min().unwrap()
        };
        let over = first_x(false, false);
        assert_eq!(first_x(true, true), over);
        assert!(first_x(false, true) > over);
    }
}
