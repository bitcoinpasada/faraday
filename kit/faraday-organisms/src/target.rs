//! A held device's target (F202, 09 §3.3): the round button a new touchscreen, or a new pointer
//! while nothing trusted can point, presses to be let in, drawn at a place the session's
//! randomness chose in the room the count of targets assumed. It reports, every frame, whether
//! the width it was given holds that room (`Laid::Room`) and whether it drew the target
//! (`Laid::Fits`): a press beside counts only after a target was drawn.

use faraday_atoms::{Anchor, Icon, Laid, Pressed, Shape, Ui};
use faraday_tokens::dims::{ICON_BUTTON, ICON_GLYPH, TARGET_ROOM_SLACK, TOUCH};
use faraday_tokens::palette::Role;

/// What the target block holds.
pub struct TargetModel<A> {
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

/// Draws the block from (x, y), `w` wide: the assumed room's height and a touch's. It reports
/// whether the room across holds the assumed room (`Laid::Room`); the target is drawn only then,
/// with the whole block on show (scrolled into view), and only at its spot, else the block is
/// empty, and it reports whether it drew it (`Laid::Fits`). Returns the height it took.
pub fn draw<A: Pressed>(m: &TargetModel<A>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
    let (room_w, room_h) = m.assumed;
    let h = room_h + TOUCH;
    // The room is the width alone, which no line above the block changes: a page whose lines
    // follow the answer settles in the frame after it.
    let fits = w - TOUCH + TARGET_ROOM_SLACK >= room_w;
    ui.laid(m.room.0, Laid::Room(fits), m.room.1);
    let block = ui.rect(x, y, w, h);
    let on_show = !block.is_empty() && ui.seen_clip().intersect(&block) == block;
    let drawn = match m.spot.filter(|_| fits && on_show) {
        Some((sx, sy)) => {
            let tx = x + (w - TOUCH) * f32::from(sx) / f32::from(u16::MAX);
            let ty = y + room_h * f32::from(sy) / f32::from(u16::MAX);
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
    ui.laid(m.aimed.0, Laid::Fits(drawn), m.aimed.1);
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, frame};

    const ROOM: Anchor = Anchor {
        scope: "test.Room",
        n: 0,
    };
    const AIMED: Anchor = Anchor {
        scope: "test.Aimed",
        n: 0,
    };

    fn model(assumed: (f32, f32)) -> TargetModel<P> {
        TargetModel {
            spot: Some((u16::MAX / 2, u16::MAX / 2)),
            press: P(1),
            assumed,
            room: (ROOM, |l| P(if l == Laid::Room(true) { 10 } else { 11 })),
            aimed: (AIMED, |l| P(if l == Laid::Fits(true) { 20 } else { 21 })),
        }
    }

    /// Invariant: A target block narrower than the room the count of targets assumed draws no target and reports no room and no target; one that holds it draws the one target and reports both; one not wholly on show reports the room but draws no target.
    /// Regression: The target was drawn in less room than the count assumed, so a blind device's chance of pressing it was better than a keyboard's.
    /// Owner: kit
    #[test]
    fn a_target_is_drawn_only_in_the_room_its_count_assumed() {
        let mut c = canvas(160);
        let narrow = frame(&mut c, &at_rest(None), |ui| {
            draw(&model((300.0, 100.0)), ui, (0.0, 0.0, 300.0));
        });
        assert!(narrow.hits.is_empty());
        let laid: Vec<_> = narrow.laid.iter().map(|(_, l, p)| (*l, *p)).collect();
        assert_eq!(
            laid,
            vec![(Laid::Room(false), P(11)), (Laid::Fits(false), P(21))]
        );
        let wide = frame(&mut c, &at_rest(None), |ui| {
            draw(&model((200.0, 100.0)), ui, (0.0, 0.0, 300.0));
        });
        assert_eq!(wide.hits.len(), 1);
        assert_eq!(wide.hits[0].press, P(1));
        let laid: Vec<_> = wide.laid.iter().map(|(_, l, p)| (*l, *p)).collect();
        assert_eq!(
            laid,
            vec![(Laid::Room(true), P(10)), (Laid::Fits(true), P(20))]
        );
        // Past the foot of the canvas the width holds, but no target is drawn where none sees it.
        let hidden = frame(&mut c, &at_rest(None), |ui| {
            draw(&model((200.0, 100.0)), ui, (0.0, 400.0, 300.0));
        });
        assert!(hidden.hits.is_empty());
        let laid: Vec<_> = hidden.laid.iter().map(|(_, l, p)| (*l, *p)).collect();
        assert_eq!(
            laid,
            vec![(Laid::Room(true), P(10)), (Laid::Fits(false), P(21))]
        );
    }
}
