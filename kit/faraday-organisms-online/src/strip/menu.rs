//! The strip's menus (DESKTOP-HOST §5): Material's menu, `HOST_MENU_W` wide with rows
//! `HOST_MENU_ROW` tall, standing up from the strip in the host scheme's surface container. It
//! fades in over Material's medium 1 and out over its short 3, and a menu taller than the room
//! above the strip scrolls inside it, under the wheel and a finger. Drawing reads the time since
//! the menu opened or closed and works out nothing else.

use faraday_atoms::button::ButtonModel;
use faraday_atoms::region::{Extent, Region};
use faraday_atoms::{Anchor, Icon, Offered, Pressed, Shape, Ui};
use faraday_draw::ease::ease;
use faraday_tokens::dims::{
    DISABLED_CONTENT, GAP_SMALL, HOST_MENU_ROW, HOST_MENU_W, ICON_GLYPH, PAD, RADIUS,
};
use faraday_tokens::motion::{
    EASE_STANDARD_ACCELERATE, EASE_STANDARD_DECELERATE, MOTION_MEDIUM1, MOTION_SHORT3,
};
use faraday_tokens::palette::Role;
use faraday_tokens::type_roles::LABEL_L;

use super::StripModel;

/// Keys the open menu's fade in, its fade out and its scroll.
const IN: Anchor = Anchor {
    scope: "strip.Menu",
    n: 0,
};
const OUT: Anchor = Anchor {
    scope: "strip.Menu",
    n: 1,
};
const SCROLL: Anchor = Anchor {
    scope: "strip.Menu",
    n: 2,
};

/// How much of the menu shows (0 to 1), or none: it fades in while open and out after, and a
/// menu with no `rows`, or that has faded out or never opened, is not drawn. Asks frames while it
/// moves.
fn shown<A: Pressed>(
    m: &StripModel<'_, A>,
    rows: &[ButtonModel<'_, A>],
    ui: &mut Ui<'_, A>,
) -> Option<f32> {
    if rows.is_empty() {
        return None;
    }
    if m.menu_open {
        ui.asked_for(OUT, false);
        return Some(ui.shown_fraction(IN, MOTION_MEDIUM1, EASE_STANDARD_DECELERATE));
    }
    let since = ui.asked_for(OUT, true)?;
    if ui.reduce_motion() || since >= MOTION_SHORT3 {
        return None;
    }
    ui.keep_moving();
    let t = since as f32 / MOTION_SHORT3 as f32;
    Some(1.0 - ease(EASE_STANDARD_ACCELERATE, t))
}

/// Draws the menu of `rows` standing up from `y` (the top of the strip's controls) in the window
/// `w` wide, at `over` (the fold pill's or More's place) where it opens there, else at the strip's
/// end. In the host scheme. Returns the room it takes, where it is drawn.
pub(super) fn draw<A: Pressed>(
    m: &StripModel<'_, A>,
    rows: &[ButtonModel<'_, A>],
    ui: &mut Ui<'_, A>,
    (w, y): (f32, f32),
    over: Option<f32>,
) -> Option<(f32, f32, f32, f32)> {
    let shown = shown(m, rows, ui)?;
    let alpha = |role: Role| role.at(shown);
    // Material's menu is as wide as its widest row needs, from its minimum up to the window's
    // margins: a row's name and its check never overlap.
    let need = rows
        .iter()
        .map(|r| PAD + ui.measure_as(LABEL_L, r.label.as_str()) + GAP_SMALL + ICON_GLYPH + PAD)
        .fold(0.0_f32, f32::max);
    let menu_w = HOST_MENU_W.max(need).min(w - 2.0 * PAD).max(0.0);
    let x = match over {
        Some(fx) => fx.clamp(PAD, (w - menu_w - PAD).max(PAD)),
        None => (w - menu_w - PAD).max(PAD),
    };
    // The room above the strip, less the margin: a taller menu stands as tall as that.
    let content = rows.len() as f32 * HOST_MENU_ROW + 2.0 * GAP_SMALL;
    let bottom = y - GAP_SMALL;
    let room = (bottom - PAD).max(0.0);
    let h = content.min(room);
    let top = bottom - h;
    // A menu is a layer over the strip: a press outside closes it and does nothing else.
    ui.layer += 1;
    if m.menu_open
        && let Some(away) = &m.menu_away
    {
        ui.press_plain(
            (x, top, menu_w, h),
            faraday_atoms::Plain::Beside,
            away.clone(),
        );
        // Back and Escape close it, and Up and Down move between its rows.
        ui.menu_close(faraday_atoms::Close::Press(away.clone()));
    }
    ui.fill(x, top, menu_w, h, RADIUS, alpha(Role::SurfaceContainer));
    ui.stroke(x, top, menu_w, h, RADIUS, alpha(Role::OutlineVariant));
    let view = ui.rect(x, top + GAP_SMALL, menu_w, h - 2.0 * GAP_SMALL);
    let drawn = |ui: &mut Ui<'_, A>| {
        let mut ry = top + GAP_SMALL;
        for r in rows {
            ui.showing(&r.label, |ui| {
                let ink = match &r.offered {
                    Offered::Yes(_) => Role::OnSurface.at(shown),
                    _ => Role::OnSurface.at(shown * DISABLED_CONTENT),
                };
                if m.menu_open
                    && let Offered::Yes(a) = &r.offered
                {
                    ui.press(
                        Shape::new(x, ry, menu_w, HOST_MENU_ROW, 0.0),
                        Role::OnSurface.paint(),
                        a.clone(),
                    );
                }
                let ty = ry + (HOST_MENU_ROW - ui.line_as(LABEL_L)) / 2.0;
                ui.text_as(x + PAD, ty, LABEL_L, ink, r.label.as_str());
                if r.chosen {
                    let ix = x + menu_w - PAD - ICON_GLYPH;
                    let iy = ry + (HOST_MENU_ROW - ICON_GLYPH) / 2.0;
                    ui.icon(ix, iy, ICON_GLYPH, Icon::Done, ICON_GLYPH, ink);
                }
            });
            ry += HOST_MENU_ROW;
        }
        (content - h).max(0.0)
    };
    ui.region(Region::new(SCROLL, view).on(Role::SurfaceContainer), |ui| {
        Extent {
            down: drawn(ui),
            across: 0.0,
        }
    });
    ui.layer -= 1;
    Some((x, top, menu_w, h))
}
