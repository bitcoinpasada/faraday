//! The computer's dice as they are drawn (`main`'s `fresh/roller/screen.rs` and
//! `five_screen.rs`; `docs/DESIGN.md` §4.3): pips on a rounded square, tumbling while a click
//! rolls. Drawing reads the roller; it works nothing out. A host (Faraday Demo's strip, the
//! codex32 worksheet) calls these where its own layout stands them.

use faraday_organisms::{
    Pressed, ROLLER_BOUNCE, ROLLER_DIE, ROLLER_DIE_RADIUS, ROLLER_FIVE_GAP, ROLLER_PAIR_DIE,
    ROLLER_PIP, ROLLER_PIP_OFFSET, ROLLER_SWAY, Role, Ui,
};

use crate::five::FiveRoller;
use crate::roller::Roller;

/// Where the pips of each face stand, in steps of the pip offset from the die's centre.
fn pips(face: u8) -> &'static [(f32, f32)] {
    const TL: (f32, f32) = (-1.0, -1.0);
    const TR: (f32, f32) = (1.0, -1.0);
    const ML: (f32, f32) = (-1.0, 0.0);
    const MR: (f32, f32) = (1.0, 0.0);
    const BL: (f32, f32) = (-1.0, 1.0);
    const BR: (f32, f32) = (1.0, 1.0);
    const C: (f32, f32) = (0.0, 0.0);
    match face {
        1 => &[C],
        2 => &[TL, BR],
        3 => &[TL, C, BR],
        4 => &[TL, TR, BL, BR],
        5 => &[TL, TR, C, BL, BR],
        6 => &[TL, TR, ML, MR, BL, BR],
        _ => &[],
    }
}

/// The die's height with the room for its bounce: a host's strip grows to it while the die shows.
pub const ROW_H: f32 = ROLLER_DIE + ROLLER_BOUNCE;

/// How far a die at `progress` of its tumble is lifted and swayed.
fn tumble(progress: f32) -> (f32, f32) {
    (
        ROLLER_BOUNCE * (progress * std::f32::consts::PI).sin(),
        ROLLER_SWAY * (progress * std::f32::consts::TAU).sin() * (1.0 - progress),
    )
}

/// One die of side `side` with its top-left at (`x`, `y`) showing `face` (0: blank), outlined in
/// the accent while it tumbles.
fn die<A: Pressed>(ui: &mut Ui<'_, A>, (x, y, side): (f32, f32, f32), face: u8, tumbling: bool) {
    let scale = side / ROLLER_DIE;
    let r = ROLLER_DIE_RADIUS * scale;
    if face == 0 {
        ui.stroke(x, y, side, side, r, Role::OutlineVariant);
        return;
    }
    ui.fill(x, y, side, side, r, Role::SurfaceContainerHighest);
    ui.stroke(
        x,
        y,
        side,
        side,
        r,
        if tumbling {
            Role::Primary
        } else {
            Role::OutlineVariant
        },
    );
    let (cx, cy) = (x + side / 2.0, y + side / 2.0);
    for &(dx, dy) in pips(face) {
        ui.dot(
            cx + dx * ROLLER_PIP_OFFSET * scale,
            cy + dy * ROLLER_PIP_OFFSET * scale,
            ROLLER_PIP * scale,
            Role::OnSurface,
        );
    }
}

/// The one die with its top-left at (`x`, `y`), tumbling as the roller's tumble goes. Takes
/// [`ROW_H`].
pub fn die_alone<A: Pressed>(ui: &mut Ui<'_, A>, (x, y): (f32, f32), r: &Roller) {
    let (lift, sway) = tumble(r.progress());
    die(
        ui,
        (x + sway, y + ROLLER_BOUNCE - lift, ROLLER_DIE),
        r.shown(),
        r.rolling(),
    );
}

/// The five dice of the five-dice roller side by side from (`x`, `y`), each tumbling where the
/// roller tumbles it. Takes [`ROW_H`]'s worth of height for the pair die's size.
pub fn five_dice<A: Pressed>(ui: &mut Ui<'_, A>, (x, y): (f32, f32), r: &FiveRoller, dice: usize) {
    let (lift, sway) = tumble(r.progress());
    for i in 0..dice {
        let tumbling = r.tumbling(i);
        let (l, s) = if tumbling { (lift, sway) } else { (0.0, 0.0) };
        let at = x + i as f32 * (ROLLER_PAIR_DIE + ROLLER_FIVE_GAP);
        die(
            ui,
            (at + s, y + ROLLER_BOUNCE - l, ROLLER_PAIR_DIE),
            r.shown(i),
            tumbling,
        );
    }
}
