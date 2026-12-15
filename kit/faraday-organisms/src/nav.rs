//! The navigation and the top app bar (09 §3.3): Material 3's navigation bar and small top app
//! bar, drawn in Faraday's look. Each draws what it is given and names the press each region
//! takes; which destinations there are, and which is current, is the app's.
//!
//! The roles are Material's (`docs/THEMES.md` §7): the current destination's pill is
//! secondary-container, its icon on-secondary-container and its label on-surface; the others are
//! on-surface-variant; hover and press are state layers, and the focus ring follows the shape the
//! state layer takes. The bars carry no rule along their edge.
//!
//! Not built here: the bar's actions' `under_bar` flag, which the top bar's `under` anchor holds.

use faraday_atoms::button::{self, ButtonModel, Look};
use faraday_atoms::hits::Shape;
use faraday_atoms::mark::NameSuffix;
use faraday_atoms::tag::Status;
use faraday_atoms::{Anchor, Glyph, Icon, Offered, Pressed, Shown, Ui, W};
use faraday_molecules::destination::{self, DestinationModel};
use faraday_tokens::dims::{
    APP_BAR_H, BADGE_LARGE, BODY_L, BODY_S, BUTTON_H, CARET_MIN, GAP, GAP_SMALL, GRID,
    HOME_SEARCH_MIN, ICON_BUTTON, ICON_GLYPH, ICON_SMALL, LABEL_L, LABEL_M, MARGIN_COMPACT,
    MENU_GAP, MODE_PILL_HEIGHT, MODE_PILL_PAD, NAV_BAR_H, NAV_ICON, NAV_ICON_GAP, NAV_ITEM_H,
    NAV_RAIL_TOP, PAD, RAIL_MARK_H, RAIL_MARK_W, RAIL_W, SEARCH_BAR_H, SEARCH_GLYPH, SEARCH_ICON,
    SEARCH_INSET, TAG_H, TITLE_L, TITLE_M, TITLE_S, TOUCH, shape_full,
};
use faraday_tokens::elevation::ELEVATION_SHEET;
use faraday_tokens::palette::{Paint, Role};
use faraday_tokens::type_roles::TypeRole;

use crate::menu::MenuLine;

pub use faraday_molecules::destination::Badge;

/// One destination: its icon, its label, what a press on it does, whether it is the one shown
/// now, and its badge.
pub struct Dest<'s, A> {
    /// The destination's icon.
    pub icon: Glyph,
    /// The text shown.
    pub label: Shown<'s>,
    /// Whether the press is offered, and how it shows.
    pub offered: Offered<A>,
    /// It is the destination shown now.
    pub current: bool,
    /// What waits there, on its icon.
    pub badge: Badge,
    /// How many flows in progress stand there, on its icon too.
    pub flows: usize,
    /// The bar draws it as well as the rail: the bar keeps five destinations, the rail up to
    /// seven (`main`'s rule).
    pub bar: bool,
}

/// The destinations, the Scan button, the power button, the app's name and the lock tag: one
/// model, drawn as the rail, the bar or the sidebar as the screen template places it (04 V10).
/// Only the destinations and the count's words are filled: the rail's other parts are not built.
pub struct NavModel<'s, A> {
    /// The destinations, in order.
    pub dests: Vec<Dest<'s, A>>,
    /// A count past 999 as it is written ("999+").
    pub many: Shown<'s>,
}

/// The way back from a page: the name of where it lands, the phrase "Back to" it, its tooltip and
/// its press.
#[derive(Clone)]
pub struct BackLink<'s, A> {
    /// Where Back goes, by name.
    pub name: Shown<'s>,
    /// The whole phrase, "Back to" the name.
    pub phrase: Shown<'s>,
    /// The tip shown with it, if any.
    pub tip: Shown<'s>,
    /// What a press sends.
    pub press: A,
}

impl<'s, A> BackLink<'s, A> {
    /// The same way back, its press lifted into the page's caller's.
    pub fn map<B>(self, lift: impl FnOnce(A) -> B) -> BackLink<'s, B> {
        BackLink {
            name: self.name,
            phrase: self.phrase,
            tip: self.tip,
            press: lift(self.press),
        }
    }
}

/// The title, the way back and the pills.
#[derive(Clone)]
pub struct TopBarModel<'s, A> {
    /// The back, if any.
    pub back: Option<BackLink<'s, A>>,
    /// The page's name.
    pub title: Shown<'s>,
    /// The mode pill at the first line's end, centred on the page's name's line, its right edge a
    /// gap left of the tools; none on mainnet (`docs/MODES.md` §3, F246).
    pub pill: Option<ModePill<'s, A>>,
    /// The title names an item, which nothing else on the bar names: cut inside the word where
    /// it does not fit.
    pub item_name: bool,
    /// Drawn over a sheet's scrim: the bar does not tint by the page's scroll.
    pub in_sheet: bool,
    /// Keys the scroll of the page under the bar, which tints it.
    pub under: Option<Anchor>,
    /// Where the actions drawn after the bar begin: the title is kept left of it.
    pub right: f32,
    /// The power button at the bar's right end and its menu (F304): the button's press and
    /// tooltip are the model's `press` and `tip`; its rows (Lock, Restart, Power off) are `last`.
    pub power: Option<More<'s, A>>,
    /// The page's tools at the bar's right end, left of the power button, in the order their rows
    /// stand in the menu (04 §12.5).
    pub tools: Vec<BarTool<'s, A>>,
    /// The ⋮ and its menu; `None` where the bar has no ⋮ at all.
    pub more: Option<More<'s, A>>,
    /// Cancel, Material's text button left of the tools, over a step flow that can be left
    /// (`docs/DESIGN.md` §4.1); the screen template sets it from what the flow recorded.
    pub cancel: Option<(Shown<'s>, A)>,
    /// Your choices, Material's text button in Cancel's style, after Cancel and before the tools,
    /// over a step flow with one column and no pane; it folds into the ⋮ as a row where the bar
    /// has no room. The screen template sets it from what the flow recorded.
    pub choices: Option<(Shown<'s>, A)>,
    /// Where a step flow's first step leaves to, named, where it is not the page's own way back
    /// (a flow opened again from another page lands on the page it was first begun from, 06
    /// §4.3): the screen template names the flow's Back after it there.
    pub leave: Option<BackLink<'s, A>>,
    /// The window's own close, at the bar's far right, a gap from the actions: its tooltip and
    /// its press (the Starter's window on Linux, F266). It stays pressable over a sheet or a
    /// menu, where the screen template draws it again.
    pub close: Option<(Shown<'s>, A)>,
}

/// One tool of the bar: drawn as an icon button while it fits, as a row of the menu once not.
#[derive(Clone)]
pub struct BarTool<'s, A> {
    /// The tool's icon.
    pub icon: Glyph,
    /// Its tooltip on the bar.
    pub tip: Shown<'s>,
    /// Its row in the menu, saying what a press does now.
    pub row: Shown<'s>,
    /// What a press sends.
    pub press: A,
    /// A toggled icon button's selected state.
    pub lit: bool,
    /// The order it goes into the menu, first 0.
    pub goes: u8,
}

/// The ⋮ at the bar's end and the menu it opens.
#[derive(Clone)]
pub struct More<'s, A> {
    /// The ⋮'s own press: the frame opens the menu.
    pub press: A,
    /// The tip shown with it, if any.
    pub tip: Shown<'s>,
    /// The frame's sheet stack holds the menu.
    pub open: bool,
    /// Rows over the tools that went in.
    pub first: Vec<MenuLine<'s, A>>,
    /// Rows under them.
    pub last: Vec<MenuLine<'s, A>>,
    /// Close at the sheet's foot, and the press beside the sheet.
    pub close: A,
    /// What Close reads.
    pub close_label: Shown<'s>,
}

/// Where Home's Start button was drawn: the place its menu stands under (04 K18).
pub const START_BUTTON: Anchor = Anchor {
    scope: "faraday-organisms.nav.start",
    n: 0,
};

/// Where the power button was drawn: the place its menu stands under (04 K18).
pub const POWER_BUTTON: Anchor = Anchor {
    scope: "faraday-organisms.nav.power",
    n: 1,
};

/// Where the count of the tools that went into the menu is kept (04 §12.5).
pub const BAR_TOOLS: Anchor = Anchor {
    scope: "faraday-organisms.nav.tools",
    n: 1,
};

/// The indexes into `tools` of the tools in the menu: the first `count` by `goes`, in `tools`
/// order.
fn chosen(tools: &[BarTool<'_, impl Clone>], count: usize) -> Vec<usize> {
    let mut by: Vec<usize> = (0..tools.len()).collect();
    by.sort_by_key(|i| tools[*i].goes);
    by.truncate(count);
    by.sort_unstable();
    by
}

/// The tools of the bar that went into the menu on the bar's last drawing, as indexes into
/// `m.tools` (K17): the count the bar kept, which only the bar's drawing knows.
pub fn went_in<A: Pressed>(m: &TopBarModel<'_, A>, ui: &Ui<'_, A>) -> Vec<usize> {
    let count = ui
        .kept_heights(BAR_TOOLS, [0; 4])
        .and_then(|h| h.first().copied())
        .unwrap_or(0.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a small count"
    )]
    chosen(&m.tools, count as usize)
}

/// Whether the bar's last drawing folded the labelled Your choices into the ⋮ as a row.
pub fn choices_went<A: Pressed>(ui: &Ui<'_, A>) -> bool {
    ui.kept_heights(BAR_TOOLS, [0; 4])
        .and_then(|h| h.get(1).copied())
        .is_some_and(|folded| folded > 0.0)
}

/// A destination as the bar draws it: the destination molecule, centred in the box at (x, y),
/// `w` by `h`, the whole box pressable.
fn item<A: Pressed>(
    ui: &mut Ui<'_, A>,
    at: (f32, f32, f32, f32),
    d: &Dest<'_, A>,
    many: &Shown<'_>,
) {
    let m = DestinationModel {
        icon: d.icon,
        label: d.label.clone(),
        offered: d.offered.clone(),
        current: d.current,
        badge: d.badge,
        flows: d.flows,
        many: many.clone(),
    };
    destination::draw(&m, ui, at);
}

/// The tonal icon button directly under a rail's destinations: Scan.
pub struct RailButton<'s, A> {
    /// Its icon.
    pub icon: Icon,
    /// Its label, the button's tooltip.
    pub label: Shown<'s>,
    /// What a press on it does.
    pub press: A,
}

/// What a rail holds besides the destinations of [`NavModel`] (its top ones, from the top).
pub struct RailModel<'s, A> {
    /// The destinations from the top, and the words of a count past 999.
    pub nav: NavModel<'s, A>,
    /// Under a divider: what is opened, then closed (the guide, Settings).
    pub under: Vec<Dest<'s, A>>,
    /// At its foot (Lock, Power off).
    pub foot: Vec<Dest<'s, A>>,
    /// The button directly under the last destination, on every page.
    pub button: Option<RailButton<'s, A>>,
    /// The shield mark above the first destination (no wordmark).
    pub mark: bool,
}

/// Draws the navigation as the rail down the window's left, `h` tall, on the surface as the page
/// is (Material's navigation rail, `docs/THEMES.md` §7), a divider at its edge. Each destination
/// takes `NAV_ITEM_H` where the rail has room and never less than a touch target, so a low
/// window keeps every one in reach.
pub fn draw<A: Pressed>(m: &RailModel<'_, A>, ui: &mut Ui<'_, A>, h: f32) {
    ui.fill(0.0, 0.0, RAIL_W, h, 0.0, Role::Surface);
    ui.fill(RAIL_W - 1.0, 0.0, 1.0, h, 0.0, Role::OutlineVariant);
    let many = &m.nav.many;
    let n = m.nav.dests.len() + m.under.len() + m.foot.len();
    let divider = if m.under.is_empty() { 0.0 } else { 2.0 * GAP };
    let button_h = if m.button.is_some() {
        TOUCH + GRID
    } else {
        0.0
    };
    // On a window too short for every destination at a touch target, the space under the mark
    // gives way first, so nothing meets the button.
    let full = h - 2.0 * NAV_RAIL_TOP - divider - button_h - RAIL_MARK_H - NAV_RAIL_TOP;
    let short = (n as f32 * TOUCH - full).max(0.0);
    let mark_gap = (NAV_RAIL_TOP - short).max(0.0);
    let mark = if m.mark { RAIL_MARK_H + mark_gap } else { 0.0 };
    let room = h - 2.0 * NAV_RAIL_TOP - divider - button_h - mark;
    // Taller by what its label's line grows (`docs/TEXT-SIZE.md` §5).
    let ih = (room / n.max(1) as f32).clamp(TOUCH, NAV_ITEM_H + ui.line_grown_as(LABEL_M));
    let mut y = NAV_RAIL_TOP;
    if m.mark {
        ui.mark(
            (RAIL_W - RAIL_MARK_W) / 2.0,
            NAV_RAIL_TOP,
            RAIL_MARK_W,
            RAIL_MARK_H,
        );
        y += mark;
    }
    for d in &m.nav.dests {
        item(ui, (0.0, y, RAIL_W, ih), d, many);
        y += ih;
    }
    if !m.under.is_empty() {
        ui.rule(PAD, y + GAP, RAIL_W - 2.0 * PAD, Role::OutlineVariant);
        y += divider;
        for d in &m.under {
            item(ui, (0.0, y, RAIL_W, ih), d, many);
            y += ih;
        }
    }
    if let Some(b) = &m.button {
        let at = (
            (RAIL_W - ICON_BUTTON) / 2.0,
            y + GRID + (TOUCH - ICON_BUTTON) / 2.0,
        );
        ui.showing(&b.label, |ui| {
            ui.tonal_icon_button(at, b.icon, b.label.as_str(), b.press.clone());
        });
        y += button_h;
    }
    // The foot from the bottom up, never over what is above it.
    let foot_top = (h - NAV_RAIL_TOP - m.foot.len() as f32 * ih).max(y);
    for (i, d) in m.foot.iter().enumerate() {
        item(ui, (0.0, foot_top + i as f32 * ih, RAIL_W, ih), d, many);
    }
}

/// An expanded rail's destination `d` at `(x, y, w)`, `w` wide and a touch target tall: its icon
/// and label in a row, on a pill while it is current, and `end` at its right end in the label's
/// colour. `d.flows`, the number of flows in progress there, is a second badge in the same
/// colour as the first: on the icon's corner, or just under the tab's own badge when it has one.
/// The whole row is pressable.
pub fn destination_row<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    d: &Dest<'_, A>,
    (many, end): (&Shown<'_>, Option<&Shown<'_>>),
) {
    let r = TOUCH / 2.0;
    if d.current {
        ui.fill(x, y, w, TOUCH, r, Role::SecondaryContainer);
    }
    let fg = if d.current {
        Role::OnSecondaryContainer
    } else {
        Role::OnSurfaceVariant
    };
    let pill = Shape::new(x, y, w, TOUCH, r);
    ui.offered(&d.offered, |ui, press, _| {
        if let Some(a) = press {
            ui.press_to(pill, (x, y, w, TOUCH), fg.paint(), a);
        }
    });
    let ix = x + PAD;
    let iy = y + (TOUCH - ICON_SMALL) / 2.0;
    ui.icon(ix, iy, ICON_SMALL, d.icon, NAV_ICON, fg);
    let inset = (ICON_SMALL - NAV_ICON) / 2.0;
    let glyph = (ix + inset, iy + inset, NAV_ICON);
    destination::badge(ui, glyph, (d.badge, many));
    let own = !matches!(d.badge, Badge::None | Badge::Count(0));
    let low = if own { BADGE_LARGE + 2.0 } else { 0.0 };
    destination::badge(
        ui,
        (glyph.0, glyph.1 + low, glyph.2),
        (Badge::Count(d.flows), many),
    );
    let tx = ix + ICON_SMALL + NAV_ICON_GAP;
    let right = x + w - PAD;
    let end_w = end.map_or(0.0, |e| {
        ui.showing(e, |ui| ui.measure_as(LABEL_M.regular(), e.as_str())) + GRID
    });
    // Material's label large, the current destination's heavier.
    let role = if d.current {
        LABEL_L
    } else {
        LABEL_L.regular()
    };
    // A one-line slot: larger text fits down to Standard, and is shortened there only where it
    // still does not fit (`docs/TEXT-SIZE.md` §3).
    let room = right - tx - end_w;
    ui.showing(&d.label, |ui| {
        ui.text_fit_as((tx, y, TOUCH, room), role, fg, d.label.as_str());
    });
    if let Some(e) = end {
        ui.showing(e, |ui| {
            ui.text_right_as((right, y, TOUCH), LABEL_M.regular(), fg, e.as_str());
        });
    }
}

/// Draws the navigation as the bar across the window at `y`, `w` wide: surface-container, with
/// no rule along its top (Material's navigation bar), its destinations evenly spaced.
pub fn draw_bar<A: Pressed>(m: &NavModel<'_, A>, ui: &mut Ui<'_, A>, (y, w): (f32, f32)) {
    ui.fill(0.0, y, w, NAV_BAR_H, 0.0, Role::SurfaceContainer);
    let on_bar = || m.dests.iter().filter(|d| d.bar);
    let iw = w / on_bar().count().max(1) as f32;
    for (i, d) in on_bar().enumerate() {
        item(ui, (i as f32 * iw, y, iw, NAV_BAR_H), d, &m.many);
    }
}

/// The bar's own fill over part of it, from `x`, `w` wide and `h` tall, as the page stands under
/// it now: [`draw_top`]'s, and behind what is drawn over its end after it.
pub fn fill_behind<A: Pressed>(
    m: &TopBarModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, w, h): (f32, f32, f32),
) {
    let offset = match m.under {
        Some(id) if !m.in_sheet => ui.scroll_of(id),
        _ => 0.0,
    };
    if ui.theme.is_high_contrast() {
        let fill = if offset > 0.0 {
            Role::SurfaceContainer
        } else {
            Role::Surface
        };
        ui.fill(x, 0.0, w, h, 0.0, fill);
    } else {
        // The scrolled fill comes in with the page's first units under the bar, and the page's
        // top edge fades into it.
        let tone = ui.bar_tone(offset);
        ui.wash(x, 0.0, w, h, 0.0, Paint::Fixed(tone));
    }
}

/// How the bar sets the page's name.
enum Name {
    /// One line in this role.
    One(TypeRole, String),
    /// Two lines, wrapped at a word, in this role.
    Two(TypeRole, String, String),
}

/// The page's name as the bar shows it (`docs/DESIGN.md` §4.1), `first` wide on the first line
/// (the pill stands at its end) and `second` on the second: whole in title large, Material's role
/// for the bar; else whole in title medium; else wrapped at a word onto the second line in title
/// medium, or the next smaller role where two lines of it would not fit the bar; else, where one
/// word does not fit a line, in title medium shortened at a word with an ellipsis; else left off,
/// where no whole word would show; an item's name is cut inside the word instead, since nothing
/// else on the bar names it. Cheap: a few widths measured.
fn bar_name<A: Pressed>(
    ui: &Ui<'_, A>,
    title: &str,
    item_name: bool,
    first: f32,
    second: f32,
) -> Name {
    for role in [TITLE_L, TITLE_M] {
        if ui.measure_as(role, title) <= first {
            return Name::One(role, title.to_string());
        }
    }
    let words: Vec<&str> = title.split_whitespace().collect();
    for role in [TITLE_M, TITLE_S] {
        if 2.0 * ui.line_as(role) > APP_BAR_H {
            continue;
        }
        // The most words the first line holds; the rest must fit the second.
        let Some(k) = (1..words.len())
            .rev()
            .find(|&k| ui.measure_as(role, &words[..k].join(" ")) <= first)
        else {
            continue;
        };
        let rest = words[k..].join(" ");
        if ui.measure_as(role, &rest) <= second {
            return Name::Two(role, words[..k].join(" "), rest);
        }
    }
    for k in (1..words.len()).rev() {
        let short = format!("{}…", words[..k].join(" "));
        if ui.measure_as(TITLE_M, &short) <= first {
            return Name::One(TITLE_M, short);
        }
    }
    let cut = if item_name {
        ui.fit_as(TITLE_M, title, first).to_string()
    } else {
        String::new()
    };
    Name::One(TITLE_M, cut)
}

/// The room the mode pill takes at the first line's end: its width and the gap before it; none
/// on mainnet.
pub fn pill_room<A: Pressed>(m: &TopBarModel<'_, A>, ui: &Ui<'_, A>) -> f32 {
    m.pill
        .as_ref()
        .map_or(0.0, |p| mode_pill_width(p, ui) + GAP_SMALL)
}

/// The top of the mode pill when its centre is at `mid`, kept in the bar.
fn pill_top_at(mid: f32) -> f32 {
    (mid - MODE_PILL_HEIGHT / 2.0).clamp(0.0, APP_BAR_H - MODE_PILL_HEIGHT)
}

/// A name wrapped onto both lines of the bar, centred in it. Returns the pill's top, level with
/// the first.
fn two_lines<A: Pressed>(
    ui: &mut Ui<'_, A>,
    x: f32,
    role: TypeRole,
    (one, two): (&str, &str),
) -> f32 {
    let th = ui.line_as(role);
    let top = (APP_BAR_H - 2.0 * th) / 2.0;
    ui.text_mid_as((x, top, th), role, Role::OnSurface, one);
    ui.text_mid_as((x, top + th, th), role, Role::OnSurface, two);
    pill_top_at(top + th / 2.0)
}

/// Whether the bar of a page with a way back shows its title whole before its actions: on one
/// line, or wrapped onto two. Cheap: a few widths measured.
pub fn title_whole<A: Pressed>(m: &TopBarModel<'_, A>, ui: &Ui<'_, A>) -> bool {
    let room = (m.right - GAP_SMALL - TOUCH).max(0.0);
    let first = (room - pill_room(m, ui)).max(0.0);
    let title = m.title.as_str();
    match bar_name(ui, title, m.item_name, first, room) {
        Name::One(_, name) => name == title,
        Name::Two(..) => true,
    }
}

/// Draws the top app bar, `w` wide: Material 3's small top app bar, [`APP_BAR_H`] across the
/// page, the way back where the page has one, the page's name in title large with where Back goes
/// under it in label medium ("Back to Size", or "Size" alone where that would be cut), the name
/// wrapping onto the second line, Back's label left off, where it does not fit the first. Surface,
/// and surface-container once the page is scrolled under it; no rule under it. Returns the top of
/// the mode pill, at the first line's end, centred on the page's name's line.
pub fn draw_top<A: Pressed>(m: &TopBarModel<'_, A>, ui: &mut Ui<'_, A>, w: f32) -> f32 {
    draw_top_less(m, ui, w, 0.0).0
}

/// [`draw_top`] with `taken` of the room before `right` already spoken for (the stick pills that
/// stand in the bar): the title is kept left of `right - taken`. Returns the pill's top and where
/// the room the actions leave for the title (and the search beside it) ends.
pub fn draw_top_less<A: Pressed>(
    m: &TopBarModel<'_, A>,
    ui: &mut Ui<'_, A>,
    w: f32,
    taken: f32,
) -> (f32, f32) {
    let (top, limit) = draw_top_in(m, ui, w, taken);
    // The mode pill ends the first line, a gap left of the tools, level with the name.
    if let Some(pill) = &m.pill {
        let pw = mode_pill_width(pill, ui);
        draw_mode_pill(pill, ui, (limit - pw, top), Some(APP_BAR_H));
    }
    (top, limit)
}

/// Draws the bar's actions at its right end, `w` wide, with `taken` of the room before `right`
/// already spoken for: the window's close at the far right, the ⋮, the power button, the tools,
/// Your choices and Cancel. Returns where the room they leave for the title ends.
pub fn draw_actions<A: Pressed>(
    m: &TopBarModel<'_, A>,
    ui: &mut Ui<'_, A>,
    w: f32,
    taken: f32,
) -> f32 {
    // The window's own close stands last at the bar's end, a gap from the actions.
    let end = if m.close.is_some() {
        draw_close(m, ui, w, false);
        w - TOUCH - GAP
    } else {
        w
    };
    let stop = (m.right - taken).min(end);
    // Where the tools begin: after the way back, if there is one.
    let start = if m.back.is_some() {
        GAP_SMALL + TOUCH
    } else {
        MARGIN_COMPACT
    };
    // Cancel stands left of the tools, so they fit in what it leaves.
    let cancel_w = m.cancel.as_ref().map_or(0.0, |(label, _)| {
        ui.button_width(label.as_str(), Look::Ghost) + GAP_SMALL
    });
    let power_w = if m.power.is_some() { TOUCH } else { 0.0 } + cancel_w;
    let choices_w = m.choices.as_ref().map_or(0.0, |(label, _)| {
        ui.button_width(label.as_str(), Look::Ghost) + GAP_SMALL
    });
    // Your choices folds into the ⋮ where it would leave the title less room than it takes.
    let folded = m.more.is_some()
        && choices_w > 0.0
        && (end - GAP_SMALL - TOUCH - power_w).min(stop) - start - pill_room(m, ui) - choices_w
            < choices_w;
    let power_w = if folded { power_w } else { power_w + choices_w };
    let n = m.tools.len();
    let fits = |edge: f32| ((edge - start - pill_room(m, ui)) / TOUCH).floor().max(0.0) as usize;
    let edge_with = (end - GAP_SMALL - TOUCH - power_w).min(stop);
    let edge_without = (end - GAP_SMALL - power_w).min(stop);
    let rows = m
        .more
        .as_ref()
        .is_some_and(|more| !more.first.is_empty() || !more.last.is_empty())
        || folded;
    let (more_shown, went) = match &m.more {
        None => (false, 0),
        Some(_) if rows => (true, n.saturating_sub(fits(edge_with))),
        Some(_) if n <= fits(edge_without) => (false, 0),
        Some(_) => (true, n.saturating_sub(fits(edge_with))),
    };
    ui.keep_heights(
        BAR_TOOLS,
        [0; 4],
        &[went as f32, f32::from(u8::from(folded))],
    );
    let mut right = end - GAP_SMALL;
    let mut bare = true;
    if let (true, Some(more)) = (more_shown, &m.more) {
        right = more_button(ui, right, more.press.clone(), &more.tip);
        bare = false;
    }
    if let Some(power) = &m.power {
        bare = false;
        right = icon_action(
            ui,
            (right, APP_BAR_H / 2.0),
            Icon::Power,
            (power.press.clone(), power.open, &power.tip),
        );
        // The menu stands under the button it came from (04 K18).
        let (x, y) = (right, (APP_BAR_H - TOUCH) / 2.0);
        let at = ui.rect(x, y, TOUCH, TOUCH);
        ui.anchor_at(POWER_BUTTON, at);
    }
    let inside = chosen(&m.tools, went);
    for (i, tool) in m.tools.iter().enumerate() {
        if inside.contains(&i) {
            continue;
        }
        bare = false;
        right = icon_action(
            ui,
            (right, APP_BAR_H / 2.0),
            tool.icon,
            (tool.press.clone(), tool.lit, &tool.tip),
        );
    }
    if let (false, Some((label, press))) = (folded, &m.choices) {
        bare = false;
        right = bar_cancel(ui, right, label, press.clone());
    }
    if let Some((label, press)) = &m.cancel {
        bare = false;
        right = bar_cancel(ui, right, label, press.clone());
    }
    if bare { end } else { right }.min(stop)
}

/// The window's own close at the bar's far right, `w` wide (F266): a close button in on-surface
/// variant, or in on-surface where `over` says a sheet or menu's scrim covers the bar, so the
/// screen template draws it again over them and it stays pressable.
pub fn draw_close<A: Pressed>(m: &TopBarModel<'_, A>, ui: &mut Ui<'_, A>, w: f32, over: bool) {
    let Some((tip, press)) = &m.close else {
        return;
    };
    let role = if over {
        Role::OnSurface
    } else {
        Role::OnSurfaceVariant
    };
    close_button_in(
        ui,
        (w - GAP_SMALL - TOUCH, (APP_BAR_H - TOUCH) / 2.0),
        press.clone(),
        tip,
        role,
    );
}

/// [`draw_top_less`] without the mode pill: the pill's top and the right end of the room the
/// title and the pill share.
fn draw_top_in<A: Pressed>(
    m: &TopBarModel<'_, A>,
    ui: &mut Ui<'_, A>,
    w: f32,
    taken: f32,
) -> (f32, f32) {
    fill_behind(m, ui, (0.0, w, APP_BAR_H));
    let limit = draw_actions(m, ui, w, taken);
    let title = m.title.as_str();
    let mut x = MARGIN_COMPACT;
    let room = |x: f32| (limit - x).max(0.0);
    let Some(back) = &m.back else {
        let first = (room(x) - pill_room(m, ui)).max(0.0);
        let top = match bar_name(ui, title, m.item_name, first, room(x)) {
            Name::One(role, name) => {
                ui.text_mid_as((x, 0.0, APP_BAR_H), role, Role::OnSurface, &name);
                pill_top_at(APP_BAR_H / 2.0)
            }
            Name::Two(role, one, two) => two_lines(ui, x, role, (&one, &two)),
        };
        return (top, limit);
    };
    let (bx, by) = (GAP_SMALL, (APP_BAR_H - TOUCH) / 2.0);
    let round = Shape::new(bx, by, TOUCH, TOUCH, TOUCH / 2.0);
    ui.press_to(
        round,
        (bx, by, TOUCH, TOUCH),
        Role::OnSurfaceVariant.paint(),
        back.press.clone(),
    );
    ui.icon(
        bx,
        by,
        TOUCH,
        Icon::ChevronLeft,
        NAV_ICON,
        Role::OnSurfaceVariant,
    );
    ui.tip_plain((bx, by, TOUCH, TOUCH), &back.press, back.tip.as_str());
    ui.back(back.press.clone());
    x = bx + TOUCH;
    let first = (room(x) - pill_room(m, ui)).max(0.0);
    let name = bar_name(ui, title, m.item_name, first, room(x));
    let top = match name {
        // "Back to Kind"; the name alone where that would be cut. Where the name wraps it takes
        // both lines and Back's label is left off.
        Name::One(role, name) => {
            let (phrase, bare) = (back.phrase.as_str(), back.name.as_str());
            let line = room(x);
            let label = if ui.measure_as(LABEL_M, phrase) <= line {
                phrase.to_string()
            } else if bare
                .split_whitespace()
                .next()
                .is_some_and(|word| ui.measure_as(LABEL_M, word) > line)
            {
                // Not even its first word shows whole: left off, never "T…".
                String::new()
            } else {
                ui.fit_as(LABEL_M, bare, line).to_string()
            };
            let (th, lh) = (ui.line_as(role), ui.line_as(LABEL_M));
            let top = (APP_BAR_H - th - lh) / 2.0;
            ui.text_mid_as((x, top, th), role, Role::OnSurface, &name);
            ui.text_mid_as((x, top + th, lh), LABEL_M, Role::OnSurfaceVariant, &label);
            pill_top_at(top + th / 2.0)
        }
        Name::Two(role, one, two) => two_lines(ui, x, role, (&one, &two)),
    };
    (top, limit)
}

/// The bar's Cancel, Material's text button, its right edge at `right` and centred on the bar.
/// Returns where the next action ends.
fn bar_cancel<A: Pressed>(ui: &mut Ui<'_, A>, right: f32, label: &Shown<'_>, press: A) -> f32 {
    let w = ui.button_width(label.as_str(), Look::Ghost);
    let x = right - w;
    ui.button(
        x,
        (APP_BAR_H - BUTTON_H) / 2.0,
        Some(w),
        BUTTON_H,
        label.as_str(),
        Look::Ghost,
        press,
    );
    x - GAP_SMALL
}

/// An action at the bar's right end, its right edge at `right`, centred at `mid`: an icon in a
/// touch target, lit while `on`, named `label` by its tooltip. Returns where the next action ends.
pub fn icon_action<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (right, mid): (f32, f32),
    icon: impl Into<Glyph>,
    (action, on, label): (A, bool, &Shown<'_>),
) -> f32 {
    let (x, y) = (right - TOUCH, (mid - TOUCH / 2.0).max(0.0));
    // Lit: a toggled icon button's selected state, its container secondary-container and its
    // icon on it.
    if on {
        ui.fill(x, y, TOUCH, TOUCH, TOUCH / 2.0, Role::SecondaryContainer);
    }
    let fg = if on {
        Role::OnSecondaryContainer
    } else {
        Role::OnSurfaceVariant
    };
    let round = Shape::new(x, y, TOUCH, TOUCH, TOUCH / 2.0);
    ui.press_to(round, (x, y, TOUCH, TOUCH), fg.paint(), action.clone());
    ui.icon(x, y, TOUCH, icon, NAV_ICON, fg);
    ui.tip_plain((x, y, TOUCH, TOUCH), &action, label.as_str());
    x
}

/// The help button that opens what explains the page, its right edge at `right`, named `label`
/// by its tooltip: Material's standard icon button with the help symbol. Returns where the next
/// action ends.
pub fn help<A: Pressed>(ui: &mut Ui<'_, A>, right: f32, action: A, label: Shown<'_>) -> f32 {
    icon_action(
        ui,
        (right, APP_BAR_H / 2.0),
        Icon::Help,
        (action, false, &label),
    )
}

/// The ⋮ of the bar: [`more`] with its tooltip as given.
fn more_button<A: Pressed>(ui: &mut Ui<'_, A>, right: f32, action: A, tip: &Shown<'_>) -> f32 {
    more(ui, right, action, tip.clone())
}

/// The ⋮ that opens the page's menu, its right edge at `right`, named `label` by its tooltip.
/// Returns where the next action ends.
pub fn more<A: Pressed>(ui: &mut Ui<'_, A>, right: f32, action: A, label: Shown<'_>) -> f32 {
    more_at(ui, (right, APP_BAR_H / 2.0), action, label)
}

/// The ⋮ that opens a menu, its right edge at `right` and centred on `middle`: the bar's, and a
/// listed file's at its row's end (F54). Returns where the next action ends.
pub fn more_at<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (right, middle): (f32, f32),
    action: A,
    label: Shown<'_>,
) -> f32 {
    let (x, y) = (right - TOUCH, middle - TOUCH / 2.0);
    let round = Shape::new(x, y, TOUCH, TOUCH, TOUCH / 2.0);
    ui.press_to(
        round,
        (x, y, TOUCH, TOUCH),
        Role::OnSurfaceVariant.paint(),
        action.clone(),
    );
    let (cx, cy) = (x + TOUCH / 2.0, y + TOUCH / 2.0);
    let r = GAP_SMALL / 2.0;
    for k in [-1.0f32, 0.0, 1.0] {
        ui.dot(
            cx,
            cy + k * (GAP_SMALL + r * 2.0),
            r,
            Role::OnSurfaceVariant,
        );
    }
    ui.tip_plain((x, y, TOUCH, TOUCH), &action, label.as_str());
    x
}

/// How Home's first actions stand beside the search field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ways {
    /// Three text pills.
    Pills,
    /// One Start button that opens a menu of the three.
    Start,
}

/// Where the group (field, then the actions) starts, how wide the field is and how the actions
/// stand. `(from, to)` is the room (the bar's, between the name and the actions; the page row's
/// whole width), `centre` the line the group is centred on where it fits there, `pills` the three
/// pills' width with their gaps (none where only the one button may stand), `start` the one
/// button's width with its gap, `want` the field's width where nothing is short. The field
/// shrinks to [`HOME_SEARCH_MIN`] before the pills give way to the one button, and the field
/// takes what the button leaves after that. A page with no actions passes `start` 0. The one
/// rule of the bar and of the page's row.
pub fn place(
    (from, to): (f32, f32),
    centre: f32,
    (pills, start): (Option<f32>, f32),
    want: f32,
) -> (f32, f32, Ways) {
    let room = (to - from).max(0.0);
    let (ways, extra) = match pills {
        Some(p) if room - p >= HOME_SEARCH_MIN => (Ways::Pills, p),
        _ => (Ways::Start, start),
    };
    let sw = want.min((room - extra).max(0.0));
    let group = sw + extra;
    let at = (centre - group / 2.0).clamp(from, (to - group).max(from));
    (at, sw, ways)
}

/// How a search field or a pill is lifted off the bar: level 1 on a menu page, none in a flow
/// (at High contrast, which casts no shadow, an outline either way).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raise {
    /// Level 1.
    Level,
    /// Flat.
    Flat,
}

/// The bar's search field: Material's search bar, a full-round surface-container-high field, the
/// magnifying glass leading, the hint until something is typed, a trailing x that clears while it
/// holds text. Typing lands in it with no press first, so at rest it draws no caret; a press shows
/// one until something is typed.
pub struct SearchBarModel<'s, A> {
    /// What is typed.
    pub typed: Shown<'s>,
    /// The words shown while nothing is typed.
    pub hint: Shown<'s>,
    /// The typing goes to it.
    pub focused: bool,
    /// The press that focuses it.
    pub here: A,
    /// The press that clears it, and its tooltip.
    pub clear: (A, Shown<'s>),
    /// Whether it is raised.
    pub raise: Option<Raise>,
    /// How a key typed while it is the field typing goes to becomes a press (04 §12.6.7).
    pub keys: faraday_atoms::KeyFn<A>,
    /// The caret and the selection in what is typed, as the field's owner keeps them; at the end
    /// with nothing selected when `None`.
    pub edit: Option<faraday_atoms::field::FieldEdit>,
}

/// Home's first actions beside the field: the three pills (text-only) and the one Start button
/// that stands for them where they do not fit. A pill not offered is drawn dimmed.
pub struct WaysModel<'s, A> {
    /// The three text-only pills.
    pub pills: Vec<ButtonModel<'s, A>>,
    /// The Start button that stands for the pills where they do not fit.
    pub start: ButtonModel<'s, A>,
    /// Whether the three pills may stand here at all (not in the page's row).
    pub pills_ok: bool,
    /// Whether it is raised.
    pub raise: Option<Raise>,
}

/// Gives the box (x, y, w, h) its height: level 1 and, at High contrast, an outline.
fn raise<A: Pressed>(how: Option<Raise>, ui: &mut Ui<'_, A>, (x, y, w, h): (f32, f32, f32, f32)) {
    let Some(how) = how else { return };
    // A flow on screen drops every height but its own card's (F331).
    if how == Raise::Level && !ui.flow_shown() {
        ui.shadow(x, y, w, h, h / 2.0, ELEVATION_SHEET);
    }
    if ui.theme.is_high_contrast() {
        ui.stroke(x, y, w, h, h / 2.0, Role::Outline);
    }
}

/// Draws the search field at (x, y), `w` wide. Returns the height it takes, the gap under it
/// counted.
pub fn draw_search<A: Pressed>(
    m: &SearchBarModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let h = SEARCH_BAR_H;
    let focused = m.focused && !ui.is_left(&m.here);
    raise(m.raise, ui, (x, y, w, h));
    ui.fill(x, y, w, h, h / 2.0, Role::SurfaceContainerHigh);
    // The state layer takes the pill's own shape, not the default corner.
    ui.press_to(
        Shape::new(x, y, w, h, h / 2.0),
        (x, y, w, h),
        Role::OnSurface.paint(),
        m.here.clone(),
    );
    ui.icon(
        x + SEARCH_INSET,
        y + (h - SEARCH_ICON) / 2.0,
        SEARCH_ICON,
        Icon::SEARCH,
        SEARCH_GLYPH,
        Role::OnSurfaceVariant,
    );
    let tx = x + 2.0 * SEARCH_INSET + SEARCH_ICON;
    let typed = m.typed.as_str();
    let clear = if typed.is_empty() { 0.0 } else { TOUCH };
    let room = (x + w - tx - SEARCH_INSET - clear).max(0.0);
    // The field is a typed field with a route of its own, where its page declares one. While it
    // is empty it notes no edges; once typed in, the drawn words note theirs, so a press on them
    // places the caret (`KeyFn::placed`).
    if m.keys.routed() {
        if typed.is_empty() {
            ui.fields.push(faraday_atoms::field::FieldAt {
                action: m.here.clone(),
                first: 0,
                edges: Vec::new(),
                band: None,
                keys: m.keys.clone(),
            });
        }
        if focused {
            ui.typing_here(m.here.clone(), m.keys.clone());
        }
    }
    ui.showing(&m.typed, |ui| {
        if typed.is_empty() {
            let shown = ui.fit_as(BODY_L, m.hint.as_str(), room);
            ui.text_mid_as((tx, y, h), BODY_L, Role::OnSurfaceVariant, &shown);
            if focused {
                ui.caret(tx, y + (h - CARET_MIN) / 2.0, CARET_MIN);
            }
        } else {
            let host = m.edit.map(|e| {
                std::mem::replace(
                    &mut ui.edit,
                    faraday_atoms::field::Edit {
                        field: None,
                        caret: e.caret,
                        anchor: e.anchor,
                    },
                )
            });
            let before = ui.fields.len();
            ui.typed(
                tx,
                y,
                h,
                BODY_L.size,
                BODY_L.face.into(),
                Role::OnSurface,
                typed,
                room,
                focused,
                m.here.clone(),
            );
            if m.keys.routed() {
                for f in &mut ui.fields[before..] {
                    f.keys = m.keys.clone();
                }
            }
            if let (Some(e), Some(host)) = (m.edit, host) {
                ui.edit = host;
                for f in &mut ui.fields[before..] {
                    f.first += e.first;
                }
            }
        }
    });
    if !typed.is_empty() {
        let cx = x + w - GAP_SMALL - TOUCH;
        let cy = y + (h - TOUCH) / 2.0;
        let cross = "\u{d7}";
        let round = Shape::new(cx, cy, TOUCH, TOUCH, TOUCH / 2.0);
        ui.press_to(
            round,
            (cx, cy, TOUCH, TOUCH),
            Role::OnSurfaceVariant.paint(),
            m.clear.0.clone(),
        );
        ui.text_mid_as(
            (
                cx + (TOUCH - ui.measure_as(TITLE_M, cross)) / 2.0,
                cy,
                TOUCH,
            ),
            TITLE_M,
            Role::OnSurfaceVariant,
            cross,
        );
        ui.tip_plain((cx, cy, TOUCH, TOUCH), &m.clear.0, m.clear.1.as_str());
    }
    h + faraday_tokens::dims::GAP
}

/// The three pills' widths, each with its gap before it.
fn way_widths<A: Pressed>(w: &WaysModel<'_, A>, ui: &Ui<'_, A>) -> Vec<f32> {
    w.pills
        .iter()
        .map(|p| MENU_GAP + ui.button_width(p.label.as_str(), Look::Tonal))
        .collect()
}

/// The one Start button's width with its gap.
fn start_width<A: Pressed>(w: &WaysModel<'_, A>, ui: &Ui<'_, A>) -> f32 {
    MENU_GAP + ui.button_icon_width(w.start.label.as_str(), Look::Tonal)
}

/// The search and Home's first actions from `from` to `to`, at height `y`: the one place that
/// draws them, in the top bar and in the page's row. `centre` is the line the group centres on,
/// `want` the field's widest. `ways` is none for a page with no actions. Returns where the group
/// ends.
pub fn draw_group<A: Pressed>(
    search: &SearchBarModel<'_, A>,
    ways: Option<&WaysModel<'_, A>>,
    ui: &mut Ui<'_, A>,
    (range, centre): ((f32, f32), f32),
    (y, want): (f32, f32),
) -> f32 {
    let widths = ways.map(|w| way_widths(w, ui)).unwrap_or_default();
    let start_w = ways.map_or(0.0, |w| start_width(w, ui));
    let pills = ways
        .filter(|w| w.pills_ok)
        .map(|_| widths.iter().sum::<f32>());
    let (start, sw, how) = place(range, centre, (pills, start_w), want);
    draw_search(search, ui, (start, y, sw));
    let mut x = start + sw;
    let Some(ways) = ways else { return x };
    match how {
        Ways::Start => {
            raise(
                ways.raise,
                ui,
                (x + MENU_GAP, y, start_w - MENU_GAP, SEARCH_BAR_H),
            );
            let b = &ways.start;
            // The Start menu stands under the button it came from (04 K18).
            let at = ui.rect(x + MENU_GAP, y, start_w - MENU_GAP, SEARCH_BAR_H);
            ui.anchor_at(START_BUTTON, at);
            ui.offered(&b.offered, |ui, press, _| {
                if let Some(a) = press {
                    ui.button_icon_after(
                        (x + MENU_GAP, y, Some(start_w - MENU_GAP), SEARCH_BAR_H),
                        Icon::ChevronDown,
                        b.label.as_str(),
                        Look::Tonal,
                        a,
                    );
                }
            });
            x += start_w;
        }
        Ways::Pills => {
            for (pill, w) in ways.pills.iter().zip(widths) {
                raise(
                    ways.raise,
                    ui,
                    (x + MENU_GAP, y, w - MENU_GAP, SEARCH_BAR_H),
                );
                button::draw(
                    pill,
                    ui,
                    (x + MENU_GAP, y, Some(w - MENU_GAP), SEARCH_BAR_H),
                );
                x += w;
            }
        }
    }
    x
}

/// Home's first actions as the menu pane's own row of text pills (F350 point 10): New wallet,
/// Restore, Spend and Tips, tonal and text only, as the bar's were, wrapping to another row where
/// the column is too narrow for them. The menu page template places the row; a page declares the
/// pills.
pub struct FirstActionsModel<'s, A> {
    /// The pills, in order.
    pub pills: Vec<ButtonModel<'s, A>>,
    /// Whether they are raised.
    pub raise: Option<Raise>,
}

/// The pills of `m` on rows in a column `w` wide: each row's pills by index.
fn first_rows<A: Pressed>(
    m: &FirstActionsModel<'_, A>,
    ui: &Ui<'_, A>,
    w: f32,
) -> Vec<Vec<(usize, f32)>> {
    let mut rows: Vec<Vec<(usize, f32)>> = Vec::new();
    let mut used = 0.0;
    for (k, pill) in m.pills.iter().enumerate() {
        let pw = ui.button_width(pill.label.as_str(), Look::Tonal);
        match rows.last_mut() {
            Some(row) if used + MENU_GAP + pw <= w => {
                used += MENU_GAP + pw;
                row.push((k, pw));
            }
            _ => {
                used = pw;
                rows.push(vec![(k, pw)]);
            }
        }
    }
    rows
}

/// How tall the row of first actions is in a column `w` wide, the gap under it counted; none
/// where there are no pills.
pub fn first_actions_height<A: Pressed>(
    m: &FirstActionsModel<'_, A>,
    ui: &Ui<'_, A>,
    w: f32,
) -> f32 {
    let rows = first_rows(m, ui, w).len();
    if rows == 0 {
        return 0.0;
    }
    rows as f32 * SEARCH_BAR_H + (rows - 1) as f32 * MENU_GAP + MENU_GAP
}

/// Draws the first actions from (x, y) in a column `w` wide, left to right and wrapping. Returns
/// the height they take, the gap under them counted.
pub fn draw_first_actions<A: Pressed>(
    m: &FirstActionsModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    for (r, row) in first_rows(m, ui, w).into_iter().enumerate() {
        let ry = y + r as f32 * (SEARCH_BAR_H + MENU_GAP);
        let mut rx = x;
        for (k, pw) in row {
            raise(m.raise, ui, (rx, ry, pw, SEARCH_BAR_H));
            button::draw(&m.pills[k], ui, (rx, ry, Some(pw), SEARCH_BAR_H));
            rx += pw + MENU_GAP;
        }
    }
    first_actions_height(m, ui, w)
}

/// A close button in a `TOUCH` square at (x, y): Material's standard icon button, `ICON_BUTTON`
/// across in the middle of its target, its state layer on hover and press, the mark at
/// `ICON_GLYPH` in on-surface-variant, and `tip` its plain tooltip. The mark is the
/// multiplication sign, as the vault search's clear is: the icon face has no close glyph. Learn's
/// pane and the Starter's top app bar close with it.
pub fn close_button<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y): (f32, f32),
    action: A,
    tip: &Shown<'_>,
) {
    close_button_in(ui, (x, y), action, tip, Role::OnSurfaceVariant);
}

/// [`close_button`] with the mark and state layer in `role`: over a sheet's scrim, which darkens
/// the bar, the mark reads in on-surface.
pub fn close_button_in<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y): (f32, f32),
    action: A,
    tip: &Shown<'_>,
    role: Role,
) {
    let edge = (TOUCH - ICON_BUTTON) / 2.0;
    let (bx, by) = (x + edge, y + edge);
    let button = Shape::new(bx, by, ICON_BUTTON, ICON_BUTTON, shape_full(ICON_BUTTON));
    ui.press_to(button, (x, y, TOUCH, TOUCH), role.paint(), action.clone());
    let mark = "\u{d7}";
    let mw = ui.measure(ICON_GLYPH, W::R, mark);
    ui.text_mid(
        bx + (ICON_BUTTON - mw) / 2.0,
        by,
        ICON_BUTTON,
        ICON_GLYPH,
        W::R,
        role,
        mark,
    );
    ui.tip_plain((x, y, TOUCH, TOUCH), &action, tip.as_str());
}

/// The mode pill: the mode's name in the warning tone's container, which opens the mode sheet
/// (`docs/MODES.md` §3): Testnet, Practice, where the app is not on mainnet.
#[derive(Clone)]
pub struct ModePill<'s, A> {
    /// The mode's name.
    pub label: Shown<'s>,
    /// What a press on it does.
    pub press: A,
    /// The small menu arrow after the label, on the layout with the sidebar only.
    pub arrow: bool,
}

/// The mode pill's own width.
pub fn mode_pill_width<A: Pressed>(m: &ModePill<'_, A>, ui: &Ui<'_, A>) -> f32 {
    let arrow = if m.arrow { GAP_SMALL + NAV_ICON } else { 0.0 };
    ui.measure_as(LABEL_M, m.label.as_str()) + 2.0 * MODE_PILL_PAD + arrow
}

/// Draws the mode pill at (x, y), in its tone's container, never a tint (`docs/DESIGN.md` §3).
/// In a bar `bar_h` tall its press target is the touch floor high and kept inside the bar, so it
/// is not cut where the pill stands against the bar's upper or lower edge. Returns its width.
pub fn draw_mode_pill<A: Pressed>(
    m: &ModePill<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y): (f32, f32),
    bar_h: Option<f32>,
) -> f32 {
    let w = mode_pill_width(m, ui);
    let h = MODE_PILL_HEIGHT;
    let (bg, fg) = Status::Warning.roles();
    ui.fill(x, y, w, h, h / 2.0, bg);
    let mut ty = y + h / 2.0 - TOUCH / 2.0;
    if let Some(bar_h) = bar_h {
        ty = ty.min(bar_h - TOUCH);
    }
    ui.press_to(
        Shape::new(x, y, w, h, h / 2.0),
        (x, ty.max(0.0), w, TOUCH),
        fg.paint(),
        m.press.clone(),
    );
    ui.showing(&m.label, |ui| {
        ui.text_mid_as((x + MODE_PILL_PAD, y, h), LABEL_M, fg, m.label.as_str());
        if m.arrow {
            let ax = x + MODE_PILL_PAD + ui.measure_as(LABEL_M, m.label.as_str()) + GAP_SMALL;
            ui.icon(
                ax,
                y + (h - NAV_ICON) / 2.0,
                NAV_ICON,
                Icon::ChevronDown,
                NAV_ICON,
                fg,
            );
        }
    });
    w
}

/// Home's head on the small panel: the mark and the name; off mainnet, the mode pill at the
/// right, which opens the mode sheet; while a wireless receiver is attached, its mark left of
/// the pill.
pub struct HeadModel<'s, A> {
    /// The word after the wordmark (DEMO in the desktop app, OFFLINE on the device).
    pub suffix: NameSuffix,
    /// The mode pill; none on mainnet.
    pub pill: Option<ModePill<'s, A>>,
    /// Where what stands at the head's right end besides the pill begins: the name ends before
    /// it, and before the pill where that is further left.
    pub right: f32,
    /// The mark a wireless receiver leaves while it is attached: what it presses and its
    /// tooltip; none where no receiver is.
    pub receiver: Option<(A, Shown<'s>)>,
    /// The top app bar's own actions (its tools, ⋮ and close) stand at the head's right end,
    /// and the name ends before them: the Starter's Home, where the bar's actions and the
    /// wordmark share the bar.
    pub bar: bool,
}

/// Where the head's mark stands from the top of the window: the mode pill, which stands 2 above it,
/// is centred in the top app bar's height.
pub const HEAD_Y: f32 = (APP_BAR_H - MODE_PILL_HEIGHT) / 2.0 + 2.0;

/// Draws the head at `y`, `w` wide, at the page's margin: the mark, the name fitted between them
/// and the receiver's mark and the pill, which is left off where nothing is left of the name's room (the name then gives
/// way to the mark alone).
pub fn draw_head<A: Pressed>(m: &HeadModel<'_, A>, ui: &mut Ui<'_, A>, (y, w): (f32, f32)) {
    let margin = MARGIN_COMPACT;
    ui.mark(margin, y, 20.0, 23.0);
    let pw = m.pill.as_ref().map_or(0.0, |p| mode_pill_width(p, ui));
    // The name where it ends before the pill; the app's word (DEMO, OFFLINE) under FARADAY where
    // the two do not fit side by side; the mark alone where the pill leaves no room for it.
    let (nx, ny) = (margin + 28.0, y + 6.0);
    let pill_x = w - margin - pw;
    let start = if m.pill.is_some() { pill_x } else { w - margin };
    // The receiver's mark, as on every bar, left of the pill (or at the right edge without one),
    // centred on the pill's line; the name ends before it.
    let start = match &m.receiver {
        Some((action, label)) => icon_action(
            ui,
            (start, y - 2.0 + MODE_PILL_HEIGHT / 2.0),
            Icon::Warning,
            (action.clone(), false, label),
        ),
        None => start,
    };
    let room = m.right.min(start) - GAP;
    ui.wordmark_fitted((nx, ny, room - nx), 11.0, Role::OnSurface, m.suffix);
    if let Some(p) = &m.pill {
        draw_mode_pill(p, ui, (pill_x, y - 2.0), None);
    }
}

/// The sidebar: the tabs, what is under way, and, at its foot, what holds the idle lock
/// (`docs/LAYOUT.md` §3).
pub struct SidebarModel<'s, A> {
    /// Its width.
    pub w: f32,
    /// The word after the wordmark.
    pub suffix: NameSuffix,
    /// The tabs, each one of Material's destinations, from just under the name.
    pub tabs: Vec<Dest<'s, A>>,
    /// The words of a count past 999.
    pub many: Shown<'s>,
    /// Scan, a tonal button directly under the last tab on every page.
    pub scan: ButtonModel<'s, A>,
    /// What holds the idle lock, as a plain neutral tag at the foot; none where nothing does.
    pub lock_held: Option<Shown<'s>>,
}

/// The shield's box at the sidebar's top left; what stands at the foot is as far above it as
/// the box's top is from the top.
const MARK_X: f32 = 24.0;
const MARK_TOP: f32 = 20.0;
const MARK_W: f32 = 24.0;
const MARK_H: f32 = 32.0;

/// Draws the sidebar `h` tall from the window's left, flat on the surface as the page is: the mark, the name with its word centred
/// on the mark, its capitals 9 tall, each tab a touch target tall as an icon and label in a row
/// (the current one on a pill), Scan under the last, the lock tag at the foot.
pub fn draw_sidebar<A: Pressed>(m: &SidebarModel<'_, A>, ui: &mut Ui<'_, A>, h: f32) {
    // At rest at level 0 as the rail is (F353): no shadow, the window's own surface, a divider
    // at its edge, on every window, theme and contrast.
    ui.fill(0.0, 0.0, m.w, h, 0.0, Role::Surface);
    ui.fill(m.w - 1.0, 0.0, 1.0, h, 0.0, Role::OutlineVariant);
    ui.mark(MARK_X, MARK_TOP, MARK_W, MARK_H);
    ui.wordmark_named(58.0, 31.5, 9.0, Role::OnSurface, m.suffix);
    let mut y = 64.0;
    let (x, w) = (12.0, m.w - 24.0);
    for d in &m.tabs {
        destination_row(ui, (x, y, w), d, (&m.many, None));
        y += TOUCH;
    }
    button::draw(&m.scan, ui, (x, y + GRID, Some(w), BUTTON_H));
    if let Some(tag) = &m.lock_held {
        let (tx, ty) = (16.0, h - MARK_TOP - TAG_H);
        let room = m.w - 32.0 - ui.chip_width("");
        ui.showing(tag, |ui| {
            let text = ui.fit_as(BODY_S, tag.as_str(), room);
            ui.tag(tx, ty, &text, Status::Neutral);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, frame, pixel};
    use faraday_atoms::{ComponentId, Motion, MotionStore, Theme};

    /// The page's scroll, keyed by this anchor.
    const PAGE: Anchor = Anchor {
        scope: "page",
        n: 1,
    };

    /// Invariant: The top app bar looks like the page while the page is at its top and looks different once the page is scrolled under it.
    /// Regression: The bar keeps one fill however far the page is scrolled under it, so a page running under it is not told apart from it.
    /// Owner: kit
    #[test]
    fn the_top_app_bar_looks_different_once_the_page_scrolls_under_it() {
        let mut bars = Vec::new();
        for offset in [0.0, 30.0] {
            let mut c = canvas(160);
            let mut store = MotionStore::new();
            store.set(
                ComponentId(Anchor { scope: "", n: 0 }, PAGE),
                Motion::Region {
                    offset,
                    velocity: 0.0,
                    stretch: 0.0,
                    extent: 0.0,
                    bar_shown_ms: 0,
                },
            );
            let pointer = at_rest(None);
            let m: TopBarModel<'_, P> = TopBarModel {
                back: None,
                title: Shown::plain("Home"),
                pill: None,
                item_name: false,
                in_sheet: false,
                under: Some(PAGE),
                right: 640.0,
                power: None,
                tools: Vec::new(),
                more: None,
                cancel: None,
                choices: None,
                leave: None,
                close: None,
            };
            let mut ui = Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
            draw_top(&m, &mut ui, 640.0);
            ui.finish();
            bars.push(pixel(&c, 600, 4));
        }
        assert_ne!(bars[0], bars[1]);
    }

    fn dest(n: u8, current: bool) -> Dest<'static, P> {
        Dest {
            icon: Icon::House.into(),
            label: Shown::plain("Home"),
            offered: Offered::Yes(P(n)),
            current,
            badge: Badge::None,
            flows: 0,
            bar: true,
        }
    }

    /// Invariant: On a window too short for every destination at its full height the rail keeps each destination a touch target below the last, Scan under them all.
    /// Regression: A low window packs the rail's destinations closer than a finger's width, or draws Scan over the last one.
    /// Owner: kit
    #[test]
    fn a_low_rail_keeps_every_destination_a_touch_target_apart() {
        let m = RailModel {
            nav: NavModel {
                dests: (0..5).map(|i| dest(i, i == 0)).collect(),
                many: Shown::plain("999+"),
            },
            under: vec![dest(5, false)],
            foot: vec![dest(6, false)],
            button: Some(RailButton {
                icon: Icon::Scan,
                label: Shown::plain("Scan"),
                press: P(9),
            }),
            mark: true,
        };
        let mut c = canvas(160);
        let mut touch = 0;
        let out = frame(&mut c, &at_rest(None), |ui| {
            touch = ui.px(ui.touch);
            draw(&m, ui, 440.0);
        });
        let mut tops: Vec<i32> = out
            .hits
            .iter()
            .filter(|h| h.press != P(9))
            .map(|h| h.rect.y)
            .collect();
        tops.sort();
        assert_eq!(tops.len(), 7);
        assert!(tops.windows(2).all(|w| w[1] - w[0] >= touch), "{tops:?}");
        let scan = out.hits.iter().find(|h| h.press == P(9)).unwrap().rect.y;
        assert!(scan >= tops[5] + touch, "{scan} {tops:?}");
    }

    /// Invariant: The sidebar's tabs stand one touch target apart from just under the name, and Scan stands under the last tab.
    /// Regression: The tabs overlap or Scan is drawn over the last tab, as when the row height is dropped.
    /// Owner: kit
    #[test]
    fn the_sidebar_stacks_its_tabs_and_puts_scan_under_the_last() {
        let m = SidebarModel {
            w: 280.0,
            suffix: NameSuffix::Offline,
            tabs: (0..4).map(|i| dest(i, i == 1)).collect(),
            many: Shown::plain("999+"),
            scan: ButtonModel {
                label: Shown::plain("Scan"),
                style: faraday_atoms::Style::Tonal,
                offered: Offered::Yes(P(9)),
                chosen: false,
                icon: Some(Icon::Scan),
            },
            lock_held: None,
        };
        let mut c = canvas(160);
        let mut touch = 0;
        let out = frame(&mut c, &at_rest(None), |ui| {
            touch = ui.px(ui.touch);
            draw_sidebar(&m, ui, 480.0);
        });
        let ys: Vec<i32> = (0..4)
            .map(|i| out.hits.iter().find(|h| h.press == P(i)).unwrap().rect.y)
            .collect();
        assert!(ys.windows(2).all(|w| w[1] - w[0] == touch), "{ys:?}");
        let scan = out.hits.iter().find(|h| h.press == P(9)).unwrap().rect.y;
        assert!(scan >= ys[3] + touch);
    }

    /// Invariant: The sidebar and the rail rest flat in every theme and contrast: past their edge line the page is the same colour right up to it, with no shadow (the fill being the page's own is held by the device product's nav_flat tests).
    /// Regression: The navigation drawn raised, with a shadow over the page beside it, or on a fill apart from the page's.
    /// Owner: kit
    #[test]
    fn the_sidebar_and_the_rail_sit_flat_on_the_page() {
        let (w, h) = (280.0_f32, 480.0_f32);
        for theme in Theme::all() {
            for rail in [false, true] {
                let mut c = canvas(160);
                let mut store = MotionStore::new();
                let pointer = at_rest(None);
                {
                    let mut ui = Ui::new(&mut c, theme, 1.0, &mut store, &pointer, true);
                    if rail {
                        let m = RailModel {
                            nav: NavModel {
                                dests: (0..4).map(|i| dest(i, i == 1)).collect(),
                                many: Shown::plain("999+"),
                            },
                            under: Vec::new(),
                            foot: Vec::new(),
                            button: None,
                            mark: false,
                        };
                        draw(&m, &mut ui, h);
                    } else {
                        let m = SidebarModel {
                            w,
                            suffix: NameSuffix::Offline,
                            tabs: (0..4).map(|i| dest(i, i == 1)).collect(),
                            many: Shown::plain("999+"),
                            scan: ButtonModel {
                                label: Shown::plain("Scan"),
                                style: faraday_atoms::Style::Tonal,
                                offered: Offered::Yes(P(9)),
                                chosen: false,
                                icon: Some(Icon::Scan),
                            },
                            lock_held: None,
                        };
                        draw_sidebar(&m, &mut ui, h);
                    }
                    ui.finish();
                }
                let page = pixel(&c, 600, 300);
                // The edge line: low on the window, where only the navigation's fill stands, the
                // first column that is not the fill's colour. A shadow would follow it.
                let fill = pixel(&c, 0, 440);
                let edge = (0..600)
                    .find(|&x| pixel(&c, x, 440) != fill)
                    .expect("the navigation draws its edge line");
                for x in edge + 1..edge + 24 {
                    assert_eq!(pixel(&c, x, 300), page, "{theme:?} rail {rail}: x {x}");
                }
            }
        }
    }

    /// Invariant: The mode pill's press target stays inside the bar it stands in.
    /// Regression: A pill against the bar's lower edge takes a press target that runs past the bar and is cut.
    /// Owner: kit
    #[test]
    fn the_mode_pill_keeps_its_press_target_inside_the_bar() {
        let m = ModePill {
            label: Shown::plain("Testnet"),
            press: P(1),
            arrow: false,
        };
        let mut c = canvas(160);
        let out = frame(&mut c, &at_rest(None), |ui| {
            draw_mode_pill(&m, ui, (100.0, 40.0), Some(56.0));
        });
        let hit = &out.hits[0];
        assert!(hit.target.y + hit.target.h <= 56, "{:?}", hit.target);
    }

    /// Invariant: Home's head draws the wireless receiver's mark, with its tooltip, while one is attached, and nothing where none is.
    /// Regression: The head leaves room for the receiver's mark and never draws it, so an attached receiver goes unmarked on Home.
    /// Owner: kit
    #[test]
    fn homes_head_draws_the_receiver_mark_only_while_one_is_attached() {
        let tips = |receiver: Option<(P, Shown<'static>)>| {
            let mut c = canvas(160);
            let m: HeadModel<'_, P> = HeadModel {
                suffix: NameSuffix::Offline,
                pill: None,
                right: 400.0,
                receiver,
                bar: false,
            };
            frame(&mut c, &at_rest(None), |ui| {
                draw_head(&m, ui, (10.0, 400.0))
            })
            .tips
        };
        assert!(tips(None).is_empty());
        let drawn = tips(Some((P(9), Shown::plain("Wireless keyboard"))));
        assert_eq!(drawn.len(), 1);
        assert_eq!(
            (drawn[0].press, drawn[0].text.as_str()),
            (P(9), "Wireless keyboard")
        );
    }
}
