//! A held device's target (F202, 09 §3.3): the round button a new touchscreen, or a new pointer
//! while nothing trusted can point, presses to be let in, drawn at a place the session's
//! randomness chose in the room the count of targets assumed, under the lines that say what to
//! do. It reports, every frame, whether the whole block is on show and its width holds that room
//! (`Laid::Room`) and whether it drew the target (`Laid::Fits`): a press beside counts only after a
//! target was drawn. Its lines say to press the target only where it drew one, and that no target
//! fits where it drew none, chosen in the same frame and in rows of the same height, so the answer
//! never moves the block.

use faraday_atoms::{Anchor, Icon, Laid, Pressed, Shape, Shown, Ui};
use faraday_tokens::dims::{GAP, ICON_BUTTON, ICON_GLYPH, TARGET_ROOM_SLACK, TOUCH};
use faraday_tokens::palette::Role;
use faraday_tokens::type_roles::BODY_S;

/// What the target's lines say.
pub struct TargetLines<'s> {
    /// What to do: Tap the target, or Press the target for a pointer.
    pub aim: Shown<'s>,
    /// Which target of how many, at the start of the row under it.
    pub step: Shown<'s>,
    /// How many tries are left, at the end of that row, once a press missed.
    pub tries: Option<Shown<'s>>,
    /// What shows instead where no target is drawn: no target fits.
    pub none: Shown<'s>,
}

/// What the target block holds.
pub struct TargetModel<'s, A> {
    /// The lines over the room.
    pub lines: TargetLines<'s>,
    /// Where the target goes, as fractions of the room across and down (0 to `u16::MAX`); `None`
    /// when there is none to draw (no randomness yet, or every target pressed).
    pub spot: Option<(u16, u16)>,
    /// What a press on the target sends.
    pub press: A,
    /// The room, `(width, height)` in units, the count of targets assumed for the target's
    /// place, less the target itself.
    pub assumed: (f32, f32),
    /// Where whether the room holds the assumed room is reported, and how it becomes a press.
    pub room: (Anchor, fn(Laid) -> A),
    /// Where whether the target was drawn is reported, and how it becomes a press.
    pub aimed: (Anchor, fn(Laid) -> A),
}

/// The height of the target's lines `w` wide: the taller of what they say with a target drawn and
/// without one, so either takes the same rows.
fn lines_height<A: Pressed>(l: &TargetLines<'_>, ui: &Ui<'_, A>, w: f32) -> f32 {
    let line = ui.line_as(BODY_S);
    let aim = ui.wrap_height_as(BODY_S, l.aim.as_str(), w).max(line);
    let step = ui.wrap_height_as(BODY_S, l.step.as_str(), w).max(line);
    let row = match &l.tries {
        Some(t)
            if ui.measure_as(BODY_S, l.step.as_str()) + GAP + ui.measure_as(BODY_S, t.as_str())
                <= w =>
        {
            step
        }
        Some(t) => step + ui.wrap_height_as(BODY_S, t.as_str(), w).max(line),
        None => step,
    };
    let none = ui.wrap_height_as(BODY_S, l.none.as_str(), w).max(line);
    (aim + row).max(none) + GAP
}

/// Draws the lines from (x, y), `w` wide: what to do and the row of the step and the tries where
/// a target is drawn, else that no target fits.
fn draw_lines<A: Pressed>(
    l: &TargetLines<'_>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    drawn: bool,
) {
    let paint = Role::OnSurfaceVariant;
    if !drawn {
        ui.showing(&l.none, |ui| {
            ui.wrap_as((x, y, w), BODY_S, paint, l.none.as_str())
        });
        return;
    }
    let line = ui.line_as(BODY_S);
    let mut cy = y + ui
        .showing(&l.aim, |ui| {
            ui.wrap_as((x, y, w), BODY_S, paint, l.aim.as_str())
        })
        .max(line);
    let step = ui.showing(&l.step, |ui| {
        ui.wrap_as((x, cy, w), BODY_S, paint, l.step.as_str())
    });
    if let Some(t) = &l.tries {
        if ui.measure_as(BODY_S, l.step.as_str()) + GAP + ui.measure_as(BODY_S, t.as_str()) <= w {
            ui.showing(t, |ui| {
                ui.text_right_as((x + w, cy, line), BODY_S, paint, t.as_str())
            });
        } else {
            cy += step.max(line);
            ui.showing(t, |ui| ui.wrap_as((x, cy, w), BODY_S, paint, t.as_str()));
        }
    }
}

/// Draws the block from (x, y), `w` wide: its lines, then the assumed room's height and a touch's.
/// The room holds only where the block's width holds the assumed room and the whole block is on
/// show (scrolled into view), and it reports that (`Laid::Room`); the target is drawn only then,
/// and only at its spot, else the room is empty and the lines say no target fits, and it reports
/// whether it drew it (`Laid::Fits`). Returns the height it took, which neither answer changes.
pub fn draw<A: Pressed>(
    m: &TargetModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let (room_w, room_h) = m.assumed;
    let lines = lines_height(&m.lines, ui, w);
    let h = lines + room_h + TOUCH;
    let block = ui.rect(x, y, w, h);
    let on_show = !block.is_empty() && ui.seen_clip().intersect(&block) == block;
    let fits = w - TOUCH + TARGET_ROOM_SLACK >= room_w && on_show;
    ui.laid(m.room.0, Laid::Room(fits), m.room.1);
    let top = y + lines;
    let drawn = match m.spot.filter(|_| fits) {
        Some((sx, sy)) => {
            let tx = x + (w - TOUCH) * f32::from(sx) / f32::from(u16::MAX);
            let ty = top + room_h * f32::from(sy) / f32::from(u16::MAX);
            let inset = (TOUCH - ICON_BUTTON) / 2.0;
            let (cx, cy) = (tx + inset, ty + inset);
            ui.fill(
                cx,
                cy,
                ICON_BUTTON,
                ICON_BUTTON,
                ICON_BUTTON / 2.0,
                Role::Primary,
            );
            ui.press(
                Shape::new(tx, ty, TOUCH, TOUCH, TOUCH / 2.0),
                Role::OnSurface.paint(),
                m.press.clone(),
            );
            ui.icon(
                cx,
                cy,
                ICON_BUTTON,
                Icon::Check,
                ICON_GLYPH,
                Role::OnPrimary,
            );
            true
        }
        None => false,
    };
    draw_lines(&m.lines, ui, (x, y, w), drawn);
    ui.laid(m.aimed.0, Laid::Fits(drawn), m.aimed.1);
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, frame, ink_text_at};

    const ROOM: Anchor = Anchor {
        scope: "test.Room",
        n: 0,
    };
    const AIMED: Anchor = Anchor {
        scope: "test.Aimed",
        n: 0,
    };

    fn model(assumed: (f32, f32)) -> TargetModel<'static, P> {
        TargetModel {
            lines: TargetLines {
                aim: Shown::plain("Tap the target"),
                step: Shown::plain("Target 1 of 4"),
                tries: None,
                none: Shown::plain("No target fits"),
            },
            spot: Some((u16::MAX / 2, u16::MAX / 2)),
            press: P(1),
            assumed,
            room: (ROOM, |l| P(if l == Laid::Room(true) { 10 } else { 11 })),
            aimed: (AIMED, |l| P(if l == Laid::Fits(true) { 20 } else { 21 })),
        }
    }

    /// Invariant: A target block narrower than the room the count of targets assumed, or not wholly on show, draws no target, reports no room and no target, and says no target fits; one that holds it and is on show draws the one target under the line saying to tap it and reports both; the block is as tall whichever it says.
    /// Regression: The target was drawn in less room than the count assumed, so a blind device's chance of pressing it was better than a keyboard's; a sheet scrolled past its target said to tap a target it did not draw.
    /// Owner: kit
    #[test]
    fn a_target_is_drawn_only_in_the_room_its_count_assumed() {
        // Each case on a canvas of its own: what it drew, its layout answers, which line shows
        // (to tap, or that none fits) and the block's height.
        let case = |assumed: (f32, f32), y: f32| {
            let mut c = canvas(160);
            let mut h = 0.0;
            let out = frame(&mut c, &at_rest(None), |ui| {
                h = draw(&model(assumed), ui, (0.0, y, 300.0));
            });
            let laid: Vec<(Laid, P)> = out.laid.iter().map(|(_, l, p)| (*l, *p)).collect();
            let tap = ink_text_at(&c, "Tap the target").is_some()
                && ink_text_at(&c, "Target 1 of 4").is_some();
            let none = ink_text_at(&c, "No target fits").is_some();
            (out.hits, laid, (tap, none), h)
        };
        let (hits, laid, said, _) = case((300.0, 100.0), 0.0);
        assert!(hits.is_empty());
        assert_eq!(
            laid,
            vec![(Laid::Room(false), P(11)), (Laid::Fits(false), P(21))]
        );
        assert_eq!(said, (false, true));
        let (hits, laid, said, shown_h) = case((200.0, 100.0), 0.0);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].press, P(1));
        assert_eq!(
            laid,
            vec![(Laid::Room(true), P(10)), (Laid::Fits(true), P(20))]
        );
        assert_eq!(said, (true, false));
        // Past the foot of the canvas the width holds, but the block is not on show: no target,
        // and the lines say none fits, in a block as tall, so the answer moves nothing after it.
        let (hits, laid, said, hidden_h) = case((200.0, 100.0), 400.0);
        assert!(hits.is_empty());
        assert_eq!(
            laid,
            vec![(Laid::Room(false), P(11)), (Laid::Fits(false), P(21))]
        );
        assert!(!said.0);
        assert!((shown_h - hidden_h).abs() < f32::EPSILON);
    }
}
