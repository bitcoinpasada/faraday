//! The tooltip organism (09 §3.3): Material 3's tooltips (`docs/DESIGN.md` §4, Tooltip), a plain
//! one, a short label on the inverse surface, and a rich one, a line or more of text on a raised
//! surface.
//!
//! A control marks what a tooltip is about with [`Ui::tip_plain`] and the frame hands the anchors
//! out (`Ui::take_tips`); the runtime keeps a [`Tips`] (`faraday_atoms::tips`: when it shows and
//! when it goes) that the pointer, the keyboard and the finger move, and the screen template, once
//! the screen is drawn, draws [`Tips::model`] with [`draw`], over everything else. Drawing reads
//! what [`Tips`] decided; it decides nothing.

pub use faraday_atoms::TipKind;
pub use faraday_atoms::tips::{TipBy, TipModel, Tips};
use faraday_atoms::{Pressed, Ui};
use faraday_tokens::dims::{
    PAD, SHAPE_M, SHAPE_XS, TIP_GAP, TIP_PLAIN_MAX_W, TIP_PLAIN_MIN_H, TIP_PLAIN_PAD_X,
    TIP_PLAIN_PAD_Y, TIP_PLAIN_TEXT, TIP_RICH_LEVEL, TIP_RICH_MAX_W, TIP_RICH_PAD_X,
    TIP_RICH_PAD_Y, TIP_RICH_TEXT,
};
use faraday_tokens::palette::{Paint, Role};

/// A plain tooltip's container: Material's inverse surface.
const TIP_PLAIN_FILL: Paint = Paint::role(Role::InverseSurface);
/// A plain tooltip's text: Material's inverse on-surface.
const TIP_PLAIN_INK: Paint = Paint::role(Role::InverseOnSurface);
/// A rich tooltip's container: Material's surface container.
const TIP_RICH_FILL: Paint = Paint::role(Role::SurfaceContainer);
/// A rich tooltip's supporting text: Material's on-surface variant.
const TIP_RICH_INK: Paint = Paint::role(Role::OnSurfaceVariant);
/// A rich tooltip's edge where High contrast draws no shadow.
const TIP_RICH_EDGE: Paint = Paint::role(Role::Outline);

/// Draws the tooltip over its anchor's box `m.at`: above it, or below where there is no room
/// above, kept inside the canvas. Called once the screen is drawn, so it is over everything.
pub fn draw<A: Pressed>(m: &TipModel<'_>, ui: &mut Ui<'_, A>) {
    let f = ui.f;
    let (ax, ay) = (m.at.0 as f32 / f - ui.ox, m.at.1 as f32 / f - ui.oy);
    let (aw, ah) = (m.at.2 as f32 / f, m.at.3 as f32 / f);
    let (role, pad_x, pad_y, max_w) = match m.kind {
        TipKind::Plain => (
            TIP_PLAIN_TEXT,
            TIP_PLAIN_PAD_X,
            TIP_PLAIN_PAD_Y,
            TIP_PLAIN_MAX_W,
        ),
        TipKind::Rich => (
            TIP_RICH_TEXT,
            TIP_RICH_PAD_X,
            TIP_RICH_PAD_Y,
            TIP_RICH_MAX_W,
        ),
    };
    let canvas_w = ui.c.width() as f32 / f;
    let canvas_h = ui.c.height() as f32 / f;
    let margin = PAD;
    let max_w = max_w.min(canvas_w - 2.0 * margin);
    let text = m.text.as_str();
    let text_w = ui.measure_as(role, text);
    let inner = (max_w - 2.0 * pad_x).max(1.0);
    let lines = ui.wrap_lines_as(role, text, inner);
    let w = if lines == 1 {
        text_w + 2.0 * pad_x
    } else {
        max_w
    };
    let lh = ui.line_as(role);
    let h = lines as f32 * lh + 2.0 * pad_y;
    let h = if m.kind == TipKind::Plain {
        h.max(TIP_PLAIN_MIN_H)
    } else {
        h
    };
    // A plain tooltip is centred on what it is about, a rich one starts where it starts.
    let x = match m.kind {
        TipKind::Plain => ax + aw / 2.0 - w / 2.0,
        TipKind::Rich => ax,
    };
    let x = x.clamp(
        margin - ui.ox,
        (canvas_w - margin - w - ui.ox).max(margin - ui.ox),
    );
    let above = ay - TIP_GAP - h;
    let y = if above >= -ui.oy || ay + ah + TIP_GAP + h > canvas_h - ui.oy {
        above.max(-ui.oy)
    } else {
        ay + ah + TIP_GAP
    };
    ui.showing(&m.text, |ui| match m.kind {
        TipKind::Plain => {
            ui.fill(x, y, w, h, SHAPE_XS, TIP_PLAIN_FILL);
            let ty = y + (h - lines as f32 * lh) / 2.0;
            let ty = ty + (lh - ui.line(role.size, role.face.into())) / 2.0;
            ui.wrap_as((x + pad_x, ty, inner), role, TIP_PLAIN_INK, text);
        }
        TipKind::Rich => {
            ui.shadow(x, y, w, h, SHAPE_M, TIP_RICH_LEVEL);
            ui.fill(x, y, w, h, SHAPE_M, TIP_RICH_FILL);
            if ui.theme.is_high_contrast() {
                ui.stroke(x, y, w, h, SHAPE_M, TIP_RICH_EDGE);
            }
            let ty = y + pad_y + (lh - ui.line(role.size, role.face.into())) / 2.0;
            ui.wrap_as((x + pad_x, ty, inner), role, TIP_RICH_INK, text);
        }
    });
}
