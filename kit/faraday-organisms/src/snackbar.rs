//! The snackbar organism (09 §3.3): Material's snackbar, an inverse-surface bar with one line of
//! text, standing above the foot of the page. A note's time on show is the runtime's (04 §10):
//! it puts one up for `TOAST_SHOW_MS`; the bar rises in on the store's `Motion::Shown` under the
//! note's id and fades out over the last `MOTION_SHORT4` of the time ([`draw_timed`]). Its
//! action is Material's close affordance at its end, a `TOUCH` square whose press the page
//! gives.

use faraday_atoms::hits::Shape;
use faraday_atoms::{Anchor, Pressed, Shown, Ui, W};
use faraday_draw::ease::ease;
use faraday_tokens::dims::{
    ICON_BUTTON, ICON_GLYPH, SHAPE_XS, TOAST_H, TOAST_MARGIN, TOAST_MAX_W, TOAST_MIN_W, TOAST_PAD,
    TOAST_PAD_Y, TOAST_STACK_GAP, TOAST_TEXT, TOUCH, WindowClass, shape_full,
};
use faraday_tokens::elevation::ELEVATION_FAB;
use faraday_tokens::motion::{EASE_STANDARD_ACCELERATE, EASE_STANDARD_DECELERATE, MOTION_SHORT4};
use faraday_tokens::palette::Role;

/// The note on show: its words.
pub struct SnackbarModel<'s> {
    /// The words the snackbar shows.
    pub text: Shown<'s>,
}

/// How a note is on show: which note it is, how much of its time is left (the runtime counts
/// `TOAST_SHOW_MS`) and, for a bar with Material's close affordance, the press of its ×.
pub struct OnShow<A> {
    /// The note's id: its rise is the motion store's `Motion::Shown` under it.
    pub id: Anchor,
    /// Milliseconds of its time left.
    pub left_ms: u64,
    /// What a press to close sends.
    pub close: Option<A>,
}

/// How much of the bar shows, 0 to 1, and how far below its place it stands, in units: it rises
/// in on Material's decelerating curve (`came` is its eased progress in, 0 to 1) and fades on the
/// accelerating one over the last `MOTION_SHORT4` of its time; under Reduce motion it does not
/// rise.
pub fn on_show(came: f32, left_ms: u64, still: bool) -> (f32, f32) {
    let rise = ease(EASE_STANDARD_DECELERATE, came.clamp(0.0, 1.0));
    let left = (left_ms as f32 / MOTION_SHORT4 as f32).min(1.0);
    let fade = 1.0 - ease(EASE_STANDARD_ACCELERATE, 1.0 - left);
    let lift = if still { 0.0 } else { 10.0 * (1.0 - rise) };
    (rise.min(fade), lift)
}

/// A note on show: faded in and out as [`on_show`] says, centred in `(left, width)` and standing
/// `TOAST_MARGIN` above `foot`, with the close affordance where the page gave a press for it.
/// Faded out, nothing is drawn.
pub fn draw_timed<A: Pressed>(
    m: &SnackbarModel<'_>,
    ui: &mut Ui<'_, A>,
    (left, width, foot): (f32, f32, f32),
    on: OnShow<A>,
) {
    let came = ui.shown_fraction(on.id, MOTION_SHORT4, EASE_STANDARD_DECELERATE);
    // The store has eased the entry already; the curve here only shapes the fade out.
    let (shown, lift) = on_show(came, on.left_ms, ui.reduce_motion());
    if shown <= 0.0 {
        return;
    }
    bar(
        m,
        ui,
        (left, width, foot),
        (shown, lift),
        (on.close, Tone::Plain),
    );
}

/// How a notice that stays is coloured: the inverse surface, or the warning container with no ×.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// The inverse surface, Material's snackbar.
    Plain,
    /// The warning container: no × and no press.
    Warning,
}

/// A notice that stays, over the foot of the window, with the × of `close` where one is given (a
/// warning has none): fully shown at once, no rise and no fade. Returns the room it takes above
/// `foot`, its real height and the gap to the next, where a second one's foot goes.
pub fn draw_held<A: Pressed>(
    m: &SnackbarModel<'_>,
    ui: &mut Ui<'_, A>,
    (left, width, foot): (f32, f32, f32),
    close: Option<A>,
    tone: Tone,
) -> f32 {
    let close = close.filter(|_| tone == Tone::Plain);
    bar(m, ui, (left, width, foot), (1.0, 0.0), (close, tone)) + TOAST_STACK_GAP
}

/// The bar faded in to `shown`, `lift` units below its place, with its close where one is given.
/// Returns its height.
fn bar<A: Pressed>(
    m: &SnackbarModel<'_>,
    ui: &mut Ui<'_, A>,
    (left, width, foot): (f32, f32, f32),
    (shown, lift): (f32, f32),
    (close, tone): (Option<A>, Tone),
) -> f32 {
    let side = if close.is_some() { TOUCH } else { 0.0 };
    let avail = (width - 2.0 * TOAST_MARGIN).max(0.0);
    let widest = avail.min(TOAST_MAX_W);
    let laid = ui.wrapped_as(TOAST_TEXT, m.text.as_str(), widest - 2.0 * TOAST_PAD - side);
    let bw = if ui.class() == WindowClass::Compact {
        avail
    } else {
        let longest = (0..laid.line_count())
            .map(|i| ui.measure_as(TOAST_TEXT, laid.line(i)))
            .fold(0.0, f32::max);
        (longest + 2.0 * TOAST_PAD + side)
            .clamp(TOAST_MIN_W, TOAST_MAX_W)
            .min(avail)
    };
    let line = ui.line_as(TOAST_TEXT);
    let h = TOAST_H.max(laid.line_count() as f32 * line + 2.0 * TOAST_PAD_Y);
    let (x, y) = (left + (width - bw) / 2.0, foot - h - TOAST_MARGIN + lift);
    ui.shadow_faded((x, y, bw, h, SHAPE_XS), ELEVATION_FAB, shown.powi(6));
    let (fill, ink) = match tone {
        Tone::Plain => (Role::InverseSurface, Role::InverseOnSurface),
        Tone::Warning => (Role::WarningContainer, Role::OnWarningContainer),
    };
    ui.wash(x, y, bw, h, SHAPE_XS, fill.at(shown));
    // Every line is centred between the pads, with the × room kept at the end.
    let room = bw - 2.0 * TOAST_PAD - side;
    let top = y + (h - laid.line_count() as f32 * line) / 2.0;
    ui.showing(&m.text, |ui| {
        for i in 0..laid.line_count() {
            let words = laid.line(i);
            let lw = ui.measure_as(TOAST_TEXT, words).min(room);
            ui.text_mid_as(
                (
                    x + TOAST_PAD + (room - lw) / 2.0,
                    top + i as f32 * line,
                    line,
                ),
                TOAST_TEXT,
                ink.at(shown),
                words,
            );
        }
    });
    if let Some(close) = close {
        // Material's standard icon button, centred on the end of the bar in a touch target; the
        // × is the multiplication sign.
        let (bx, by) = (x + bw - TOUCH, y + (h - TOUCH) / 2.0);
        let edge = (TOUCH - ICON_BUTTON) / 2.0;
        let ink = ink.at(shown);
        let shape = Shape::new(
            bx + edge,
            by + edge,
            ICON_BUTTON,
            ICON_BUTTON,
            shape_full(ICON_BUTTON),
        );
        ui.press_to(shape, (bx, by, TOUCH, TOUCH), ink, close);
        let mark = "\u{d7}";
        let mw = ui.measure(ICON_GLYPH, W::R, mark);
        ui.text_mid(
            bx + edge + (ICON_BUTTON - mw) / 2.0,
            by + edge,
            ICON_BUTTON,
            ICON_GLYPH,
            W::R,
            ink,
            mark,
        );
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, canvas_sized, frame, frame_in};

    /// Invariant: A note on show draws its words in the bar standing above the foot, and takes no press.
    /// Regression: The note drawn off the window or as a control that swallows a press.
    /// Owner: kit
    #[test]
    fn a_note_stands_above_the_foot_and_takes_no_press() {
        let mut c = canvas(160);
        let out = frame(&mut c, &at_rest(None), |ui| {
            let m = SnackbarModel {
                text: Shown::plain("Saved"),
            };
            draw_timed(
                &m,
                ui,
                (0.0, 640.0, 480.0),
                OnShow {
                    id: Anchor {
                        scope: "note",
                        n: 1,
                    },
                    left_ms: 4000,
                    close: None,
                },
            );
        });
        assert!(out.hits.is_empty());
    }

    /// Invariant: A note rises in to full, holds, and fades to nothing as its time runs out; under Reduce motion it does not rise, and its close button takes the press it was given.
    /// Regression: A note that stays half shown at the end of its time, or a close button that swallows its press.
    /// Owner: kit
    #[test]
    fn a_note_fades_with_its_time_and_its_close_takes_the_press() {
        let (full, lift) = on_show(1.0, 4000, false);
        assert_eq!((full, lift), (1.0, 0.0));
        let (half, _) = on_show(1.0, 100, false);
        assert!(half > 0.0 && half < 1.0);
        assert_eq!(on_show(1.0, 0, false).0, 0.0);
        let (_, still) = on_show(0.0, 4000, true);
        assert_eq!(still, 0.0);
        let mut c = canvas(160);
        let mut store = faraday_atoms::MotionStore::new();
        let mut out = None;
        // The first frame is the note's first, at the start of its rise; the second is after it.
        for now in [1000, 1400] {
            out = Some(frame_in(&mut c, &at_rest(None), (&mut store, now), |ui| {
                let m = SnackbarModel {
                    text: Shown::plain("Saved"),
                };
                let on = OnShow {
                    id: Anchor {
                        scope: "note",
                        n: 1,
                    },
                    left_ms: 4000,
                    close: Some(P(7)),
                };
                draw_timed(&m, ui, (0.0, 640.0, 480.0), on);
            }));
        }
        let out = out.unwrap();
        let pressed: Vec<u8> = out.hits.iter().map(|h| h.press.0).collect();
        assert_eq!(pressed, vec![7]);
    }

    /// Invariant: A long note on a compact window wraps whole inside the bar, so no line of it is cut off, and every bar stacked at the foot takes its real wrapped height so that no two overlap.
    /// Regression: A two-line note was cut with an ellipsis or drawn over the bar stacked under it.
    /// Owner: kit
    #[test]
    fn a_long_note_wraps_whole_and_stacked_bars_do_not_overlap() {
        let long = "Keys.txt waits for the stick: the file is written and the stick is not in yet";
        let mut c = canvas_sized(160, (360, 640));
        frame(&mut c, &at_rest(None), |ui| {
            let mut foot = 640.0;
            for text in [long, "Short"] {
                let m = SnackbarModel {
                    text: Shown::plain(text),
                };
                foot -= draw_held(&m, ui, (0.0, 360.0, foot), None, Tone::Warning);
            }
        });
        let texts: Vec<_> = c
            .ink()
            .iter()
            .filter_map(|i| match &i.kind {
                faraday_draw::canvas::InkKind::Text { text, cut, .. } => {
                    Some((text.as_str().to_string(), *cut, i.rect))
                }
                _ => None,
            })
            .collect();
        assert!(texts.iter().all(|(_, cut, _)| !cut), "no line is cut");
        assert!(texts.iter().all(|(t, _, _)| !t.contains('\u{2026}')));
        let joined = texts
            .iter()
            .filter(|(t, _, _)| t != "Short")
            .map(|(t, _, _)| t.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(
            joined.split_whitespace().collect::<Vec<_>>().join(" "),
            long
        );
        assert!(texts.iter().filter(|(t, _, _)| t != "Short").count() >= 2);
        // The long bar stands on the foot and the short one above it: the short bar's ink ends
        // above where the long bar's ink starts.
        let short = texts.iter().find(|(t, _, _)| t == "Short").unwrap().2;
        let long_top = texts
            .iter()
            .filter(|(t, _, _)| t != "Short")
            .map(|(_, _, r)| r.y)
            .min()
            .unwrap();
        assert!(short.y + short.h <= long_top, "the bars do not overlap");
    }
}
