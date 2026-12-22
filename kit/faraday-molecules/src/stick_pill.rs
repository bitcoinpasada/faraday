//! The stick pill: a stick's pill in its own tone (09 §3.2; `docs/THEMES.md` §6).
//!
//! While the stick is in, the pill is filled in its tone and what it writes is white or black on
//! it; while the flow asks for it, the pill is edged in its tone; otherwise it is quiet. Its
//! text is on-surface or on the tone at 4.5:1 or more in every scheme, 7:1 at High contrast,
//! and nothing in it is see-through.

use faraday_atoms::hits::Shape;
use faraday_atoms::{Offered, Pressed, Shown, Ui};
use faraday_tokens::Theme;
use faraday_tokens::dims::LABEL_M;
use faraday_tokens::palette::{Paint, Role, on_stick, stick};

/// Where a stick stands, as its pill shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StickState {
    /// Neither in nor asked for.
    Quiet,
    /// The flow asks for it.
    Asked,
    /// In.
    Inserted,
}

/// A stick's pill: which stick's tone, where it stands and what it reads. What a press on it
/// does is the `Offered` given to [`draw`] (the model has no press: 09 §3.4).
pub struct StickPillModel<'s> {
    /// The stick's tone, counted from the boot stick's, which is 0.
    pub n: usize,
    /// Where the stick stands.
    pub state: StickState,
    /// The text shown.
    pub label: Shown<'s>,
}

/// A pill's box and inside: its left edge, top, width and height, the room before its dot, the
/// dot's radius and how far in from the left padding its text starts, in units; its text is
/// Label M, as the mode pill's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PillAt {
    /// Left edge.
    pub x: f32,
    /// Top.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
    /// Room from the left edge to the dot.
    pub pad: f32,
    /// The dot's radius.
    pub dot_r: f32,
    /// From the padding to the text, past the dot.
    pub dot_room: f32,
}

/// What a pill of tone `n` in `state` draws in, in `theme`: its text, its edge (none where it has
/// no edge of its own), its body and its dot.
fn paints(n: usize, state: StickState, theme: Theme) -> (Paint, Option<Paint>, Paint, Paint) {
    let tone = stick(n);
    match state {
        StickState::Inserted => {
            let ink = on_stick(theme);
            (ink, None, tone, ink)
        }
        StickState::Asked => (
            Role::OnSurface.paint(),
            Some(tone),
            Role::SurfaceContainerHighest.paint(),
            tone,
        ),
        StickState::Quiet => (
            Role::OnSurfaceVariant.paint(),
            Some(Role::OutlineVariant.paint()),
            Role::SurfaceContainerHighest.paint(),
            tone,
        ),
    }
}

/// Draws the pill in the box `at`: round at its ends, its dot before its label. With a press
/// offered it takes one, its state layer in its text's colour and its focus ring in its shape.
pub fn draw<A: Pressed>(
    m: &StickPillModel<'_>,
    ui: &mut Ui<'_, A>,
    at: PillAt,
    offered: &Offered<A>,
) {
    let PillAt { x, y, w, h, .. } = at;
    let r = h / 2.0;
    let (ink, edge, body, dot) = paints(m.n, m.state, ui.theme);
    ui.showing(&m.label, |ui| {
        ui.fill(x, y, w, h, r, body);
        if let Some(edge) = edge {
            ui.stroke(x, y, w, h, r, edge);
        }
        ui.offered(offered, |ui, press, _| {
            if let Some(a) = press {
                ui.press(Shape::new(x, y, w, h, r), ink, a);
            }
        });
        ui.dot(x + at.pad + at.dot_r, y + h / 2.0, at.dot_r, dot);
        ui.text_mid_as(
            (x + at.pad + at.dot_room, y, h),
            LABEL_M,
            ink,
            m.label.as_str(),
        );
    });
}
