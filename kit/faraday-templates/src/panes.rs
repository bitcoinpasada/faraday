//! The pane container (09 §3.3, `docs/HUB-LAYOUT.md`): where a page's panes stand and how long
//! a change of page takes. A page declares its panes and the container places them; the page
//! places none itself. F350's one shape: on the desktop sizes two full-height panes, the session
//! pane at the left and the page's menu pane at the right, stand in the same two places on every
//! page, their surfaces fixed and their content scrolling inside; the menu pane's content stands
//! in one centred column (reading content) or a wider centred grid. It also owns the level ends of
//! a flow's pair, the dividers, Guide's pane at the right edge and the rule of a change of page.

use faraday_atoms::region::Region;
use faraday_atoms::{Anchor, Pressed, Shown, Ui};
use faraday_molecules::caution::{self, CautionModel, Size as CautionSize};
use faraday_organisms::content::{self, EmptyModel};
use faraday_organisms::row_details::{self, RowDetailsModel};
pub use faraday_organisms::session_pane::Mode;
use faraday_organisms::session_pane::{self, SessionPaneModel};
use faraday_tokens::dims::{
    CHOICES_PANE_MAX, CHOICES_PANE_MIN, CHOICES_PANE_SHARE, CODEX32_MAIN_MIN, COLUMN_MAX,
    FLOW_CARD_MIN, LIST_PANE, MARGIN_WIDE, PAD, SESSION_PANE, SESSION_PANE_XL, SHAPE_L, SHAPE_M,
    SPACER, SUPPORT_PANE, SUPPORT_PANE_TOP, TOUCH,
};
use faraday_tokens::elevation::{ELEVATION_FAB, ELEVATION_SHEET};
use faraday_tokens::motion::MOTION_MEDIUM2;
use faraday_tokens::palette::Role;

use crate::screen::page_room;

/// The width rule of what stands in the menu pane (F350 point 6).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile {
    /// Reading content (lists, rows, fields, text, a flow's step): one column up to
    /// `COLUMN_MAX`, centred in the menu pane.
    Card,
    /// Wide content (Settings' tiles, Tools' and Check's grid of tiles): centred on the same line,
    /// the pane less a `MARGIN_WIDE` at each side, its grid by the tile rule.
    Fill,
}

/// What stands at a pair's left.
pub enum Left {
    /// The session pane, drawn by the container from what the frame fills in ([`Parts::session`]):
    /// a page declares it, in the mode it shows beside the page, and holds no model of it. In
    /// Files' mode ([`Mode::Files`]) the pane's content is the page's, declared as data (the menu
    /// page's [`FilesPane`](crate::menu_page::FilesPane), sections) and drawn by the template in
    /// the pane the container stands ([`Parts::files`]); never a page's own drawing.
    Session(Mode),
}

/// What a room too narrow for the pair gets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Narrow {
    /// The card, then its pane at the right.
    PaneAtRight,
    /// No pair: the page draws its one column.
    OneColumn,
}

/// A page's panes, declared once beside its code: what stands at the left (the session pane's
/// model, or a pane of the page's own) and the width rule of the tile.
pub struct Panes {
    /// What stands at the left.
    pub left: Left,
    /// The tile and its width rule.
    pub tile: Tile,
    /// What the panes do on the narrow layout.
    pub narrow: Narrow,
    /// Where the tile's scroll stands where the tile is taller than the pair's height: a page that
    /// declares a pair declares this with it.
    pub tile_scroll: Anchor,
}

/// The template's drawing of the content of the session pane in Files' mode, at `(x, y, w)`;
/// returns its height. The pane draws its surface and its heading and scrolls the content within
/// it.
pub type FilesBody<'a, A> = &'a mut dyn FnMut(&mut Ui<'_, A>, (f32, f32, f32)) -> f32;
/// A tile's foot, drawn at the place it is given, `(x, y, w)`; returns its height.
pub type FootPane<'a, A> = &'a dyn Fn(&mut Ui<'_, A>, (f32, f32, f32)) -> f32;

/// What a page gives the container besides its [`Panes`]: all of it optional, none by default
/// ([`Parts::none`]).
pub struct Parts<'a, 's, A: Pressed> {
    /// What the session pane holds in Files' mode ([`Left::Session`] of [`Mode::Files`]): the
    /// page's content, which the pane's container stands in the pane at the session pane's place.
    pub files: Option<FilesPart<'a, 's, A>>,
    /// A line at the top of the menu pane (the boot medium's, Files': it is about what the stick
    /// holds, which stands there) and over the tab row of the one column. The session pane keeps
    /// its place and height whether it shows or not.
    pub line: Option<&'a Shown<'s>>,
    /// The open row's details, which stand in the menu pane's place.
    pub details: Option<&'a RowDetailsModel<'s, A>>,
    /// The menu pane's content is one empty state, drawn centred in the pane (DESIGN §4.14).
    pub empty: Option<&'a EmptyModel<'s, A>>,
    /// The scroll of the tile in a pair, which scrolls within the window's height.
    pub scroll: Option<Anchor>,
    /// The session pane the frame filled in, which a pair's `Left::Session` draws; none where
    /// the frame holds no session.
    pub session: Option<&'a SessionPaneModel<'s, A>>,
    /// The tile's foot (the ways' row of Wallets start, `docs/MENU-PAGE.md` §8): at the foot of
    /// what the tile lists where it fits, pinned at the tile's foot where the tile scrolls. A
    /// page that gives one leaves the tile's surface to the container, which draws it round
    /// both.
    pub foot: Option<FootPane<'a, A>>,
}

/// The session pane in Files' mode: its heading, the scroll of its content and the drawing of
/// the content.
pub struct FilesPart<'a, 's, A: Pressed> {
    /// The pane's heading.
    pub heading: &'a Shown<'s>,
    /// The scroll of the content where it is taller than the pair's height.
    pub scroll: Anchor,
    /// The content's drawing.
    pub body: FilesBody<'a, A>,
}

impl<A: Pressed> Parts<'_, '_, A> {
    /// Nothing besides the panes.
    pub fn none() -> Self {
        Parts {
            files: None,
            line: None,
            details: None,
            empty: None,
            scroll: None,
            session: None,
            foot: None,
        }
    }
}

/// Where a pair's two panes stand, from the room's left edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// The left edge of the session card.
    pub card_x: f32,
    /// The width of the session card.
    pub card_w: f32,
    /// The left edge of the page's pane.
    pub pane_x: f32,
    /// The width of the page's pane.
    pub pane_w: f32,
    /// The space between the card and the pane.
    pub gap: f32,
}

impl Place {
    /// Whether the pane stands at the card's left: the pair.
    pub fn pane_left(&self) -> bool {
        self.pane_x < self.card_x
    }
}

/// The room Guide's pane takes at the right edge: the pane, the spacer before it and the margin
/// after it.
pub fn guide_room() -> f32 {
    SUPPORT_PANE + SPACER + MARGIN_WIDE
}

/// The session pane's width: `SESSION_PANE`, `SESSION_PANE_XL` from the extra-large class
/// (F350 point 3).
pub fn session_w(xl: bool) -> f32 {
    if xl { SESSION_PANE_XL } else { SESSION_PANE }
}

/// Whether a `room` beside the navigation holds the session pane and a menu pane of at least
/// `FLOW_CARD_MIN` with Guide's pane beside it (F350 point 8): with the sidebar and the 480 dp
/// session pane, a window of 1776 dp.
pub fn holds_guide(room: f32, xl: bool) -> bool {
    room >= MARGIN_WIDE + session_w(xl) + SPACER + FLOW_CARD_MIN + guide_room()
}

/// Where a supporting pane stands: for the page area at `x0`, `cw` wide, in a window `h` tall,
/// the pane's left edge, its top, its width and the height it shows. Its right edge is
/// `MARGIN_WIDE` from the area's, and its top is below the top-right strip.
pub fn guide_place((x0, cw, h): (f32, f32, f32)) -> (f32, f32, f32, f32) {
    guide_place_at(x0 + cw - MARGIN_WIDE - SUPPORT_PANE, h)
}

/// The supporting pane's place with its left edge at `x`, in a window `h` tall.
pub fn guide_place_at(x: f32, h: f32) -> (f32, f32, f32, f32) {
    (
        x,
        SUPPORT_PANE_TOP,
        SUPPORT_PANE,
        (h - SUPPORT_PANE_TOP - MARGIN_WIDE).max(TOUCH),
    )
}

/// Whether a page area `cw` wide stands a column at the right of its work (Make codex32 shares'
/// dice sheet, `docs/LAYOUT.md` §16.1): on a window with more than one column, wherever the work
/// keeps `CODEX32_MAIN_MIN` beside the supporting pane's room. Arithmetic.
pub fn column_stands(cw: f32, compact: bool) -> bool {
    !compact && cw - guide_room() - MARGIN_WIDE >= CODEX32_MAIN_MIN
}

/// Draws `column` in the supporting pane's place at the right of a page area `cw` wide and `h`
/// tall, where [`column_stands`]: it holds its place while the page scrolls beside it and
/// scrolls within itself where it is taller than the window, under the anchor `scroll`.
pub fn draw_column<A: Pressed>(
    column: &content::Content<'_, A>,
    ui: &mut Ui<'_, A>,
    (cw, h): (f32, f32),
    scroll: Anchor,
) {
    let (x, _, w, _) = guide_place((0.0, cw, h));
    let clip = ui.rect(x, 0.0, w, h);
    let open = ui.region_open(Region::new(scroll, clip).moves());
    let used = content::draw(column, ui, (x, 0.0, w));
    ui.region_close(open, used + MARGIN_WIDE - h);
}

/// The side panel beside a step-by-step column: as wide as its share of `cw`, between the
/// choices pane's least and most.
pub fn side_panel_w(cw: f32) -> f32 {
    (cw * CHOICES_PANE_SHARE).clamp(CHOICES_PANE_MIN, CHOICES_PANE_MAX)
}

/// The pane's width at the right of content that fills an area `area_w` wide (a flow's wide
/// content, the backup board's list): the side panel's.
pub fn pane_beside_work(area_w: f32) -> f32 {
    side_panel_w(area_w)
}

/// The widest side panel a page's column can have beside it.
pub fn side_panel_widest() -> f32 {
    side_panel_w(f32::INFINITY)
}

/// Where a pair ends, level: the longer of its two sides, at most `most`.
pub fn level(a: f32, b: f32, most: f32) -> f32 {
    a.max(b).min(most)
}

/// The pair in a `room` wide: the pane `LIST_PANE` wide and the card the rest up to
/// `COLUMN_MAX`; in a narrower room the card narrows to `FLOW_CARD_MIN`, then the pane down to
/// `CHOICES_PANE_MIN`. `None` where the pair at its narrowest does not fit.
pub fn pair(room: f32) -> Option<Place> {
    pair_by(room, false)
}

/// [`pair`] with `guide` when Guide's pane stands at the room's right edge: the pair then
/// stands left of its room, as far left as the room needs.
pub fn pair_by(room: f32, guide: bool) -> Option<Place> {
    let stays = pair_in(room, false)?;
    if !guide {
        return Some(stays);
    }
    // The left pane stays where it is and the card ends left of Guide's room where that leaves
    // it `FLOW_CARD_MIN`; else the pair moves left only as far as the pane needs.
    let avail = room - guide_room() - stays.card_x;
    if avail < FLOW_CARD_MIN {
        return pair_in(room, true);
    }
    Some(Place {
        card_w: stays.card_w.min(avail),
        ..stays
    })
}

/// The pair in a `room` wide, stood left of Guide's room as far as it needs where `guide`.
fn pair_in(room: f32, guide: bool) -> Option<Place> {
    let limit = if guide { room - guide_room() } else { room };
    // A margin at the left, and at the right unless Guide's room has it.
    let avail = limit
        - if guide {
            MARGIN_WIDE
        } else {
            2.0 * MARGIN_WIDE
        };
    if avail < FLOW_CARD_MIN + SPACER + CHOICES_PANE_MIN {
        return None;
    }
    let card_w = (avail - SPACER - LIST_PANE).clamp(FLOW_CARD_MIN, COLUMN_MAX);
    let pane_w = (avail - SPACER - card_w).clamp(CHOICES_PANE_MIN, LIST_PANE);
    let unit = pane_w + SPACER + card_w;
    let centred = ((room - unit) / 2.0).max(MARGIN_WIDE);
    let pane_x = if guide {
        centred.min(limit - unit)
    } else {
        centred
    };
    Some(Place {
        card_x: pane_x + pane_w + SPACER,
        card_w,
        pane_x,
        pane_w,
        gap: SPACER,
    })
}

/// The two panes where they always stand (F350 points 1 and 3): the session pane `MARGIN_WIDE`
/// from the room's left edge, `session_w(xl)` wide, a `SPACER` right of it the menu pane, which
/// takes the rest to `MARGIN_WIDE` from the room's right edge, or from Guide's room with `guide`.
/// `None` where the menu pane would be narrower than `FLOW_CARD_MIN`: the page is one column.
pub fn fixed(room: f32, xl: bool, guide: bool) -> Option<Place> {
    let pane_w = session_w(xl);
    let card_x = MARGIN_WIDE + pane_w + SPACER;
    let end = if guide {
        room - guide_room()
    } else {
        room - MARGIN_WIDE
    };
    let card_w = end - card_x;
    (card_w >= FLOW_CARD_MIN).then_some(Place {
        card_x,
        card_w,
        pane_x: MARGIN_WIDE,
        pane_w,
        gap: SPACER,
    })
}

/// Where reading content stands in a menu pane `menu_w` wide: its offset from the pane's left
/// edge and its width, one column of at most `COLUMN_MAX`, centred; where the pane is narrower than
/// the column and its margins, the pane less `MARGIN_WIDE` at each side.
pub fn column(menu_w: f32) -> (f32, f32) {
    let w = (menu_w - 2.0 * MARGIN_WIDE).clamp(0.0, COLUMN_MAX);
    ((menu_w - w) / 2.0, w)
}

/// Where wide content stands in a menu pane `menu_w` wide, on the same centre line: the pane less
/// `MARGIN_WIDE` at each side.
pub fn wide(menu_w: f32) -> (f32, f32) {
    (MARGIN_WIDE, (menu_w - 2.0 * MARGIN_WIDE).max(0.0))
}

/// A room too narrow for the pair: the card's column, a spacer and the pane at its right,
/// centred in the `room`. With `guide` the card narrows from its widest first, then the pane, as
/// far as Guide's pane needs, and they stand left of its room.
pub fn pane_at_right(room: f32, guide: bool) -> Place {
    let limit = if guide { room - guide_room() } else { room };
    let avail = limit - MARGIN_WIDE;
    let pane0 = side_panel_w(room);
    let floor = if guide { FLOW_CARD_MIN } else { 0.0 };
    let card_w = (avail - SPACER - pane0).clamp(floor, COLUMN_MAX.max(floor));
    let pane_w = if guide {
        (avail - SPACER - card_w).clamp(CHOICES_PANE_MIN, pane0)
    } else {
        pane0
    };
    let unit = card_w + SPACER + pane_w;
    let centred = ((room - unit) / 2.0).max(MARGIN_WIDE);
    let card_x = if guide {
        centred.min(limit - unit)
    } else {
        centred
    };
    Place {
        card_x,
        card_w,
        pane_x: card_x + card_w + SPACER,
        pane_w,
        gap: SPACER,
    }
}

/// A wide flow's place in a `room`: the card from the navigation's edge plus `MARGIN_WIDE`, the
/// pane at its right edge, the work width between them (`card_w`) on every step.
pub fn at_edge(room: f32, guide: bool) -> Place {
    // Beside Guide's pane the pane stands left of its room.
    let end = if guide { room - guide_room() } else { room };
    let pane_w = side_panel_w(room);
    let pane_x = end - MARGIN_WIDE - pane_w;
    Place {
        card_x: MARGIN_WIDE,
        card_w: pane_x - SPACER - MARGIN_WIDE,
        pane_x,
        pane_w,
        gap: SPACER,
    }
}

impl Panes {
    /// Where the panes stand side by side in a `room` wide, the session pane at `xl` width or
    /// not; `None` where the page has one column there.
    pub fn place(&self, room: f32, xl: bool) -> Option<Place> {
        self.place_by(room, xl, false)
    }

    /// [`Panes::place`] with `guide` when Guide's pane stands at the room's right edge: the menu
    /// pane's right edge moves left, the session pane stands still.
    pub fn place_by(&self, room: f32, xl: bool, guide: bool) -> Option<Place> {
        let guide = guide && holds_guide(room, xl);
        fixed(room, xl, guide).or_else(|| match self.narrow {
            Narrow::PaneAtRight => Some(pane_at_right(room, guide)),
            Narrow::OneColumn => None,
        })
    }

    /// Where the content of the menu pane `menu_w` wide stands: its offset and width.
    pub fn content(&self, menu_w: f32) -> (f32, f32) {
        match self.tile {
            Tile::Card => column(menu_w),
            Tile::Fill => wide(menu_w),
        }
    }
}

// ---- the lines of a pair ----

/// The tile's surface: raised at level 1 as the cards beside it, an outline in its place at High
/// contrast (which casts no shadow).
pub fn tile_surface<A: Pressed>(ui: &mut Ui<'_, A>, (x, y, w, h): (f32, f32, f32, f32)) {
    ui.shadow(x, y, w, h, SHAPE_M, ELEVATION_SHEET);
    ui.fill(x, y, w, h, SHAPE_M, Role::SurfaceContainerLow);
    if ui.theme.is_high_contrast() {
        ui.stroke(x, y, w, h, SHAPE_M, Role::Outline);
    }
}

/// How far the pair's limit stands above the card's top: the heading starts a padding under the
/// top bar, so it stands half a padding under it.
const OUTLINE_ABOVE: f32 = PAD / 2.0;

/// A flow's one card: from `from` to `to` (the corners, x and y), filled a step off the page at
/// level 3, with a thin outline at High contrast only. Drawn before what stands on it.
pub fn card<A: Pressed>(ui: &mut Ui<'_, A>, from: (f32, f32), to: (f32, f32)) {
    let (x, y) = from;
    let (w, h) = (to.0 - x, to.1 - y);
    if h <= 0.0 {
        return;
    }
    ui.shadow(x, y, w, h, SHAPE_L, ELEVATION_FAB);
    ui.fill(x, y, w, h, SHAPE_L, Role::SurfaceContainerLow);
    if ui.theme.is_high_contrast() {
        ui.stroke(x, y, w, h, SHAPE_L, Role::OutlineVariant);
    }
}

/// The raised card of a pair on a page that scrolls whole: a padding outside `edges` (the
/// panes' left and right) and above `top`, where their content starts, down to a padding under
/// `end`, where the longer side ends. The content is measured first, so the card is drawn to
/// the foot it has this frame, never one kept from the last.
pub fn pair_card<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (left, right): (f32, f32),
    (top, end): (f32, f32),
) {
    card(ui, (left - PAD, top - PAD), (right + PAD, end + PAD));
}

/// The card's top and foot limits: where the pair stands, its card's top and the line a padding
/// above the window's foot; else the page's.
pub fn limits(left: bool, compact: bool, top: f32, view_h: f32) -> (f32, f32) {
    if left {
        (top - OUTLINE_ABOVE, view_h - PAD)
    } else {
        (if compact { top } else { 0.0 }, view_h)
    }
}

/// One card's divider: at `at`, the middle of the gap, inset by the card's padding, from `top` to
/// where the taller side ends.
pub fn divider<A: Pressed>(ui: &mut Ui<'_, A>, (at, top, end): (f32, f32, f32)) {
    if end - top > 2.0 * PAD {
        ui.fill(
            at,
            top + PAD,
            1.0,
            end - top - 2.0 * PAD,
            0.0,
            Role::OutlineVariant,
        );
    }
}

// ---- drawing the panes ----

/// What scrolls inside a pane: `content` is drawn from the top of the view `(x, y, w, h)`, which
/// stands a padding inside the pane's top and foot so the pane's rounded corners and its surface
/// never move; it returns the height it took. The region is on the pane's own ground, so its
/// edges fade into the pane and not into the page (F350 point 6).
fn scroll_in<A: Pressed>(
    ui: &mut Ui<'_, A>,
    id: Anchor,
    (x, y, w, h): (f32, f32, f32, f32),
    content: impl FnOnce(&mut Ui<'_, A>) -> f32,
) {
    let clip = ui.rect(x, y, w, h);
    let mark = ui.presses_mark();
    let open = ui.region_open(
        Region::new(id, clip)
            .on(Role::SurfaceContainerLow)
            .fades_into(Role::SurfaceContainerLow),
    );
    let used = content(ui);
    ui.clip_presses_since(mark, clip);
    ui.region_close(open, (used - h).max(0.0));
}

/// The one raised card of a page's one column (a room too narrow for the pair): the surface
/// round the tile and its foot, the content a padding inside it. Returns its height.
fn card_of<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    tile: &impl Fn(&mut Ui<'_, A>, (f32, f32, f32)) -> f32,
    foot: Option<FootPane<'_, A>>,
) -> f32 {
    let inner = |ui: &mut Ui<'_, A>, (x, y): (f32, f32)| {
        let list = tile(ui, (x + PAD, y + PAD, w - 2.0 * PAD));
        match foot {
            Some(foot) => list + foot(ui, (x + PAD, y + PAD + list, w - 2.0 * PAD)),
            None => list,
        }
    };
    let need = ui.measured(|ui| inner(ui, (0.0, 0.0))) + 2.0 * PAD;
    tile_surface(ui, (x, y, w, need));
    inner(ui, (x, y));
    need
}

/// Draws the panes in the `room` wide from `x0`. Where the room holds the pair (F350 point 1) the
/// session pane and the menu pane stand in their two fixed places, full height from
/// `SUPPORT_PANE_TOP` to `MARGIN_WIDE` above the window's foot, their surfaces still and their
/// content scrolling inside; the tile draws in the place it is given, `(x, y, w)`, where the
/// pane's content column stands, and returns its height. Else the session pane stands above the
/// tile in one column from `y`. Returns the height the panes take.
pub fn draw_with<A: Pressed>(
    m: &Panes,
    ui: &mut Ui<'_, A>,
    (x0, room): (f32, f32),
    y: f32,
    mut parts: Parts<'_, '_, A>,
    tile: impl Fn(&mut Ui<'_, A>, (f32, f32, f32)) -> f32,
) -> f32 {
    let (_, h) = page_room(ui);
    let xl = ui.session_pane_xl();
    let guide = ui.guide_stands() && holds_guide(room, xl);
    let foot = parts.foot;
    let Some(p) = m.place_by(room, xl, guide) else {
        let (ox, w) = m.content(room);
        let line = parts
            .line
            .map_or(0.0, |l| line_over(ui, l, (x0 + ox, y, w)));
        let above = one_column_above(m, parts.session, ui, (x0 + ox, y + line, w));
        return line + above + card_of(ui, (x0 + ox, y + line + above, w), &tile, foot);
    };
    // The menu pane glides as Guide's pane comes or goes beside it; the session pane stands.
    let p = glided_card(ui, p);
    let top = SUPPORT_PANE_TOP;
    let pane_h = (h - top - MARGIN_WIDE).max(TOUCH);
    let left = (x0 + p.pane_x, top, p.pane_w, pane_h);
    match (&m.left, parts.files.as_mut()) {
        // Files' mode: the pane's content is the page's, which the page's template draws in the
        // pane (`docs/SESSION-PANE.md`).
        (Left::Session(Mode::Files), files) => {
            if let Some(files) = files {
                ui.session_pane_at(left, false);
                session_pane::draw_files(ui, left, (files.heading, files.scroll), |ui, at| {
                    (files.body)(ui, at)
                });
            }
        }
        (Left::Session(_), _) => {
            if let Some(session) = parts.session {
                ui.session_pane_at(left, false);
                session_pane::draw_page(session, ui, left);
            }
        }
    }
    let menu = (x0 + p.card_x, top, p.card_w, pane_h);
    if let Some(d) = parts.details {
        row_details::draw(d, ui, menu);
        return pane_h;
    }
    tile_surface(ui, menu);
    let (dx, cw) = m.content(p.card_w);
    let (cx, from) = (menu.0 + dx, top + PAD);
    // A line across the page stands at the top of the menu pane, the content it is about, and
    // stays there as the content scrolls under it; the session pane keeps its place and height.
    let line = parts.line.map_or(0.0, |l| line_over(ui, l, (cx, from, cw)));
    let from = from + line;
    // A sole empty state is centred; with a foot (the page's ways in) the list stands at the top
    // line with its foot under it, as it does with rows, so the ways are never lost.
    if let (Some(empty), None) = (parts.empty, foot) {
        content::draw_empty_centred(empty, ui, (cx, top + line, cw, pane_h - line));
        return pane_h;
    }
    let view = pane_h - 2.0 * PAD - line;
    let id = parts.scroll.unwrap_or(m.tile_scroll);
    let tile = &tile;
    match foot {
        None => {
            // Measured first, so a tile that divides its cards by the heights it draws them at
            // does so on the frame its content changes.
            let need = ui.measured(|ui| tile(ui, (0.0, 0.0, cw)));
            scroll_in(ui, id, (menu.0, from, p.card_w, view), |ui| {
                tile(ui, (cx, from, cw));
                need
            });
        }
        Some(foot) => {
            let list = ui.measured(|ui| tile(ui, (0.0, 0.0, cw)));
            let foot_h = ui.measured(|ui| foot(ui, (0.0, 0.0, cw)));
            if list + foot_h <= view {
                // The foot stands right under what the tile lists.
                tile(ui, (cx, from, cw));
                foot(ui, (cx, from + list, cw));
            } else {
                // The tile scrolls above its foot, which stands still at the pane's foot.
                let end = top + pane_h - foot_h;
                scroll_in(ui, id, (menu.0, from, p.card_w, end - from), |ui| {
                    tile(ui, (cx, from, cw))
                });
                ui.fill(menu.0, end, p.card_w, 1.0, 0.0, Role::OutlineVariant);
                foot(ui, (cx, end, cw));
            }
        }
    }
    pane_h
}

/// A line across the page at `(x, y)`, `w` wide: a caution in the warning tone, with a gap under
/// it. Returns the height it takes, the gap counted.
pub fn line_over<A: Pressed>(
    ui: &mut Ui<'_, A>,
    line: &Shown<'_>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let caution = CautionModel {
        text: line.clone(),
        size: CautionSize::Label,
    };
    caution::draw(&caution, ui, (x, y, w)) + SPACER
}

/// The span `x`, `w` of a pane on its way from where it stood to its new place, under the
/// container's own anchor `n`: the box is keyed as a pair's move is ([`glided`]) and takes the
/// time Guide's pane slides in over (`SLIDE_MS`), so the menu pane's edge keeps with it;
/// horizontal only, so a change of height moves nothing.
fn glided_span<A: Pressed>(ui: &mut Ui<'_, A>, n: u32, (x, w): (f32, f32)) -> (f32, f32) {
    let id = Anchor { scope: "panes", n };
    let to = ui.rect(x, 0.0, w, 1.0);
    let r = ui.glide_rect(id, to, faraday_atoms::motion::SLIDE_MS);
    let f = ui.f;
    (r.x as f32 / f - ui.ox, r.w as f32 / f)
}

/// The pair's card where it stands on its way from its old width and place to the new one: the
/// pane comes or goes beside it (Guide's pane, a window resized). The pane container keys and
/// times it, no page does.
pub fn glided_card<A: Pressed>(ui: &mut Ui<'_, A>, p: Place) -> Place {
    let (card_x, card_w) = glided_span(ui, 2, (p.card_x, p.card_w));
    Place {
        card_x,
        card_w,
        ..p
    }
}

/// The pair, both panes, on their way from where they stood: [`glided_card`] and the page's
/// pane, which moves left only as far as Guide's pane needs.
pub fn glided_pair<A: Pressed>(ui: &mut Ui<'_, A>, p: Place) -> Place {
    let p = glided_card(ui, p);
    let (pane_x, pane_w) = glided_span(ui, 3, (p.pane_x, p.pane_w));
    Place {
        pane_x,
        pane_w,
        ..p
    }
}

/// What stands above the tile in the page's one column: the session pane, whole (Home), nothing
/// (the pages whose pane is a pane of the pair: Tools, Check, Settings, Wallets, Vaults), or the
/// keys a page acts on (Explore). Returns the height it takes, the gap under it counted.
fn one_column_above<A: Pressed>(
    m: &Panes,
    session: Option<&SessionPaneModel<'_, A>>,
    ui: &mut Ui<'_, A>,
    at: (f32, f32, f32),
) -> f32 {
    match &m.left {
        Left::Session(Mode::Keys) => supporting_above(m, session, ui, at),
        // The session pane of every page but Home is a pane of the pair (F350 point 2): on one
        // column the page is its own content alone, as on a compact window, and never under
        // the whole session, which would push a list or a card out of reach (Settings' cards,
        // the vault list's rows).
        // Files' pane stands under its tab on one column: the menu page template draws that
        // column itself and never comes here with one.
        Left::Session(
            Mode::Page | Mode::Tools | Mode::Check | Mode::Wallets | Mode::Vaults | Mode::Files,
        ) => 0.0,
        Left::Session(_) => session.map_or(0.0, |left| session_pane::draw(left, ui, at)),
    }
}

/// The session pane in a supporting role (the keys a page acts on) over the page's one column, in
/// the pane's own mode and no taller than its rows: only where the pane offers a choice among
/// them, and so never for a page whose pane stands in another mode. Returns the height it takes
/// with the gap under it, `0.0` for none.
pub fn supporting_above<A: Pressed>(
    m: &Panes,
    session: Option<&SessionPaneModel<'_, A>>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let Some(left) =
        session.filter(|s| matches!(m.left, Left::Session(Mode::Keys)) && s.offers_choice())
    else {
        return 0.0;
    };
    let h = session_pane::page_content_h(left, ui, w);
    session_pane::draw_page(left, ui, (x, y, w, h));
    h + SPACER
}

/// How long a change of a flow's step takes to fade through (`docs/FLOW-CONTAINER.md` §3):
/// Material's medium 2. Not yet timed on the Pi.
pub const STEP_MS: u64 = MOTION_MEDIUM2;

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::Shown;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, frame};

    const ROOMS: [f32; 6] = [872.0, 1366.0, 1600.0, 1920.0, 2560.0, 3840.0];

    fn session<'s>() -> SessionPaneModel<'s, P> {
        SessionPaneModel::empty(
            Shown::plain("This session"),
            Shown::plain("Nothing loaded"),
            false,
        )
    }

    fn panes(tile: Tile, narrow: Narrow) -> Panes {
        Panes {
            left: Left::Session(Mode::Page),
            tile,
            narrow,
            tile_scroll: Anchor {
                scope: "panes.test",
                n: 0,
            },
        }
    }

    /// Invariant: The pane stands at the left of the card with the gap between, inside the room's margins, in every room that holds the pair, and a room too small for it has none.
    /// Regression: The session card drawn over the tile, or past the window's edge.
    /// Owner: kit
    #[test]
    fn the_pair_stands_pane_then_card_inside_the_room() {
        for room in ROOMS {
            let p = pair(room).unwrap();
            assert!(p.pane_x + p.pane_w + p.gap <= p.card_x + 0.01, "{room}");
            assert!(p.pane_x > 0.0, "{room}");
            assert!(p.card_x + p.card_w < room, "{room}");
        }
        assert!(pair(800.0).is_none());
    }

    /// Invariant: In a room where the card can end left of Guide's room at its least or more, a flow's left pane stays where it stands without Guide's pane and only the card narrows; in a narrower room the pair moves left and still ends before the room.
    /// Regression: The whole pair sliding left to make room for Guide where only the card needed to narrow.
    /// Owner: kit
    #[test]
    fn the_pane_stays_and_the_card_narrows_beside_guide() {
        for room in [1680.0, 1920.0, 2300.0] {
            let still = pair_by(room, false).unwrap();
            let beside = pair_by(room, true).unwrap();
            assert_eq!(beside.pane_x, still.pane_x, "{room}");
            assert!(beside.card_w <= still.card_w, "{room}");
            assert!(
                beside.card_x + beside.card_w <= room - guide_room() + 0.01,
                "{room}"
            );
        }
        let tight = pair_by(1300.0, true).unwrap();
        assert!(tight.card_x + tight.card_w <= 1300.0 - guide_room() + 0.01);
    }

    /// Invariant: The menu pane's right edge moves left over the time Guide's pane slides in, 600 ms: part way at 300 ms, where a step's 300 ms would be over, and at its place at 600.
    /// Regression: The edge glided over a step's time while the pane slid in over a page's, so the pane came in over a menu pane that had already moved (or the two never kept together).
    /// Owner: kit
    #[test]
    fn the_menu_panes_edge_keeps_the_time_of_guides_slide() {
        use faraday_atoms::motion::{MotionStore, SLIDE_MS};
        use faraday_atoms::ui::testing::frame_in;
        let room = 1500.0;
        let (alone, beside) = (
            fixed(room, false, false).expect("the pair"),
            fixed(room, false, true).expect("the pair beside Guide"),
        );
        assert!(beside.card_w < alone.card_w);
        let mut store = MotionStore::new();
        let mut card_w = |guide: bool, now: u64| {
            let mut c = canvas(96);
            let mut w = 0.0;
            frame_in(&mut c, &at_rest(None), (&mut store, now), |ui| {
                w = glided_card(ui, if guide { beside } else { alone }).card_w;
            });
            w
        };
        let near = |a: f32, b: f32| (a - b).abs() < 2.0;
        assert!(near(card_w(false, 1_000), alone.card_w));
        assert!(near(card_w(true, 2_000), alone.card_w), "at the change");
        let mid = card_w(true, 2_300);
        assert!(
            mid < alone.card_w - 2.0 && mid > beside.card_w + 2.0,
            "part way at 300 ms: {mid}"
        );
        assert!(
            near(card_w(true, 2_000 + SLIDE_MS), beside.card_w),
            "at 600 ms"
        );
    }

    /// Invariant: Beside Guide's pane the pair ends where the pane's room begins, and a room that cannot hold both has no guide.
    /// Regression: A flow's card drawn under Guide's pane at the right edge.
    /// Owner: kit
    #[test]
    fn the_pair_beside_guide_ends_before_its_room() {
        for room in ROOMS {
            if !holds_guide(room, false) {
                continue;
            }
            let p = pair_by(room, true).unwrap();
            assert!(p.card_x + p.card_w <= room - guide_room() + 0.01, "{room}");
            assert!(p.pane_x >= 0.0);
        }
        assert!(!holds_guide(900.0, false));
    }

    /// Invariant: In a wide room the pair is centred and holds the same widest sizes however wide the room; in a narrow one the card keeps its least before the pane narrows.
    /// Regression: A pair that stretches with the window, or a pane squeezed while the card has room to give.
    /// Owner: kit
    #[test]
    fn a_wide_room_centres_the_pair_and_a_narrow_one_narrows_the_pane_last() {
        let (a, b) = (pair(2560.0).unwrap(), pair(3840.0).unwrap());
        assert_eq!((a.card_w, a.pane_w), (b.card_w, b.pane_w));
        for p in [a, b] {
            let room = if p == a { 2560.0 } else { 3840.0 };
            assert!(((room - (p.card_x + p.card_w)) - p.pane_x).abs() < 0.01);
        }
        let narrow = pair(872.0).unwrap();
        let wide = pair(1366.0).unwrap();
        assert!(narrow.card_w < wide.card_w);
        assert!(narrow.pane_w <= wide.pane_w);
        assert!(narrow.pane_w >= wide.pane_w * 0.5);
    }

    /// Invariant: A room too narrow for the pair gives the card its column with the pane at its right, inside the room, where the page asks for it; a page that asks for one column gets none.
    /// Regression: A flow's side list lost on a narrow window.
    /// Owner: kit
    #[test]
    fn a_narrow_room_puts_the_pane_at_the_right_of_the_card_when_asked() {
        let room = 800.0;
        let at_right = panes(Tile::Card, Narrow::PaneAtRight);
        let p = at_right.place(room, false).unwrap();
        assert!(p.card_x + p.card_w + p.gap <= p.pane_x + 0.01);
        assert!(p.pane_x + p.pane_w <= room);
        assert!(
            panes(Tile::Card, Narrow::OneColumn)
                .place(room, false)
                .is_none()
        );
    }

    /// Invariant: A pair's two sides end level at the longer of them, never past the room.
    /// Regression: A pair whose two cards end at different heights, or a card ending off the window's foot.
    /// Owner: kit
    #[test]
    fn the_pair_ends_level() {
        assert_eq!(level(300.0, 500.0, 900.0), 500.0);
        assert_eq!(level(300.0, 500.0, 400.0), 400.0);
    }

    /// Invariant: A tile's foot stands right under what the tile lists where the tile fits, and where the tile scrolls it stays at the tile's foot, under the scrolled list, so its presses are always in reach.
    /// Regression: The ways' row of Wallets start scrolled away with the wallets, or drawn over the last of them.
    /// Owner: kit
    #[test]
    fn a_tiles_foot_follows_the_list_or_stays_at_the_tiles_foot() {
        let scroll = Anchor {
            scope: "panes.test",
            n: 0,
        };
        for list in [100.0_f32, 2000.0] {
            let mut c = canvas(160);
            let out = frame(&mut c, &at_rest(None), |ui| {
                let m = panes(Tile::Card, Narrow::OneColumn);
                let pane = session();
                let foot = |ui: &mut Ui<'_, P>, (x, y, w): (f32, f32, f32)| {
                    ui.press_box(x, y, w, 40.0, P(2));
                    40.0
                };
                let mut parts = Parts::none();
                parts.session = Some(&pane);
                parts.scroll = Some(scroll);
                parts.foot = Some(&foot);
                draw_with(&m, ui, (0.0, 1366.0), 8.0, parts, |ui, (x, y, w)| {
                    ui.press_box(x, y, w, 40.0, P(1));
                    list
                });
            });
            let at = |p: u8| out.hits.iter().find(|h| h.press == P(p)).map(|h| h.rect);
            let (Some(tile), Some(foot)) = (at(1), at(2)) else {
                panic!("the tile and its foot take their presses ({list})");
            };
            let region = out.regions.iter().find(|r| r.id == scroll);
            match region {
                None => assert_eq!(foot.y - tile.y, 100, "the foot follows the list"),
                Some(r) => assert_eq!(foot.y, r.view.y + r.view.h, "the foot stays under the list"),
            }
            assert_eq!(region.is_some(), list > 1000.0);
        }
    }
}
