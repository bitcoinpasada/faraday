//! Faraday Demo's host strip (09 §3.3): the bar along the window's foot with the mode's name,
//! the stick pills, Samples and Size, then the practice aids of the screen on show in a section of
//! their own, and the menu one of them has open above it. A narrow window sheds in the order of
//! [`fit`], and a row still wider than the window scrolls sideways by the two arrows at its ends.

mod die;
mod edge;
mod fit;
mod mark;
mod menu;

use faraday_atoms::button::{self, ButtonModel};
use faraday_atoms::region::{Extent, Region};
use faraday_atoms::{Anchor, Icon, Look, Offered, Pressed, Shape, Shown, Style, Ui};
use faraday_tokens::dims::{
    BODY_S, BUTTON_PAD, DISABLED_CONTENT, GAP, GAP_SMALL, HOST_CONTROL_H, HOST_MARK_EDGE,
    HOST_STICK_DOT, HOST_STRIP_H, ICON_GLYPH, PAD, RADIUS,
};
use faraday_tokens::palette::Role;

pub use die::DieModel;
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

/// One of the screen's practice aids (`docs/MODES.md` §6.3): its button, and its words where the
/// strip is narrow.
pub struct AidButton<'s, A> {
    /// Its words, its press and its look.
    pub button: ButtonModel<'s, A>,
    /// Its words where the strip is narrow ("Sample").
    pub short: Shown<'s>,
    /// The step's main press (codex32's Next, Roll): the last aid to give up its place.
    pub main: bool,
}

/// The practice aids of the screen on show, in a section of their own after Size (DESKTOP-HOST
/// §3), under the mode's name.
pub struct AidsModel<'s, A> {
    /// The aids, in the order the screen handed them; none where it hands none, and then the
    /// section is not drawn.
    pub buttons: Vec<AidButton<'s, A>>,
    /// The lines saying what Practice puts in place of the person's own, in the room left, each
    /// drawn whole where it fits.
    pub lines: Vec<Shown<'s>>,
    /// More, which opens the menu of the aids with no room (and Samples, narrowest); `chosen`
    /// while its menu is open. None: every aid keeps its place.
    pub more: Option<ButtonModel<'s, A>>,
    /// More's menu is the one drawn, open or fading out.
    pub more_drawn: bool,
    /// The computer's die, first in the section on a step that takes dice (DESKTOP-HOST §3.2);
    /// the strip is taller while it stands.
    pub die: Option<DieModel>,
    /// The button that opens the choices of rolls per click, beside the die's Roll; `chosen` while
    /// its menu is open.
    pub rolls: Option<ButtonModel<'s, A>>,
    /// The choices, the rows of its menu.
    pub choices: Vec<ButtonModel<'s, A>>,
    /// The choices' menu is the one drawn, open or fading out.
    pub rolls_drawn: bool,
}

impl<A> AidsModel<'_, A> {
    /// No aids and no More.
    #[must_use]
    pub fn none() -> Self {
        AidsModel {
            buttons: Vec::new(),
            lines: Vec::new(),
            more: None,
            more_drawn: false,
            die: None,
            rolls: None,
            choices: Vec::new(),
            rolls_drawn: false,
        }
    }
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
    pub pan: Box<dyn Fn(u16) -> A + 's>,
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
    /// The practice aids of the screen on show.
    pub aids: AidsModel<'s, A>,
}

/// An offer with its press lifted into a parent's.
fn lift_offered<A, B>(offered: Offered<A>, lift: fn(A) -> B) -> Offered<B> {
    match offered {
        Offered::Yes(a) => Offered::Yes(lift(a)),
        Offered::Refused(a, drawn) => Offered::Refused(lift(a), drawn),
        Offered::No => Offered::No,
    }
}

/// A button with its press lifted into a parent's.
fn lift_button<'s, A, B>(b: ButtonModel<'s, A>, lift: fn(A) -> B) -> ButtonModel<'s, B> {
    ButtonModel {
        label: b.label,
        style: b.style,
        offered: lift_offered(b.offered, lift),
        chosen: b.chosen,
        icon: b.icon,
    }
}

/// Buttons with their presses lifted into a parent's.
fn lift_all<'s, A, B>(v: Vec<ButtonModel<'s, A>>, lift: fn(A) -> B) -> Vec<ButtonModel<'s, B>> {
    v.into_iter().map(|b| lift_button(b, lift)).collect()
}

impl<A> StripModel<'_, A> {
    /// The strip's height, dp: `HOST_STRIP_H`, or the die's row with a gap above and below while the
    /// die stands in it.
    #[must_use]
    pub fn height(&self) -> f32 {
        if self.aids.die.is_some() {
            die::ROW_H + 2.0 * GAP
        } else {
            HOST_STRIP_H
        }
    }
}

impl<'s, A: Pressed> StripModel<'s, A> {
    /// The strip with every press lifted into a parent's: the frame that stands the strip beside
    /// the page's aids, whose presses are the frame's, draws them as one row.
    #[must_use]
    pub fn lifted<B: Pressed>(self, lift: fn(A) -> B) -> StripModel<'s, B> {
        let pan = self.pan;
        StripModel {
            head: self.head,
            sticks: lift_all(self.sticks, lift),
            marks: self.marks,
            fold: self.fold.map(|f| Fold {
                button: lift_button(f.button, lift),
                labels: f.labels,
                short: f.short,
            }),
            controls: lift_all(self.controls, lift),
            size: lift_button(self.size, lift),
            size_short: lift_button(self.size_short, lift),
            menu: lift_all(self.menu, lift),
            menu_at_fold: self.menu_at_fold,
            scroll: self.scroll,
            pan: Box::new(move |at| lift(pan(at))),
            scroll_key: self.scroll_key,
            menu_open: self.menu_open,
            menu_away: self.menu_away.map(lift),
            focus: self.focus,
            drop: self.drop,
            aids: AidsModel {
                buttons: self
                    .aids
                    .buttons
                    .into_iter()
                    .map(|a| AidButton {
                        button: lift_button(a.button, lift),
                        short: a.short,
                        main: a.main,
                    })
                    .collect(),
                lines: self.aids.lines,
                more: self.aids.more.map(|b| lift_button(b, lift)),
                more_drawn: self.aids.more_drawn,
                die: self.aids.die,
                rolls: self.aids.rolls.map(|b| lift_button(b, lift)),
                choices: lift_all(self.aids.choices, lift),
                rolls_drawn: self.aids.rolls_drawn,
            },
        }
    }
}

/// The same press and look under other words: an aid's short words, More reading the mode's name.
fn worded<'s, A: Clone>(b: &ButtonModel<'s, A>, label: Shown<'s>) -> ButtonModel<'s, A> {
    ButtonModel {
        label,
        style: b.style,
        offered: b.offered.clone(),
        chosen: b.chosen,
        icon: b.icon,
    }
}

/// A control as a row of More's menu.
fn row<'s, A: Clone>(b: &ButtonModel<'s, A>) -> ButtonModel<'s, A> {
    ButtonModel {
        label: b.label.clone(),
        style: Style::Text,
        offered: b.offered.clone(),
        chosen: false,
        icon: None,
    }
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

/// `page` draws in the window less the strip, `foot` tall ([`StripModel::height`]): the canvas
/// shortened by it, so what it lays out and draws is wholly above the strip.
pub fn above<A: Pressed>(ui: &mut Ui<'_, A>, foot: f32, page: impl FnOnce(&mut Ui<'_, A>)) {
    ui.above_foot(foot, page);
}

/// Draws the strip along the foot of the window: on the whole canvas, where the page above it
/// has drawn in the canvas less the strip ([`Ui::above_foot`]).
pub fn draw<A: Pressed>(m: &StripModel<'_, A>, ui: &mut Ui<'_, A>) {
    ui.whole_canvas(|ui| draw_foot(m, ui, None));
}

/// Draws the strip along the foot of a window that holds the app's frame of another size
/// (a preview) at `frame` (`x`, `y`, width, height in pixels): the edge round the app's frame
/// stands just outside that rectangle, not round the window less the strip.
pub fn draw_round<A: Pressed>(
    m: &StripModel<'_, A>,
    ui: &mut Ui<'_, A>,
    frame: (i32, i32, i32, i32),
) {
    ui.whole_canvas(|ui| draw_foot(m, ui, Some(frame)));
}

fn draw_foot<A: Pressed>(
    m: &StripModel<'_, A>,
    ui: &mut Ui<'_, A>,
    frame: Option<(i32, i32, i32, i32)>,
) {
    let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
    // The strip is the window's: its height along the foot in the app's inverse surface, its
    // 48 dp controls with 8 dp above and below, and what stands on it drawn in the host scheme,
    // the app's theme in the opposite mode (DESKTOP-HOST §2).
    let bar = HOST_CONTROL_H;
    let strip_h = m.height();
    let y = h - strip_h + (strip_h - bar) / 2.0;
    let app = ui.theme;
    ui.fill(0.0, h - strip_h, w, strip_h, 0.0, Role::InverseSurface);
    ui.theme = app.host();
    let room = w - 2.0 * PAD;
    let width = |ui: &Ui<'_, A>, b: &ButtonModel<'_, A>| {
        ui.button_width(b.label.as_str(), look(b)) + GAP_SMALL
    };
    // The screen's aids stand in a section of their own after Size, the mode's name at its head
    // (DESKTOP-HOST §3); with none, the name stands at the strip's start.
    let section = !m.aids.buttons.is_empty() || !m.aids.lines.is_empty() || m.aids.die.is_some();
    let head_w = if m.head.as_str().is_empty() {
        0.0
    } else if section {
        ui.measure_as(BODY_S, m.head.as_str()) + 2.0 * GAP
    } else {
        ui.measure_as(BODY_S, m.head.as_str()) + GAP
    };
    let stick_w: Vec<f32> = m.sticks.iter().map(|b| width(ui, b) + DOT_ROOM).collect();
    let fold_w = |rest: usize, short: bool| match &m.fold {
        Some(f) => width(ui, &folded(f, rest, short)),
        None => 0.0,
    };
    let aid_w: Vec<(f32, f32)> = m
        .aids
        .buttons
        .iter()
        .map(|a| {
            let full = width(ui, &a.button);
            (
                full,
                ui.button_width(a.short.as_str(), look(&a.button)) + GAP_SMALL,
            )
        })
        .collect();
    let more_w = m.aids.more.as_ref().filter(|_| section).map(|b| {
        let named = ui.button_width(m.head.as_str(), look(b)) + GAP_SMALL;
        (width(ui, b), named)
    });
    // The die and its choices keep their place, as Roll does.
    let die_w = m.aids.die.as_ref().map_or(0.0, |_| die::ROOM)
        + m.aids.rolls.as_ref().map_or(0.0, |b| width(ui, b));
    let widths = Widths {
        head: head_w,
        sticks: &stick_w,
        fold: &fold_w,
        fixed: m.controls.iter().map(|b| width(ui, b)).sum(),
        die: die_w,
        size: width(ui, &m.size),
        size_short: width(ui, &m.size_short),
        aids: &aid_w,
        main: m.aids.buttons.iter().position(|a| a.main),
        more: more_w,
    };
    let fit = fit(&widths, room);
    let mut content = widths.of(fit);
    // The lines saying what Practice puts in place of the person's own, in the room left, each
    // whole where it fits.
    let mut lines = Vec::new();
    if section {
        for line in &m.aids.lines {
            let line_w = ui.measure_as(BODY_S, line.as_str()) + GAP;
            if content + line_w > room {
                break;
            }
            content += line_w;
            lines.push((line, line_w));
        }
    }
    // The section's width, worked out while the measuring borrow of `ui` is still held.
    let lines_w: f32 = lines.iter().map(|(_, line_w)| line_w).sum();
    let head = if fit.head { head_w } else { 0.0 };
    let section_w = head + die_w + widths.section(fit) + lines_w;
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
    let tall = strip_h - 2.0 * (GAP - GAP_SMALL);
    let clip = ui.rect(view_x, h - strip_h + GAP - GAP_SMALL, view_w, tall);
    let mark = ui.presses_mark();
    let open = scrolls.then(|| ui.region_open(Region::new(ROW, clip).on(Role::InverseSurface)));
    if fit.head && head_w > 0.0 && !section {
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
    // Samples, narrowest, is in More.
    let mut samples = Vec::new();
    for b in &m.controls {
        if fit.samples_in_more {
            samples.push(row(b));
            continue;
        }
        x += ui.showing(&b.label, |ui| {
            button::draw_as(b, ui, (x, y, None, bar), look(b))
        }) + GAP_SMALL;
    }
    let size = if fit.size_short {
        &m.size_short
    } else {
        &m.size
    };
    x += ui.showing(&size.label, |ui| {
        button::draw_as(size, ui, (x, y, None, bar), look(size))
    }) + GAP_SMALL;
    let (in_more, more_x, rolls_x) = if section {
        aids(m, ui, (x, y, section_w), (fit, head, &lines), samples)
    } else {
        (Vec::new(), None, None)
    };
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
    // The menu stands up from the bar: More's over More, the die's choices over their button, the sticks' over the fold pill, any
    // other at the strip's end.
    let (rows, over) = if m.aids.more_drawn {
        (in_more.as_slice(), more_x)
    } else if m.aids.rolls_drawn {
        (m.aids.choices.as_slice(), rolls_x)
    } else {
        (
            m.menu.as_slice(),
            fold_x.filter(|_| m.menu_at_fold && at_fold),
        )
    };
    let menu = menu::draw(m, rows, ui, (w, h - strip_h + GAP), over);
    // The app's frame's edges are the app's own scheme, over what the page drew.
    ui.theme = app;
    let frame = frame.map(|(x, y, fw, fh)| {
        let f = ui.f;
        (x as f32 / f, y as f32 / f, fw as f32 / f, fh as f32 / f)
    });
    edge::draw(ui, (w, h, strip_h), (m.focus, m.drop), menu, frame);
    ui.theme = app;
}

/// Draws the aids' section from `x`, `w` wide, at `fit`: its own colour behind it (the host
/// scheme's tertiary container), the mode's name, the aids that keep their place (in their short
/// words where the strip is narrow), the computer's die first with its choices after Roll, More where any is in it, and the lines that fit. Returns
/// More's rows (the aids with no room, then `samples`), More's place and the choices' place.
fn aids<'s, A: Pressed>(
    m: &StripModel<'s, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    (fit, head_w, lines): (Fit, f32, &[(&Shown<'s>, f32)]),
    samples: Vec<ButtonModel<'s, A>>,
) -> (Vec<ButtonModel<'s, A>>, Option<f32>, Option<f32>) {
    let bar = HOST_CONTROL_H;
    let tall = m.height() - 2.0 * GAP;
    let top = y - (tall - bar) / 2.0;
    ui.fill(
        x,
        top,
        (w - GAP_SMALL).max(0.0),
        tall,
        RADIUS,
        Role::TertiaryContainer,
    );
    let mut x = x;
    let mut more_x = None;
    let line_y = y + (bar - ui.line_as(BODY_S)) / 2.0;
    if head_w > 0.0 {
        ui.showing(&m.head, |ui| {
            ui.text_as(
                x + GAP,
                line_y,
                BODY_S,
                Role::OnTertiaryContainer,
                m.head.as_str(),
            );
        });
        x += head_w;
    }
    if let Some(d) = &m.aids.die {
        die::draw(d, ui, (x + GAP_SMALL, top));
        x += die::ROOM;
    }
    let main = m.aids.buttons.iter().position(|a| a.main);
    let mut in_more = Vec::new();
    let mut kept = Vec::new();
    for (at, a) in m.aids.buttons.iter().enumerate() {
        if m.aids.more.is_some() && !fit.keeps(at, main) {
            in_more.push(row(&a.button));
        } else if fit.aids_short {
            kept.push(worded(&a.button, a.short.clone()));
        } else {
            kept.push(worded(&a.button, a.button.label.clone()));
        }
    }
    // Samples goes into More after the aids.
    in_more.extend(samples);
    for b in &kept {
        x += ui.showing(&b.label, |ui| {
            button::draw_as(b, ui, (x, y, None, bar), look(b))
        }) + GAP_SMALL;
    }
    let mut rolls_x = None;
    if let Some(b) = &m.aids.rolls {
        rolls_x = Some(x);
        x += ui.showing(&b.label, |ui| {
            button::draw_as(b, ui, (x, y, None, bar), look(b))
        }) + GAP_SMALL;
    }
    if let Some(more) = m.aids.more.as_ref().filter(|_| !in_more.is_empty()) {
        let b = if fit.head {
            worded(more, more.label.clone())
        } else {
            worded(more, m.head.clone())
        };
        more_x = Some(x);
        x += ui.showing(&b.label, |ui| {
            button::draw_as(&b, ui, (x, y, None, bar), look(&b))
        }) + GAP_SMALL;
    }
    for (line, line_w) in lines {
        ui.showing(line, |ui| {
            ui.text_as(x, line_y, BODY_S, Role::OnTertiaryContainer, line.as_str());
        });
        x += line_w;
    }
    (in_more, more_x, rolls_x)
}

#[cfg(test)]
mod mark_tests;
#[cfg(test)]
mod menu_tests;
#[cfg(test)]
mod tests;
