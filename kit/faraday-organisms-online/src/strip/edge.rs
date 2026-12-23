//! The edges Faraday Demo's host draws round the app's frame (DESKTOP-HOST §4): the focus border
//! that says where the pointer and the keys go, and the accent edge of a file dragged over the
//! window. Drawing reads the model and the pointer and works out nothing else.

use faraday_atoms::{Anchor, Pressed, Ui};
use faraday_tokens::dims::{BOARD_EDGE, HOST_FOCUS_EDGE, HOST_FOCUS_FADE_MS};
use faraday_tokens::motion::EASE_STANDARD;
use faraday_tokens::palette::Role;

/// Keys the border's colour as it changes.
const FOCUS: Anchor = Anchor {
    scope: "strip.Focus",
    n: 0,
};

/// Draws the app's frame's edges in the app's own scheme, on the window less the strip (`strip_h`
/// tall) or, where
/// a preview of another size is shown, just outside the frame `placed` (`x`, `y`, width and
/// height in design units): the focus border and, over it, the drop edge while a file is dragged
/// over the window. `menu` is the room a menu takes, where one is drawn.
pub(super) fn draw<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (w, h, strip_h): (f32, f32, f32),
    (focus, drop): (bool, bool),
    menu: Option<(f32, f32, f32, f32)>,
    placed: Option<(f32, f32, f32, f32)>,
) {
    let above = h - strip_h;
    // The pointer is on the app's frame unless it is on the strip or a menu, or in the host's
    // space round a preview's frame; with none in the window the keys are the app's.
    let on_strip = ui.pointer_over(0.0, above, w, strip_h);
    let on_menu = menu.is_some_and(|(x, y, mw, mh)| ui.pointer_over(x, y, mw, mh));
    let on_space = placed.is_some_and(|(x, y, pw, ph)| {
        ui.pointer_over(0.0, 0.0, w, h) && !ui.pointer_over(x, y, pw, ph)
    });
    let primary = focus && !on_strip && !on_menu && !on_space;
    let level = ui.level_toward(
        FOCUS,
        if primary { 1.0 } else { 0.0 },
        HOST_FOCUS_FADE_MS,
        EASE_STANDARD,
    );
    let frame = match placed {
        Some((x, y, pw, ph)) => (
            x - HOST_FOCUS_EDGE,
            y - HOST_FOCUS_EDGE,
            pw + 2.0 * HOST_FOCUS_EDGE,
            ph + 2.0 * HOST_FOCUS_EDGE,
        ),
        None => (0.0, 0.0, w, above),
    };
    ui.stroke_width(frame, 0.0, HOST_FOCUS_EDGE, Role::OutlineVariant);
    ui.stroke_width(frame, 0.0, HOST_FOCUS_EDGE, Role::Primary.at(level));
    if drop {
        ui.stroke_width(frame, 0.0, BOARD_EDGE, Role::Primary);
    }
}
