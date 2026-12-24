//! The computer's die as the strip draws it (DESKTOP-HOST §3.2; `main`'s `fresh/roller/screen.rs`):
//! pips on a rounded square, tumbling a moment after a click. Drawing reads the time since the
//! click and works out nothing else.

use faraday_atoms::{Anchor, Pressed, Ui};
use faraday_tokens::dims::{
    GAP, GAP_SMALL, ROLLER_BOUNCE, ROLLER_DIE, ROLLER_DIE_RADIUS, ROLLER_PIP, ROLLER_PIP_OFFSET,
    ROLLER_SWAY,
};
use faraday_tokens::motion::MOTION_SHORT4;
use faraday_tokens::palette::Role;

/// The die as it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DieModel {
    /// The face it shows, 1 to 6; 0 before any roll.
    pub face: u8,
    /// The click it tumbles for, told from another by this number; none at rest.
    pub tumble: Option<u32>,
}

/// The die's height with the room for its bounce: the strip grows to it while the die shows.
pub(super) const ROW_H: f32 = ROLLER_DIE + ROLLER_BOUNCE;
/// The room it takes in the row, with the gaps beside it.
pub(super) const ROOM: f32 = GAP_SMALL + ROLLER_DIE + GAP;
/// How long a tumbling die shows one face before the next, ms.
const FACE_MS: u64 = 90;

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

/// Where in its tumble the die is `since` ms after the click: the face shown, its lift and its
/// sway; none once it has landed. No face shown on the way is a value.
fn tumbling(face: u8, since: u64) -> Option<(u8, f32, f32)> {
    if since >= MOTION_SHORT4 {
        return None;
    }
    let t = since as f32 / MOTION_SHORT4 as f32;
    let turned = u8::try_from(since / FACE_MS).unwrap_or(0) + 1;
    Some((
        (face + turned) % 6 + 1,
        ROLLER_BOUNCE * (t * std::f32::consts::PI).sin(),
        ROLLER_SWAY * (t * std::f32::consts::TAU).sin() * (1.0 - t),
    ))
}

/// The die with its row's top-left at (`x`, `y`), in the strip's own scheme: blank and outlined
/// before any roll, outlined in the accent while it tumbles. Takes [`ROW_H`].
pub(super) fn draw<A: Pressed>(m: &DieModel, ui: &mut Ui<'_, A>, (x, y): (f32, f32)) {
    let moving = m.tumble.filter(|_| !ui.reduce_motion()).and_then(|n| {
        let click = Anchor {
            scope: "strip.Die",
            n,
        };
        tumbling(m.face, ui.asked_for(click, true)?)
    });
    if moving.is_some() {
        ui.keep_moving();
    }
    let (face, lift, sway) = moving.unwrap_or((m.face, 0.0, 0.0));
    let (x, y) = (x + sway, y + ROLLER_BOUNCE - lift);
    let edge = if moving.is_some() {
        Role::Primary
    } else {
        Role::OutlineVariant
    };
    ui.fill(
        x,
        y,
        ROLLER_DIE,
        ROLLER_DIE,
        ROLLER_DIE_RADIUS,
        Role::SurfaceContainerHighest,
    );
    ui.stroke(x, y, ROLLER_DIE, ROLLER_DIE, ROLLER_DIE_RADIUS, edge);
    let (cx, cy) = (x + ROLLER_DIE / 2.0, y + ROLLER_DIE / 2.0);
    for &(dx, dy) in pips(face) {
        ui.dot(
            cx + dx * ROLLER_PIP_OFFSET,
            cy + dy * ROLLER_PIP_OFFSET,
            ROLLER_PIP,
            Role::OnSurface,
        );
    }
}
