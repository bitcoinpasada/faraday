//! The dice sheet organism (09 §3.3): the booklet's dice de-biasing worksheet filling live, as
//! `main`'s `codex32/dice_screen.rs` drew it. A head row ("Dice de-biasing" and a chevron, one
//! press that opens or closes the sheet); open, the 32-leaf tree with the path of the bits known
//! so far, and the five die tracks (the free space, pads 1 to 6 as diamonds, pads 7 to 20 as
//! hexagons), each die's marker on its first roll and the die on its second. Drawing only: every
//! value comes from the model, and nothing here works out more than where a shape goes.

use faraday_atoms::{Pressed, Ui};
use faraday_text::Text;
use faraday_tokens::dims::{
    BODY_M, BODY_S, CODEX32_FREE_R, CODEX32_FREE_X, CODEX32_FREE_Y, CODEX32_HEX_PITCH,
    CODEX32_HEX_RAISE, CODEX32_HEX_SIDE, CODEX32_HEX_W, CODEX32_HEX_X, CODEX32_HEX_Y,
    CODEX32_MARKER, CODEX32_MARKER_STROKE, CODEX32_PADS_HEAD_X, CODEX32_PADS_LARGE_HEAD_X,
    CODEX32_PANEL_GAP, CODEX32_PATH_STROKE, CODEX32_RADIUS, CODEX32_SWATCH, CODEX32_TAB_GLYPH,
    CODEX32_TRACK_DIE, CODEX32_TRACK_GAP, CODEX32_TRACK_LABEL_W, CODEX32_TRACK_SPACE,
    CODEX32_TRACK_TOP, CODEX32_TRACK_UNIT, CODEX32_TRACK_UNIT_MIN, CODEX32_TREE_LEVEL,
    CODEX32_TREE_LINE, CODEX32_TREE_MAX_W, CODEX32_TREE_NODE, GAP, GAP_SMALL, ICON_SMALL, TOUCH,
};
use faraday_tokens::palette::{Color, Paint, Role};
use faraday_tokens::type_roles::{LABEL_M, TITLE_S};

/// The booklet's dice: five, one bit each, five bits to a character.
const DICE: usize = 5;

/// A die's body and the ink of its numbers, red, green, blue, for the colour at `place` in the
/// order red, orange, yellow, green, blue, purple, white, black.
#[must_use]
pub fn die_paint(place: usize) -> ((u8, u8, u8), (u8, u8, u8)) {
    use faraday_tokens::palette as p;
    let (body, ink) = match place {
        0 => (p::CODEX32_DIE_RED, p::CODEX32_DIE_INK_LIGHT),
        1 => (p::CODEX32_DIE_ORANGE, p::CODEX32_DIE_INK_DARK),
        2 => (p::CODEX32_DIE_YELLOW, p::CODEX32_DIE_INK_DARK),
        3 => (p::CODEX32_DIE_GREEN, p::CODEX32_DIE_INK_LIGHT),
        4 => (p::CODEX32_DIE_BLUE, p::CODEX32_DIE_INK_LIGHT),
        5 => (p::CODEX32_DIE_PURPLE, p::CODEX32_DIE_INK_LIGHT),
        6 => (p::CODEX32_DIE_WHITE, p::CODEX32_DIE_INK_DARK),
        _ => (p::CODEX32_DIE_BLACK, p::CODEX32_DIE_INK_LIGHT),
    };
    ((body.r, body.g, body.b), (ink.r, ink.g, ink.b))
}

/// One die of the five: its name, colour and what it has rolled for the character in progress.
pub struct DieTrack {
    /// "Die 3".
    pub name: Text,
    /// The die's body, red, green, blue: the same in every theme.
    pub body: (u8, u8, u8),
    /// The ink of its numbers, red, green, blue.
    pub ink: (u8, u8, u8),
    /// Its first roll, if rolled.
    pub first: Option<u8>,
    /// Its second roll, if rolled.
    pub second: Option<u8>,
    /// Its bit, once its pair is in and not equal.
    pub bit: Option<u8>,
}

/// The words the sheet draws, from the strings.
pub struct DiceWords {
    /// The head row: "Dice de-biasing".
    pub head: &'static str,
    /// "Die tracks".
    pub tracks: &'static str,
    /// "Free space".
    pub free: &'static str,
    /// "Die pads".
    pub pads: &'static str,
    /// "Die pads (d7+)".
    pub pads_large: &'static str,
    /// What a hidden bit shows.
    pub mask: &'static str,
}

/// The model.
pub struct DiceSheetModel<'s, A> {
    /// The words.
    pub words: DiceWords,
    /// The sheet is open under its head row.
    pub open: bool,
    /// The head row's press.
    pub toggle: A,
    /// The faces of the dice: the pads that are reached.
    pub faces: u8,
    /// The five dice.
    pub dice: Vec<DieTrack>,
    /// The tree's 32 leaves, in the booklet's order.
    pub leaves: &'s [u8],
    /// The sheets are masked: no path, no rolls.
    pub masked: bool,
    /// The line naming the leaf reached, once die 5's bit is in.
    pub path_line: Option<Text>,
    /// The room the dice's tracks may take at most, units a booklet unit (a column sized to a
    /// window sets less); none for the full size.
    pub unit: Option<f32>,
}

/// Draws the model from (x, y), `w` wide. Returns its height.
pub fn draw<A: Pressed>(
    m: &DiceSheetModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let mut cy = y;
    ui.text_mid_as((x, cy, TOUCH), TITLE_S, Role::OnSurface, m.words.head);
    let icon = if m.open {
        faraday_draw::icons::Icon::ChevronUp
    } else {
        faraday_draw::icons::Icon::ChevronRight
    };
    ui.icon(
        x + w - ICON_SMALL,
        cy + (TOUCH - ICON_SMALL) / 2.0,
        ICON_SMALL,
        icon,
        CODEX32_TAB_GLYPH,
        Role::OnSurfaceVariant,
    );
    ui.press_box(x, cy, w, TOUCH, m.toggle.clone());
    cy += TOUCH;
    if m.open {
        // The path and the rolls make a share's character: they are as secret as it.
        let secret = !m.masked && m.dice.iter().any(|d| d.first.is_some());
        cy += ui.marking(secret, |ui| {
            let tree = tree(m, ui, x, cy, w.min(CODEX32_TREE_MAX_W));
            tree + tracks(m, ui, x, cy + tree, w)
        });
        cy += GAP;
    }
    cy - y
}

/// The bits known from die 1 on; none where the sheets are masked.
fn bits(m: &DiceSheetModel<'_, impl Pressed>) -> [Option<u8>; DICE] {
    let mut out = [None; DICE];
    if m.masked {
        return out;
    }
    for (slot, d) in out.iter_mut().zip(&m.dice) {
        *slot = d.bit;
    }
    out
}

/// A die's colour as a small swatch centred at (`cx`, `cy`), ringed so a white die shows on a
/// light page.
fn swatch<A: Pressed>(ui: &mut Ui<'_, A>, cx: f32, cy: f32, body: (u8, u8, u8)) {
    let r = CODEX32_SWATCH / 2.0 + 1.0;
    ui.dot(cx, cy, r + 1.0, Role::OutlineVariant);
    ui.dot(cx, cy, r, fixed(body));
}

fn fixed(c: (u8, u8, u8)) -> Paint {
    Paint::Fixed(Color::rgb(c.0, c.1, c.2))
}

/// A closed shape through `pts` (units), filled where `fill_c` is given and outlined in `edge`.
fn shape<A: Pressed>(ui: &mut Ui<'_, A>, pts: &[(f32, f32)], fill_c: Option<Paint>, edge: Paint) {
    let (f, ox, oy) = (ui.f, ui.ox, ui.oy + ui.oy_px as f32 / ui.f);
    let px: Vec<(f32, f32)> = pts
        .iter()
        .map(|&(x, y)| ((x + ox) * f, (y + oy) * f))
        .collect();
    if let Some(c) = fill_c {
        let c = ui.col(c);
        ui.c.fill_contours(&[&px], c);
    }
    let e = ui.col(edge);
    for (i, &(x0, y0)) in px.iter().enumerate() {
        let (x1, y1) = px[(i + 1) % px.len()];
        ui.c.line(x0, y0, x1, y1, f, e);
    }
}

/// A ring centred at (`cx`, `cy`), `r` across its middle, `width` thick.
fn ring<A: Pressed>(ui: &mut Ui<'_, A>, (cx, cy): (f32, f32), r: f32, width: f32, c: Paint) {
    let rect = ui.rect(cx - r, cy - r, 2.0 * r, 2.0 * r);
    let c = ui.col(c);
    let f = ui.f;
    ui.c.stroke_rounded_rect(rect, r * f, width * f, c);
}

/// `s` centred on (`cx`, `cy`) in the caption size: a pad's number is part of the booklet's
/// drawing, sized with its pad, so it keeps its size at every text size.
fn centred<A: Pressed>(ui: &mut Ui<'_, A>, (cx, cy): (f32, f32), s: &str, ink: Paint) {
    ui.fixed_text(|ui| {
        let w = ui.measure_as(LABEL_M, s);
        let h = ui.line_as(LABEL_M);
        ui.text_as(cx - w / 2.0, cy - h / 2.0, LABEL_M, ink, s);
    });
}

/// Where pad `pad` (1 to 20) of a track sits, in the booklet's units from the track's left end
/// and its low pads' centre line (up is positive): its outline, and its centre.
fn pad_shape(pad: u8) -> (Vec<(f32, f32)>, (f32, f32)) {
    let i = f32::from(pad);
    let even = pad.is_multiple_of(2);
    if pad <= 6 {
        // A diamond, its left corner on the centre line, every other one raised by its height
        // and a gap.
        let step = 1.0 + CODEX32_TRACK_GAP;
        let (lx, base) = (i * step, if even { step } else { 0.0 });
        let pts = vec![
            (lx, base),
            (lx + 1.0, base + 1.0),
            (lx + 2.0, base),
            (lx + 1.0, base - 1.0),
        ];
        (pts, (lx + 1.0, base))
    } else {
        // A hexagon, pointed at top and bottom.
        let (s, hw) = (CODEX32_HEX_SIDE, CODEX32_HEX_W);
        let ox = CODEX32_HEX_X + i * CODEX32_HEX_PITCH;
        let oy = CODEX32_HEX_Y + if even { CODEX32_HEX_RAISE } else { 0.0 };
        let pts = vec![
            (ox, oy),
            (ox, oy + s),
            (ox + hw / 2.0, oy + s + s / 2.0),
            (ox + hw, oy + s),
            (ox + hw, oy),
            (ox + hw / 2.0, oy - s / 2.0),
        ];
        (pts, (ox + hw / 2.0, oy + s / 2.0))
    }
}

/// How far a track runs for dice of `faces` faces, in the booklet's units from its left end: to
/// the right edge of its last pad, the diamonds' (pads 1 to 6) or the hexagons' (7 and up).
#[must_use]
pub fn track_units(faces: u8) -> f32 {
    let step = 1.0 + CODEX32_TRACK_GAP;
    let low = f32::from(faces.min(6)) * step + 2.0;
    if faces <= 6 {
        return low;
    }
    let high = CODEX32_HEX_X + f32::from(faces.min(20)) * CODEX32_HEX_PITCH + CODEX32_HEX_W;
    low.max(high)
}

/// The five die tracks, as the booklet draws them under "Die tracks": a rule, "Die pads" over the
/// diamonds and "Die pads (d7+)" over the hexagons; each track the die's name and colour and the
/// bit after it.
fn tracks<A: Pressed>(
    m: &DiceSheetModel<'_, A>,
    ui: &mut Ui<'_, A>,
    x: f32,
    y: f32,
    w: f32,
) -> f32 {
    let lw = CODEX32_TRACK_LABEL_W;
    let span = track_units(m.faces);
    let unit = m.unit.unwrap_or(CODEX32_TRACK_UNIT);
    let u = ((w - lw - CODEX32_PANEL_GAP) / span)
        .min(unit)
        .max(CODEX32_TRACK_UNIT_MIN.min(unit));
    let tx = x + lw;
    let mut cy = y + GAP;
    ui.text_as(x, cy, TITLE_S, Role::OnSurface, m.words.tracks);
    cy += ui.line_as(TITLE_S);
    ui.fill(x, cy, lw + span * u, 1.0, 0.0, Role::OutlineVariant);
    cy += GAP_SMALL;
    // The heads over the pads, where the booklet sets them; the d7+ group's only where the dice
    // reach it.
    let heads = [
        (0.0, m.words.free),
        (CODEX32_PADS_HEAD_X, m.words.pads),
        (CODEX32_PADS_LARGE_HEAD_X, m.words.pads_large),
    ];
    let heads = if m.faces > 6 { &heads[..] } else { &heads[..2] };
    for (i, &(hx, s)) in heads.iter().enumerate() {
        let next = heads.get(i + 1).map_or(f32::MAX, |n| tx + n.0 * u);
        let sw = ui.measure_as(LABEL_M, s);
        if tx + hx * u + sw + GAP_SMALL <= next {
            ui.text_as(tx + hx * u, cy, LABEL_M, Role::OnSurfaceVariant, s);
        }
    }
    cy += ui.line_as(LABEL_M) + GAP_SMALL;
    let th = (CODEX32_TRACK_TOP + 1.0) * u;
    for die in &m.dice {
        let lh = ui.line_as(LABEL_M);
        swatch(ui, x + CODEX32_SWATCH, cy + th / 2.0 - lh / 2.0, die.body);
        let nx = x + 2.0 * CODEX32_SWATCH + GAP_SMALL;
        let room = tx - nx - GAP_SMALL;
        ui.text_fit_as(
            (nx, cy + th / 2.0 - lh, lh, room),
            LABEL_M,
            Role::OnSurface,
            &die.name,
        );
        track(m, ui, (tx, cy, u), die);
        if let Some(b) = die.bit {
            let text = if m.masked {
                Text::of(m.words.mask)
            } else {
                Text::formatted(format_args!("{b}"))
            };
            let bx = tx + span * u + GAP;
            ui.text_mid_as((bx, cy, th), BODY_M.mono(), Role::Primary, &text);
        }
        cy += th + CODEX32_TRACK_SPACE;
    }
    cy - y
}

/// One die's track with its top-left at (`tx`, `top`), `u` units to the booklet's unit: its free
/// space, pads 1 to the dice's faces, the die's marker ringed in its colour on its first value
/// (on the free space before it), and the die in its colour on its second.
fn track<A: Pressed>(
    m: &DiceSheetModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (tx, top, u): (f32, f32, f32),
    die: &DieTrack,
) {
    // The booklet's y runs up from the low pads' centre line.
    let at = |(bx, by): (f32, f32)| (tx + bx * u, top + (CODEX32_TRACK_TOP - by) * u);
    let free = at((CODEX32_FREE_X, CODEX32_FREE_Y));
    ring(
        ui,
        free,
        CODEX32_FREE_R * u,
        1.0,
        Role::OutlineVariant.paint(),
    );
    // Only the pads the dice's faces reach.
    for pad in 1..=m.faces.min(20) {
        let (pts, c) = pad_shape(pad);
        let pts: Vec<(f32, f32)> = pts.into_iter().map(at).collect();
        shape(
            ui,
            &pts,
            Some(Role::SurfaceContainerHighest.paint()),
            Role::OutlineVariant.paint(),
        );
        centred(ui, at(c), &pad.to_string(), Role::OnSurfaceVariant.paint()); // public text: the pad's printed number
    }
    let body = fixed(die.body);
    // The marker: on the first value's pad, on the free space before; a masked sheet shows
    // where neither is.
    if !(m.masked && die.first.is_some()) {
        let marker = die.first.map_or(free, |v| at(pad_shape(v).1));
        let r = CODEX32_MARKER * u / 2.0;
        let stroke = CODEX32_MARKER_STROKE;
        ring(ui, marker, r + stroke, stroke, Role::OutlineVariant.paint());
        ring(ui, marker, r, stroke, body);
    }
    // The die, on its second value's pad.
    if let (Some(v), false) = (die.second, m.masked) {
        let (cx, cy) = at(pad_shape(v).1);
        let side = CODEX32_TRACK_DIE * u;
        let (dx, dy) = (cx - side / 2.0, cy - side / 2.0);
        ui.fill(dx, dy, side, side, CODEX32_RADIUS, body);
        ui.stroke(dx, dy, side, side, CODEX32_RADIUS, Role::OutlineVariant);
        centred(
            ui,
            (cx, cy),
            &Text::formatted(format_args!("{v}")),
            fixed(die.ink),
        );
    }
}

/// The 32 leaves in the booklet's order from (x, y), `lw` apart; the leaf `reached`, if any,
/// filled in the path's colour.
fn leaves<A: Pressed>(
    m: &DiceSheetModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, ly, lw): (f32, f32, f32),
    reached: Option<usize>,
) {
    let lh = ui.line_as(BODY_S.mono());
    for (i, &leaf) in m.leaves.iter().enumerate() {
        let s = Text::from_char_uppercase(char::from(leaf));
        let on = reached == Some(i);
        let cw = ui.measure_as(BODY_S.mono(), &s);
        let lx = x + i as f32 * lw + (lw - cw) / 2.0;
        if on {
            let side = lw.max(lh);
            let (fx, fy) = (
                x + i as f32 * lw + (lw - side) / 2.0,
                ly + (lh - side) / 2.0,
            );
            ui.fill(fx, fy, side, side, side / 2.0, Role::Tertiary);
        }
        let ink = if on {
            Role::OnTertiary
        } else {
            Role::OnSurface
        };
        ui.text_as(lx, ly, BODY_S.mono(), ink, &s);
    }
}

/// The tree of 31 nodes over the 32 leaves, in the booklet's proportions, its lines in
/// outline-variant, the path from the root for each bit known from die 1 on in tertiary, and the
/// leaf reached filled in it and named once die 5's bit is in. The line naming it keeps its room
/// before it is named, so nothing under the tree moves as a character is rolled.
fn tree<A: Pressed>(m: &DiceSheetModel<'_, A>, ui: &mut Ui<'_, A>, x: f32, y: f32, w: f32) -> f32 {
    let bits = bits(m);
    let n = m.leaves.len().max(1);
    let lw = w / n as f32;
    let lv = CODEX32_TREE_LEVEL * lw;
    let top = y + CODEX32_TREE_NODE;
    let node = |level: usize, idx: usize| -> (f32, f32) {
        let span = n >> level;
        (
            x + (idx * span) as f32 * lw + span as f32 * lw / 2.0,
            top + level as f32 * lv,
        )
    };
    let (f, ox, oy) = (ui.f, ui.ox, ui.oy + ui.oy_px as f32 / ui.f);
    let line = ui.col(Role::OutlineVariant);
    let ink = ui.col(Role::Tertiary);
    let mut at = 0usize;
    let mut path = true;
    // The path's nodes, root first, as far as the bits from die 1 run.
    let mut on = vec![(0usize, 0usize)];
    for (level, bit) in bits.iter().enumerate() {
        for idx in 0..(1usize << level) {
            let (px, py) = node(level, idx);
            for c in 0..2 {
                let (cx, cyy) = node(level + 1, idx * 2 + c);
                ui.c.line(
                    (px + ox) * f,
                    (py + oy) * f,
                    (cx + ox) * f,
                    (cyy + oy) * f,
                    CODEX32_TREE_LINE * f,
                    line,
                );
            }
        }
        match *bit {
            Some(b) if path => {
                at = at * 2 + usize::from(b);
                on.push((level + 1, at));
            }
            _ => path = false,
        }
    }
    for pair in on.windows(2) {
        let ((pl, pi), (cl, ci)) = (pair[0], pair[1]);
        let ((px, py), (cx, cyy)) = (node(pl, pi), node(cl, ci));
        ui.c.line(
            (px + ox) * f,
            (py + oy) * f,
            (cx + ox) * f,
            (cyy + oy) * f,
            CODEX32_PATH_STROKE * f,
            ink,
        );
    }
    for level in 0..DICE {
        for idx in 0..(1usize << level) {
            let (px, py) = node(level, idx);
            let role = if on.contains(&(level, idx)) && bits[0].is_some() {
                Role::Tertiary
            } else {
                Role::OnSurface
            };
            ui.dot(px, py, CODEX32_TREE_NODE, role);
        }
    }
    let ly = top + DICE as f32 * lv + GAP_SMALL;
    leaves(m, ui, (x, ly, lw), path.then_some(at));
    let mut h = ly - y + ui.line_as(BODY_S.mono()) + GAP_SMALL;
    match (&m.path_line, path && bits.iter().all(Option::is_some)) {
        (Some(s), true) => {
            h += ui.wrap_as((x, y + h, w), BODY_M.mono(), Role::Tertiary, s) + GAP_SMALL;
        }
        _ => h += ui.line_as(BODY_M.mono()) + GAP_SMALL,
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, frame};

    fn model(first: Option<u8>, masked: bool) -> DiceSheetModel<'static, P> {
        let die = |n: u8| DieTrack {
            name: Text::formatted(format_args!("Die {n}")),
            body: (0, 0, 0),
            ink: (255, 255, 255),
            first: first.filter(|_| n == 1),
            second: None,
            bit: None,
        };
        DiceSheetModel {
            words: DiceWords {
                head: "Dice",
                tracks: "Tracks",
                free: "Free",
                pads: "Pads",
                pads_large: "Pads (d7+)",
                mask: "\u{2022}",
            },
            open: true,
            toggle: P(1),
            faces: 6,
            dice: (1..=5).map(die).collect(),
            leaves: &[b'q'; 32],
            masked,
            path_line: None,
            unit: None,
        }
    }

    /// Invariant: The dice sheet with one face rolled says its frame shows a secret; with none rolled, or masked, it does not.
    /// Regression: The rolls that make a share's character were drawn as plain text, so the runtime could keep the frame (the commit that fixed it).
    /// Owner: kit
    #[test]
    fn a_dice_sheet_with_a_roll_marks_its_frame_a_secret() {
        let drawn = |m: &DiceSheetModel<'_, P>| {
            let mut c = canvas(160);
            let out = frame(&mut c, &at_rest(None), |ui| {
                draw(m, ui, (0.0, 0.0, 600.0));
            });
            (out.secret, c.ink().iter().any(|i| i.secret))
        };
        assert_eq!(drawn(&model(Some(4), false)), (true, true));
        assert_eq!(drawn(&model(Some(4), true)), (false, false));
        assert_eq!(drawn(&model(None, false)), (false, false));
    }
}
