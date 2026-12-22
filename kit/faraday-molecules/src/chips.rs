//! The chips molecule: the themes as filter chips, each filled in that theme's own colours
//! (09 §3.2; `docs/THEMES.md` §12).

use faraday_atoms::hits::Shape;
use faraday_atoms::{Glyph, Pressed, Shown, Theme, Ui};

use faraday_tokens::dims::{
    FILTER_CHIP_GAP, FILTER_CHIP_H, FILTER_CHIP_ICON, FILTER_CHIP_LEAD, FILTER_CHIP_TRAIL, GAP,
    LABEL_L, SHAPE_S, THEME_CHIP_DOT, THEME_CHIP_RING, THEME_CHIP_RING_GAP, THEME_CHIP_TICK, TOUCH,
};
use faraday_tokens::palette::{Color, Role, ThemeName};

/// One theme's chip: the theme, its name, and what a press on it sends.
pub struct ThemeChip<'s, A> {
    /// The theme the chip stands for.
    pub name: ThemeName,
    /// What it reads: the theme's name.
    pub label: Shown<'s>,
    /// The press that chooses this theme in the current mode and contrast.
    pub press: A,
}

/// The themes as filter chips, wrapping in the width given; the chosen one is `current`'s.
pub struct ChipsModel<'s, A> {
    /// The scheme on screen: the chosen theme, and the mode and contrast every chip is drawn in.
    pub current: Theme,
    /// The chips, one per theme.
    pub items: Vec<ThemeChip<'s, A>>,
    /// The mark the theme a first start is in carries after its name.
    pub default_mark: Shown<'s>,
}

/// How wide a chip draws `item`'s: its leading slot, its name and, on the theme a first start is
/// in, the Default mark.
fn chip_width<A: Pressed>(m: &ChipsModel<'_, A>, ui: &Ui<'_, A>, item: &ThemeChip<'_, A>) -> f32 {
    let mut w = FILTER_CHIP_LEAD
        + FILTER_CHIP_ICON
        + GAP
        + ui.measure_as(LABEL_L, item.label.as_str())
        + FILTER_CHIP_TRAIL;
    if item.name == ThemeName::default() {
        w += GAP + ui.measure_as(LABEL_L.regular(), m.default_mark.as_str());
    }
    w
}

/// Draws the chips from (x, y), wrapping in `w`. Rows are [`TOUCH`] apart, so each chip's
/// target, grown to [`TOUCH`], meets the next row's and is not cut. Returns the height used.
pub fn draw<A: Pressed>(
    m: &ChipsModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let (mut cx, mut cy) = (x, y);
    for item in &m.items {
        let cw = chip_width(m, ui, item);
        if cx > x && cx + cw > x + w {
            cx = x;
            cy += TOUCH;
        }
        cx += chip(m, ui, item, (cx, cy, cw)) + FILTER_CHIP_GAP;
    }
    cy + FILTER_CHIP_H - y
}

/// A theme as a chip at (x, y), `w` wide, filled in that theme's own primary-container (in the
/// mode and contrast on screen) with its name in its own on-primary-container: its leading slot
/// holds the theme's primary as a dot or, on the chosen one, a tick. The chosen one is ringed in
/// its own primary, a band of the page between ring and fill (`docs/decisions/F120.md`). Its state
/// layer is its own on-primary-container; under it (hovered, focused or held) what it writes goes
/// to white or black, whichever that colour leans to, so the label keeps its contrast. Returns
/// its width.
fn chip<A: Pressed>(
    m: &ChipsModel<'_, A>,
    ui: &mut Ui<'_, A>,
    item: &ThemeChip<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let h = FILTER_CHIP_H;
    let chosen = item.name == m.current.name;
    let own = Theme::new(item.name, m.current.mode, m.current.contrast);
    let (fill, ink) = (
        own.role(Role::PrimaryContainer),
        own.role(Role::OnPrimaryContainer),
    );
    if chosen {
        ring(ui, (x, y, w, h), own.role(Role::Primary));
    }
    ui.fill(x, y, w, h, SHAPE_S, fill);
    ui.press(
        Shape::new(x, y, w, h, SHAPE_S),
        ink.into(),
        item.press.clone(),
    );
    let a = &item.press;
    let layered = ui.is_pressed(a) || ui.is_hovered(a) || ui.is_focused(a);
    let content = if layered { held_ink(fill, ink) } else { ink };
    let r = FILTER_CHIP_ICON / 2.0;
    let (cx, cy) = (x + FILTER_CHIP_LEAD + r, y + h / 2.0);
    if chosen {
        let t = THEME_CHIP_TICK;
        let tick = Glyph::Icon(faraday_atoms::Icon::Done);
        ui.icon(cx - t / 2.0, cy - t / 2.0, t, tick, t, content);
    } else {
        ui.dot(cx, cy, THEME_CHIP_DOT, own.role(Role::Primary));
    }
    let lx = x + FILTER_CHIP_LEAD + FILTER_CHIP_ICON + GAP;
    let lw = ui.text_mid_as((lx, y, h), LABEL_L, content, item.label.as_str());
    if item.name == ThemeName::default() {
        let at = (lx + lw + GAP, y, h);
        ui.text_mid_as(at, LABEL_L.regular(), content, m.default_mark.as_str());
    }
    w
}

/// The chosen theme chip's ring round the chip at `at`, in `color`: [`THEME_CHIP_RING`] thick,
/// [`THEME_CHIP_RING_GAP`] outside it, so the page shows between ring and fill and the ring
/// stands against the page on both sides, whatever the fill.
fn ring<A: Pressed>(ui: &mut Ui<'_, A>, (x, y, w, h): (f32, f32, f32, f32), color: Color) {
    let out = THEME_CHIP_RING_GAP + THEME_CHIP_RING;
    let rect = ui.rect(x - out, y - out, w + 2.0 * out, h + 2.0 * out);
    let r = (SHAPE_S + out) * ui.f;
    let f = ui.f;
    ui.c.stroke_rounded_rect(rect, r, THEME_CHIP_RING * f, color);
}

/// What a chip writes while it is under a layer: white or black, whichever `ink` leans to
/// against `fill`.
fn held_ink(fill: Color, ink: Color) -> Color {
    let light = |c: Color| 2126 * u32::from(c.r) + 7152 * u32::from(c.g) + 722 * u32::from(c.b);
    if light(ink) > light(fill) {
        Color::WHITE
    } else {
        Color::BLACK
    }
}
