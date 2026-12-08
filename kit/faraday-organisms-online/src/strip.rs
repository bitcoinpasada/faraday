//! Faraday Demo's host strip (09 §3.3): the bar along the window's foot with the mode's name,
//! the stick pills, Samples and Size, and the menu one of them has open above it. A narrow window
//! sheds in the order of [`fit`], and a row still wider than the window scrolls sideways by the
//! two arrows at its ends.

mod edge;
mod fit;
mod mark;
mod menu;

use faraday_atoms::button::{self, ButtonModel};
use faraday_atoms::region::{Extent, Region};
use faraday_atoms::{Anchor, Icon, Look, Offered, Pressed, Shape, Shown, Ui};
use faraday_tokens::dims::{
    BODY_S, BUTTON_PAD, DISABLED_CONTENT, GAP, GAP_SMALL, HOST_CONTROL_H, HOST_MARK_EDGE,
    HOST_STICK_DOT, HOST_STRIP_H, ICON_GLYPH, PAD,
};
use faraday_tokens::palette::Role;

pub use fit::{Fit, Sticks, Widths, fit};
pub use mark::Mark;

use mark::{Marked, marked};

/// The pill the stick pills fold into where the strip is narrow, and what it reads.
pub struct Fold<'s, A> {
    /// Its press, its look and whether it is chosen (its menu is open); its label is
    /// replaced by the one of `labels` or `short`.
    pub button: ButtonModel<'s, A>,
    /// "Sticks · N" for N sticks it holds, from 1: `labels[N - 1]`.
    pub labels: Vec<Shown<'s>>,
    /// "Sticks", where the strip is narrowest.
    pub short: Shown<'s>,
}

/// What the strip holds.
pub struct StripModel<'s, A> {
    /// The mode's name, at the strip's start; empty for none.
    pub head: Shown<'s>,
    /// The stick pills in their order, the boot stick first. A pill is `chosen` while its stick
    /// is in.
    pub sticks: Vec<ButtonModel<'s, A>>,
    /// What the app asks of each stick pill, in the same order; a pill past the end is plain.
    pub marks: Vec<Mark>,
    /// The pill they fold into; none where there is no stick.
    pub fold: Option<Fold<'s, A>>,
    /// The controls after the sticks: Samples. A control that opens a menu is `chosen` while it
    /// is open.
    pub controls: Vec<ButtonModel<'s, A>>,
    /// Size, with the size's name and alone.
    pub size: ButtonModel<'s, A>,
    /// Size, with the shortened name.
    pub size_short: ButtonModel<'s, A>,
    /// The open menu's rows, drawn in a column above the bar; none while no menu is open. A row
    /// is `chosen` where it is the current choice.
    pub menu: Vec<ButtonModel<'s, A>>,
    /// The menu stands over the fold pill rather than at the strip's end.
    pub menu_at_fold: bool,
    /// How far the row is scrolled sideways, dp, as last asked for.
    pub scroll: u16,
    /// The press that scrolls the row to an offset, dp.
    pub pan: fn(u16) -> A,
    /// The row's sideways offset the arrows last asked for, and which ask it was (0: none): a
    /// new ask moves the row there, a finger's drag moves it from where it stands.
    pub scroll_key: u32,
    /// Whether the menu is open. Closed, it still holds the rows it had so it can fade out.
    pub menu_open: bool,
    /// The press that closes the menu, taken on a press outside it while it is open.
    pub menu_away: Option<A>,
    /// The window has the keyboard (false while another window has it).
    pub focus: bool,
    /// A file is dragged over the window.
    pub drop: bool,
}

/// A control whose menu is open is filled in the host's primary, which is the app's inverse
/// primary, its label on the strip's own colour (DESKTOP-HOST §2).
fn look<A>(b: &ButtonModel<'_, A>) -> Look {
    if b.chosen {
        Look::Primary
    } else {
        Look::from(b.style)
    }
}

/// Keys the row's sideways scroll.
const ROW: Anchor = Anchor {
    scope: "strip.Row",
    n: 0,
};

/// The width a stick pill's dot takes in front of its label, and the dot.
const DOT: f32 = HOST_STICK_DOT;
const DOT_ROOM: f32 = DOT + GAP;

/// A stick pill: tonal, with a dot before its name, green while the stick is in and the outline's
/// colour while it is out. Returns its width.
fn stick<A: Pressed>(
    b: &ButtonModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, h): (f32, f32, f32),
    mark: Option<Marked>,
) -> f32 {
    let plain = ButtonModel {
        label: b.label.clone(),
        style: b.style,
        offered: b.offered.clone(),
        chosen: false,
        icon: None,
    };
    let w = ui.button_width(b.label.as_str(), Look::Tonal) + DOT_ROOM;
    let drawn = ui.showing(&b.label, |ui| button::draw(&plain, ui, (x, y, Some(w), h)));
    let dot = if b.chosen { Role::Ok } else { Role::Outline };
    ui.fill(
        x + BUTTON_PAD - DOT / 2.0,
        y + (h - DOT) / 2.0,
        DOT,
        DOT,
        DOT / 2.0,
        dot,
    );
    if let Some(m) = mark {
        marking(ui, (x, y, w, h), m);
    }
    drawn
}

/// A pill's mark: the primary layer over it and the outline round it, `HOST_MARK_EDGE` wide.
fn marking<A: Pressed>(ui: &mut Ui<'_, A>, (x, y, w, h): (f32, f32, f32, f32), m: Marked) {
    ui.fill(x, y, w, h, h / 2.0, Role::Primary.at(m.layer));
    // The outline is drawn a unit wide, once for each unit of its width.
    let rings = HOST_MARK_EDGE.round().max(1.0) as u32;
    for i in 0..rings {
        let inset = i as f32;
        ui.stroke(
            x + inset,
            y + inset,
            w - 2.0 * inset,
            h - 2.0 * inset,
            h / 2.0 - inset,
            Role::Primary.at(m.edge),
        );
    }
}

/// How each stick pill is marked this frame: the entry of the pill begins when it is first asked
/// for, and goes when it is not. Asks another frame while one runs.
fn looks<A: Pressed>(m: &StripModel<'_, A>, ui: &mut Ui<'_, A>) -> Vec<Option<Marked>> {
    let reduce = ui.reduce_motion();
    (0..m.sticks.len())
        .map(|i| {
            let mark = m.marks.get(i).copied().unwrap_or_default();
            let id = Anchor {
                scope: "strip.Mark",
                n: i as u32,
            };
            let since = ui.asked_for(id, mark != Mark::No)?;
            let drawn = marked(mark, since, reduce)?;
            if drawn.moving {
                ui.keep_moving();
            }
            Some(drawn)
        })
        .collect()
}

/// An arrow at the strip's end, in the app's inverse on-surface.
fn arrow<A: Pressed>(
    icon: Icon,
    offered: Offered<A>,
    ui: &mut Ui<'_, A>,
    (x, y, s): (f32, f32, f32),
    app: faraday_tokens::Theme,
) {
    let host = ui.theme;
    ui.theme = app;
    let ink = match &offered {
        Offered::Yes(_) => Role::InverseOnSurface.paint(),
        _ => Role::InverseOnSurface.at(DISABLED_CONTENT),
    };
    if let Offered::Yes(a) = offered {
        ui.press(
            Shape::new(x, y, s, s, s / 2.0),
            Role::InverseOnSurface.paint(),
            a,
        );
    }
    ui.icon(x, y, s, icon, ICON_GLYPH, ink);
    ui.theme = host;
}

/// The fold pill as it reads for `rest` sticks, or "Sticks" alone.
fn folded<'s, A: Pressed>(f: &Fold<'s, A>, rest: usize, short: bool) -> ButtonModel<'s, A> {
    let label = if short {
        f.short.clone()
    } else {
        f.labels
            .get(rest.saturating_sub(1))
            .cloned()
            .unwrap_or_else(|| f.short.clone())
    };
    ButtonModel {
        label,
        style: f.button.style,
        offered: f.button.offered.clone(),
        chosen: f.button.chosen,
        icon: None,
    }
}

/// What the row holds as drawn at a fit.
fn pieces<'a, 's, A: Pressed>(
    m: &'a StripModel<'s, A>,
    fit: Fit,
) -> (Vec<ButtonModel<'s, A>>, Vec<&'a ButtonModel<'s, A>>, bool) {
    let n = m.sticks.len();
    let mut drawn = Vec::new();
    let mut at_fold = false;
    if let Some(f) = &m.fold {
        match fit.sticks {
            Sticks::All => {}
            Sticks::Folded(k) => {
                drawn.push(folded(f, n.saturating_sub(k), false));
                at_fold = true;
            }
            Sticks::Alone => {
                drawn.push(folded(f, n, false));
                at_fold = true;
            }
            Sticks::AloneShort => {
                drawn.push(folded(f, n, true));
                at_fold = true;
            }
        }
    }
    let kept = match fit.sticks {
        Sticks::All => m.sticks.iter().collect(),
        Sticks::Folded(k) => m.sticks.iter().take(k).collect(),
        Sticks::Alone | Sticks::AloneShort => Vec::new(),
    };
    (drawn, kept, at_fold)
}

/// `page` draws in the window less the strip: the canvas shortened by `HOST_STRIP_H`, so what it
/// lays out and draws is wholly above the strip.
pub fn above<A: Pressed>(ui: &mut Ui<'_, A>, page: impl FnOnce(&mut Ui<'_, A>)) {
    ui.above_foot(HOST_STRIP_H, page);
}

/// Draws the strip along the foot of the window: on the whole canvas, where the page above it
/// has drawn in the canvas less the strip ([`Ui::above_foot`]).
pub fn draw<A: Pressed>(m: &StripModel<'_, A>, ui: &mut Ui<'_, A>) {
    ui.whole_canvas(|ui| draw_foot(m, ui));
}

fn draw_foot<A: Pressed>(m: &StripModel<'_, A>, ui: &mut Ui<'_, A>) {
    let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
    // The strip is the window's: `HOST_STRIP_H` along its foot in the app's inverse surface, its
    // 48 dp controls with 8 dp above and below, and what stands on it drawn in the host scheme,
    // the app's theme in the opposite mode (DESKTOP-HOST §2).
    let bar = HOST_CONTROL_H;
    let y = h - HOST_STRIP_H + GAP;
    let app = ui.theme;
    ui.fill(
        0.0,
        h - HOST_STRIP_H,
        w,
        HOST_STRIP_H,
        0.0,
        Role::InverseSurface,
    );
    ui.theme = app.host();
    let room = w - 2.0 * PAD;
    let width = |ui: &Ui<'_, A>, b: &ButtonModel<'_, A>| {
        ui.button_width(b.label.as_str(), look(b)) + GAP_SMALL
    };
    let head_w = if m.head.as_str().is_empty() {
        0.0
    } else {
        ui.measure_as(BODY_S, m.head.as_str()) + GAP
    };
    let stick_w: Vec<f32> = m.sticks.iter().map(|b| width(ui, b) + DOT_ROOM).collect();
    let fold_w = |rest: usize, short: bool| match &m.fold {
        Some(f) => width(ui, &folded(f, rest, short)),
        None => 0.0,
    };
    let widths = Widths {
        head: head_w,
        sticks: &stick_w,
        fold: &fold_w,
        fixed: m.controls.iter().map(|b| width(ui, b)).sum(),
        size: width(ui, &m.size),
        size_short: width(ui, &m.size_short),
    };
    let fit = fit(&widths, room);
    let content = widths.of(fit);
    let (fold_pill, kept, at_fold) = pieces(m, fit);
    // A row wider than the window scrolls between two arrows.
    let reach = bar + GAP_SMALL;
    let scrolls = content > room;
    let (view_x, view_w) = if scrolls {
        (PAD + reach, room - 2.0 * reach)
    } else {
        (PAD, room)
    };
    let max = (content - view_w).max(0.0);
    // Moved by the arrows' ask, and by the wheel and a finger along the row (the runtime pans a
    // region that declares an across extent).
    if scrolls && m.scroll_key != 0 && ui.followed_of(ROW) != m.scroll_key {
        ui.follow_across(ROW, f32::from(m.scroll).min(max), m.scroll_key);
    }
    let offset = if scrolls {
        ui.across_of(ROW).clamp(0.0, max)
    } else {
        0.0
    };
    let mut x = if scrolls {
        view_x - offset
    } else {
        // The whole row centred.
        PAD + (room - content) / 2.0
    };
    let clip = ui.rect(view_x, y - GAP_SMALL, view_w, bar + 2.0 * GAP_SMALL);
    let mark = ui.presses_mark();
    let open = scrolls.then(|| ui.region_open(Region::new(ROW, clip).on(Role::InverseSurface)));
    if fit.head && head_w > 0.0 {
        ui.showing(&m.head, |ui| {
            let cy = y + (bar - ui.line_as(BODY_S)) / 2.0;
            // The name reads in the app's inverse on-surface, on the strip's own fill.
            let host = ui.theme;
            ui.theme = app;
            ui.text_as(x, cy, BODY_S, Role::InverseOnSurface, m.head.as_str());
            ui.theme = host;
        });
        x += head_w;
    }
    let looks = looks(m, ui);
    let shown = kept.len();
    for (i, b) in kept.into_iter().enumerate() {
        x += stick(b, ui, (x, y, bar), looks[i]) + GAP_SMALL;
    }
    let mut fold_x = None;
    for b in &fold_pill {
        fold_x = Some(x);
        // The pill the sticks fold into carries the strongest mark of the sticks it holds.
        let held = looks[shown.min(looks.len())..]
            .iter()
            .flatten()
            .copied()
            .max_by(|a, b| a.layer.total_cmp(&b.layer));
        let w = ui.showing(&b.label, |ui| {
            button::draw_as(b, ui, (x, y, None, bar), look(b))
        });
        if let Some(mk) = held {
            marking(ui, (x, y, w, bar), mk);
        }
        x += w + GAP_SMALL;
    }
    for b in &m.controls {
        x += ui.showing(&b.label, |ui| {
            button::draw_as(b, ui, (x, y, None, bar), look(b))
        }) + GAP_SMALL;
    }
    let size = if fit.size_short {
        &m.size_short
    } else {
        &m.size
    };
    ui.showing(&size.label, |ui| {
        button::draw_as(size, ui, (x, y, None, bar), look(size))
    });
    if let Some(open) = open {
        ui.clip_presses_since(mark, clip);
        ui.region_close(
            open,
            Extent {
                down: 0.0,
                across: max,
            },
        );
        let step = (view_w * 0.6).max(1.0);
        let to = |at: f32| (m.pan)(at.round().clamp(0.0, f32::from(u16::MAX)) as u16);
        let back = if offset > 0.0 {
            Offered::Yes(to((offset - step).max(0.0)))
        } else {
            Offered::No
        };
        let forward = if offset < max {
            Offered::Yes(to((offset + step).min(max)))
        } else {
            Offered::No
        };
        arrow(Icon::ChevronLeft, back, ui, (PAD, y, bar), app);
        arrow(
            Icon::ChevronRight,
            forward,
            ui,
            (w - PAD - bar, y, bar),
            app,
        );
    }
    // The menu stands up from the bar, at the strip's end or over the fold pill.
    let over = fold_x.filter(|_| m.menu_at_fold && at_fold);
    let menu = menu::draw(m, ui, (w, y), over);
    // The app's frame's edges are the app's own scheme, over what the page drew.
    ui.theme = app;
    edge::draw(ui, (w, h), (m.focus, m.drop), menu);
    ui.theme = app;
}

#[cfg(test)]
mod mark_tests;
#[cfg(test)]
mod menu_tests;
#[cfg(test)]
mod tests;
