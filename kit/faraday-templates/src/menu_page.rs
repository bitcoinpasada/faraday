//! The menu page template (09 §3.3, `docs/MENU-PAGE.md`): the width, inset, centring, the
//! search row of the small panel, the columns, gaps and foot of the pages a person picks a place
//! or a tool from. A page declares its sections; this draws the rest. The page's name and, on
//! the wide layout, its search are the screen template's (`FrameModel`).
//!
//! Built: tiles as section cards, a block across the page, cards of different heights, the box
//! of rows, the grid and its column split, the page's panes through the pane container (the tile
//! raised and padded), a typed search's results in place of the sections, Home's lead above the
//! search bar, the search bar's scroll with the page on a short window, the scroll, and a page of
//! cards as a list with one card opened alone on a compact window.

use faraday_atoms::hits::Shape;
use faraday_atoms::region::Region;
use faraday_atoms::{Anchor, FlowWay, Glyph, HeightsKey, Offered, Pressed, Shown, Ui};
use faraday_molecules::row::RowModel;
use faraday_organisms::content::{self, Block, Content};
use faraday_organisms::nav::{self, BackLink};
use faraday_organisms::row_details::RowDetailsModel;
use faraday_organisms::session_pane::{self, SessionPaneModel, SessionRow};
use faraday_tokens::dims::{
    BODY_L, BODY_M, CATALOG_TILE_MIN, CHEVRON, DISABLED_CONTAINER, DISABLED_CONTENT, GAP, GRID,
    HOME_BOX_KEYS, HOME_BOX_MIN_ROWS, HOME_RESULTS_ROWS, HOME_TILE_GLYPH, LABEL_S, LEAD_MAX,
    LIST_1, LIST_2, LIST_PAD, LIST_PAD_V, MARGIN_COMPACT, MARGIN_WIDE, MENU_CARD_COLUMNS, MENU_GAP,
    MENU_PAGE_W, MENU_ROW_DIVIDERS, MENU_ROW_ICON, MENU_TAG_GAP, MENU_TAG_H, MENU_TAG_PAD, PAD,
    PAGE_INSET, PANE_TOP_BAR, SEARCH_BAR_H, SHAPE_M, TILE_H, TITLE_S, shape_full,
};
use faraday_tokens::palette::Role;

use crate::panes::{OnPlaced, Panes, Parts, tile_surface};
use crate::screen::{BarSearch, page_room};

/// What a tile's icon does for the layout.
pub enum Mark {
    /// None: the text starts at the tile's edge (Tools, Check).
    None,
    /// An icon in a container before the text, centred on the row's height.
    Beside(Glyph),
    /// An icon in a container over the text, for a tile too narrow to have the text beside it.
    Above(Glyph),
}

/// What a tile shows: its icon, its name, the line under it, whether the line is a warning, its
/// small tags and what a press does.
pub struct Face<'s, A> {
    /// The icon of the tile and where it stands.
    pub mark: Mark,
    /// The tile's name, the first line of its text.
    pub name: Shown<'s>,
    /// The line of text.
    pub line: Shown<'s>,
    /// Whether warn.
    pub warn: bool,
    /// Small tags shown on the tile.
    pub tags: Vec<Shown<'s>>,
    /// Whether the press is offered, and how it shows.
    pub offered: Offered<A>,
}

/// What a section holds.
pub enum Body<'s, A> {
    /// Faces in the grid, drawn as one section card of rows.
    Tiles(Vec<Face<'s, A>>),
    /// Something drawn across the page's width.
    Block(Content<'s, A>),
    /// Cards of different heights (Settings): in one column, or two where two fit, each card
    /// under the one before it, divided where the columns come out closest in height.
    Cards(Vec<Content<'s, A>>),
    /// One tinted box of rows (the Pi's and the phone's Home): its heading, the lead, then the
    /// rows.
    Box(RowsBox<'s, A>),
}

/// The box of what is loaded: a heading, the lead card, the rows, then as many key rows as the
/// room holds.
pub struct RowsBox<'s, A> {
    /// The box's heading, shown over its rows.
    pub heading: Shown<'s>,
    /// The lead, if any.
    pub lead: Option<Content<'s, A>>,
    /// The session rows the box lists.
    pub rows: Vec<SessionRow<'s, A>>,
    /// Key rows, shown after the rows up to `HOME_BOX_KEYS` and as many as the room holds.
    pub keys: Vec<SessionRow<'s, A>>,
    /// The box takes the page's room under the fixed part and scrolls within itself (the rail's
    /// windows); otherwise the page scrolls as one.
    pub fit: bool,
    /// The box's own scroll.
    pub scroll: Anchor,
}

/// An optional label over one body.
pub struct Section<'s, A> {
    /// The text shown.
    pub label: Option<Shown<'s>>,
    /// The body text.
    pub body: Body<'s, A>,
}

/// What the tile of a pair lists where it differs from the one-column page: its own sections
/// and its foot, which stands at the foot of the list where the tile holds it and pinned at the
/// tile's foot where the tile scrolls (Wallets start: its wallets under "Wallets" and the four
/// neutral ways in, `docs/MENU-PAGE.md` §8).
pub struct PairTile<'s, A> {
    /// The tile's sections, in place of the page's on the wide layout.
    pub sections: Vec<Section<'s, A>>,
    /// The tile's foot.
    pub foot: Option<Section<'s, A>>,
}

/// A page of cards on a compact window (Settings): Material's list and detail one pane at a time
/// (`docs/MENU-PAGE.md` §7). The list names each card in a list item that opens it; an open card
/// stands alone on the page under its own scroll, the top app bar naming it, so the list keeps
/// where it was scrolled, and Back closes it to the list. From medium up the cards stand as §6 says and this is not drawn.
pub struct CardList<'s, A> {
    /// Each card's list item, in the cards' order.
    pub items: Vec<CardItem<'s, A>>,
    /// The card opened on a compact window, by its place among the cards.
    pub open: Option<usize>,
    /// The way back to the list while a card is open: the bar's, named after the page, and its
    /// press is Back's and Escape's.
    pub back: BackLink<'s, A>,
    /// The open cards' scrolls: the card at place `i` scrolls under this anchor with `i` added
    /// to its number, so each card opens where it was last left and the list keeps its own.
    pub scroll: Anchor,
}

/// One card's item in a compact page's list: its name, a value muted at its right where the card
/// has one to show from the list (Settings' Mode: the mode in use), and its press.
pub struct CardItem<'s, A> {
    /// The card's name: the item's headline.
    pub name: Shown<'s>,
    /// The value at the item's right, level with its name; empty for none.
    pub value: Shown<'s>,
    /// What opens the card.
    pub offered: Offered<A>,
}

/// The model: what a menu page declares of itself.
pub struct MenuPageModel<'s, A: Pressed> {
    /// The page's scroll, keyed in the motion store.
    scroll: Anchor,
    /// The search row the small panel's page draws; on the wide layout the bar holds it.
    row: Option<BarSearch<'s, A>>,
    /// The most columns the page takes.
    most_columns: usize,
    /// Columns the page holds whatever the minimum says (the Pi's panel Home: places two to a
    /// row).
    fixed_columns: Option<usize>,
    /// The search row stands still while the sections scroll under it.
    bar_still: bool,
    /// The page's panes, declared with it: drawn on the wide layout; the small panel draws the
    /// compact layout and none.
    panes: Panes,
    /// The session pane the frame filled in where the panes say `Left::Session`
    /// ([`MenuPageModel::fill_session`]): a page declares the pane and never holds one of its own.
    session: Option<SessionPaneModel<'s, A>>,
    sections: Vec<Section<'s, A>>,
    /// What stands above the search bar (Home's lead), across the page's width.
    above: Option<Content<'s, A>>,
    /// What a typed search shows in place of the sections.
    results: Option<Results<'s, A>>,
    /// The page has the one search: its ways (Home's three actions) beside the field, or none.
    /// The frame fills the field and the results in ([`MenuPageModel::fill_find`]).
    searching: Option<Option<nav::WaysModel<'s, A>>>,
    /// The open row's details, which stand in the tile's place beside or under This session.
    details: Option<RowDetailsModel<'s, A>>,
    /// Where the page stood, reported as `Laid::Placed`.
    on_placed: Option<OnPlaced<A>>,
    /// The page's own left pane where its [`Panes`] say `Left::Own`: drawn at `(x, y, w)`,
    /// returns its height.
    own: Option<OwnFn<'s, A>>,
    /// What the pair's tile lists in place of the sections, with its foot.
    tile: Option<PairTile<'s, A>>,
    /// A page of cards' list and open card on a compact window.
    card_list: Option<CardList<'s, A>>,
}

impl<'s, A: Pressed> MenuPageModel<'s, A> {
    /// A page of `sections`, at most `most_columns` wide, its scroll keyed by `scroll`, its
    /// `panes` declared (a page cannot be made without them); all else is declared with the
    /// `with_*` calls.
    pub fn new(
        scroll: Anchor,
        most_columns: usize,
        sections: Vec<Section<'s, A>>,
        panes: Panes,
    ) -> Self {
        MenuPageModel {
            scroll,
            row: None,
            most_columns,
            fixed_columns: None,
            bar_still: false,
            panes,
            session: None,
            sections,
            above: None,
            results: None,
            searching: None,
            details: None,
            on_placed: None,
            own: None,
            tile: None,
            card_list: None,
        }
    }

    /// The sections the page declares, as given.
    pub fn sections(&self) -> &[Section<'s, A>] {
        &self.sections
    }

    /// What the pair's tile lists in place of the sections, as given.
    pub fn tile(&self) -> Option<&PairTile<'s, A>> {
        self.tile.as_ref()
    }

    /// The search row the small panel's page draws (none: the page has no search).
    pub fn with_row(mut self, row: Option<BarSearch<'s, A>>) -> Self {
        self.row = row;
        self
    }

    /// The columns the page holds whatever the minimum says.
    pub fn with_fixed_columns(mut self, columns: usize) -> Self {
        self.fixed_columns = Some(columns);
        self
    }

    /// The search row stands still while the sections scroll under it.
    pub fn with_bar_still(mut self) -> Self {
        self.bar_still = true;
        self
    }

    /// What stands above the search bar (none: nothing does).
    pub fn with_above(mut self, above: Option<Content<'s, A>>) -> Self {
        self.above = above;
        self
    }

    /// What a typed search shows in place of the sections.
    pub fn with_results(mut self, results: Results<'s, A>) -> Self {
        self.results = Some(results);
        self
    }

    /// The page has the one search (the frame's words, typed in the bar's field): its row on the
    /// small panel and its results in the tile are filled in by the frame; `ways` are Home's first
    /// actions beside the field, none for any other page.
    pub fn with_search(mut self, ways: Option<nav::WaysModel<'s, A>>) -> Self {
        self.searching = Some(ways);
        self
    }

    /// The open row's details, which stand in the tile's place.
    pub fn with_details(mut self, details: RowDetailsModel<'s, A>) -> Self {
        self.details = Some(details);
        self
    }

    /// Reports where the page stood, as `Laid::Placed`.
    pub fn with_on_placed(mut self, on_placed: OnPlaced<A>) -> Self {
        self.on_placed = Some(on_placed);
        self
    }

    /// The frame's navigation holds the page side by side: a page stood so since Home was shown,
    /// so the tile stands beside the pane even where it would fit under This session's card
    /// (`docs/HUB-LAYOUT.md` §3, "Side by side holds until Home").
    pub fn stand_apart(&mut self) {
        self.panes.stacks = false;
    }

    /// The frame fills the session pane into the page it draws: what the session owner built, in
    /// this page's press, with the rows of the mode the page's panes declare kept for the pane
    /// beside it. Drawn where the page's panes say `Left::Session`; the page declares that and
    /// holds no model.
    pub fn fill_session(&mut self, pane: SessionPaneModel<'s, A>) {
        self.session = Some(match self.panes.left {
            crate::panes::Left::Session(mode) => pane.in_mode(mode),
            crate::panes::Left::Own => pane,
        });
    }

    /// The frame fills the one search into the page that declares it: the field of the small
    /// panel's row and, while words are typed, the results in the tile in place of the
    /// sections, in the page's press by `lift`. A page that declared no search takes none.
    pub fn fill_find<P: Pressed>(
        &mut self,
        find: &FindModel<'s, P>,
        lift: impl Fn(P) -> A + Copy + Send + Sync + 'static,
    ) {
        let Some(ways) = self.searching.take() else {
            return;
        };
        self.row = Some(find.bar_search(lift, ways));
        self.results = find.results(lift);
    }

    /// The frame fills the open row's details into the page, in the page's press by `lift`:
    /// they stand in the tile's place, beside This session or under it.
    pub fn fill_details<P>(&mut self, details: RowDetailsModel<'s, P>, lift: impl Fn(P) -> A) {
        self.details = Some(details.map(lift));
    }

    /// What the pair's tile lists on the wide layout in place of the sections, and its foot.
    pub fn with_tile(mut self, tile: PairTile<'s, A>) -> Self {
        self.tile = Some(tile);
        self
    }

    /// The page's own left pane where its [`Panes`] say `Left::Own`.
    pub fn with_own(mut self, own: OwnFn<'s, A>) -> Self {
        self.own = Some(own);
        self
    }

    /// A page of cards shows a list of them on a compact window, one opened alone.
    pub fn with_card_list(mut self, list: CardList<'s, A>) -> Self {
        self.card_list = Some(list);
        self
    }

    /// The list of cards where it is drawn: on a compact window, with no typed search's results
    /// in place of the sections.
    fn listed(&self, compact: bool) -> Option<&CardList<'s, A>> {
        self.card_list
            .as_ref()
            .filter(|_| compact && self.results.is_none())
    }
}

/// The page's fields are private: a page is built only through `new` and `with_*`, and `new`
/// takes its panes: a page without them does not build.
///
/// ```compile_fail,E0061
/// use faraday_templates::menu_page::MenuPageModel;
/// fn f() -> MenuPageModel<'static, faraday_atoms::ui::testing::P> {
///     MenuPageModel::new(
///         faraday_atoms::Anchor { scope: "x", n: 0 },
///         1,
///         Vec::new(),
///     )
/// }
/// ```
///
/// ```compile_fail,E0616
/// use faraday_templates::menu_page::MenuPageModel;
/// fn f(mut m: MenuPageModel<'_, faraday_atoms::ui::testing::P>) {
///     m.bar_still = true;
/// }
/// ```
///
/// ```compile_fail,E0609
/// use faraday_templates::menu_page::MenuPageModel;
/// fn f(m: MenuPageModel<'_, faraday_atoms::ui::testing::P>) {
///     let _ = m.glide;
/// }
/// ```
#[cfg(doctest)]
struct MenuPageModelIsBuiltThroughItsCalls;

/// A page's own pane as the model holds it: drawn through a shared reference, once a frame.
pub type OwnFn<'s, A> = &'s dyn Fn(&mut Ui<'_, A>, (f32, f32, f32)) -> f32;

/// A typed search's results: sections in the place of the page's own, placed as the page is, or
/// as `panes` where the page has none of its own.
pub struct Results<'s, A> {
    /// The sections shown in place of the page's own while a search is typed.
    pub sections: Vec<Section<'s, A>>,
    /// The panes the results stand in; none: the page's own, the tile holding the results.
    pub panes: Option<Panes>,
}

/// One thing the one search found: its name, what kind of thing it is, and its press.
pub struct Found<'s, P> {
    /// Its name.
    pub name: Shown<'s>,
    /// What kind of thing it is.
    pub kind: Shown<'s>,
    /// Its press.
    pub press: P,
}

/// The one search, as the frame holds it: the words, whether the typing goes to the field, what
/// the field presses, and what the words found in the order to list (tools, Settings' cards,
/// guide words). Generic over the press of the frame, lifted into each page's by the page.
pub struct FindModel<'s, P> {
    /// The words typed.
    pub typed: Shown<'s>,
    /// The field's hint while it is empty.
    pub hint: Shown<'s>,
    /// Whether the typing goes to the field.
    pub focused: bool,
    /// The field's caret and selection in the words, as the field's owner keeps them.
    pub edit: faraday_atoms::field::FieldEdit,
    /// The press that focuses the field.
    pub focus: P,
    /// The press that clears it, and its tooltip.
    pub clear: (P, Shown<'s>),
    /// How a key typed in the field becomes a press.
    pub keys: faraday_atoms::KeyFn<P>,
    /// What the words found, in the order to list.
    pub found: Vec<Found<'s, P>>,
    /// The line shown while the words found nothing.
    pub none: Shown<'s>,
}

impl<'s, P: Pressed> FindModel<'s, P> {
    /// The field with Home's first actions beside it, in the press `lift` gives: the bar's on the
    /// wide layout, the page's row on the small panel.
    pub fn bar_search<A: Pressed>(
        &self,
        lift: impl Fn(P) -> A + Copy + Send + Sync + 'static,
        ways: Option<nav::WaysModel<'s, A>>,
    ) -> BarSearch<'s, A> {
        BarSearch {
            field: nav::SearchBarModel {
                typed: self.typed.clone(),
                hint: self.hint.clone(),
                focused: self.focused,
                here: lift(self.focus.clone()),
                clear: (lift(self.clear.0.clone()), self.clear.1.clone()),
                raise: Some(nav::Raise::Level),
                keys: self.keys.lifted(lift),
                edit: Some(self.edit),
            },
            ways,
        }
    }

    /// What the words found as the tile's results, or none while nothing is typed.
    fn results<A: Pressed>(
        &self,
        lift: impl Fn(P) -> A + Copy + Send + Sync + 'static,
    ) -> Option<Results<'s, A>> {
        if self.typed.as_str().trim().is_empty() {
            return None;
        }
        let body = if self.found.is_empty() {
            Body::Block(Content(vec![content::Block::Heading(self.none.clone())]))
        } else {
            Body::Tiles(
                self.found
                    .iter()
                    .map(|f| Face {
                        mark: Mark::None,
                        name: f.name.clone(),
                        line: f.kind.clone(),
                        warn: false,
                        tags: Vec::new(),
                        offered: Offered::Yes(lift(f.press.clone())),
                    })
                    .collect(),
            )
        };
        Some(Results {
            sections: vec![Section { label: None, body }],
            panes: None,
        })
    }
}

/// Whether the page down to the search bar stays still while a search is typed, only the results
/// under it scrolling: where `above` and the bar leave `window` room for `HOME_RESULTS_ROWS` rows.
/// Where they do not, the whole page scrolls as one.
pub fn home_pinned(above: f32, window: f32) -> bool {
    above + SEARCH_BAR_H + HOME_RESULTS_ROWS * TILE_H <= window
}

/// Where a page starts and how wide it is in an area `cw` wide from `x0`.
pub fn page_span(compact: bool, x0: f32, cw: f32) -> (f32, f32) {
    if compact {
        (x0 + MARGIN_COMPACT, cw - 2.0 * MARGIN_COMPACT)
    } else {
        let w = (cw - 2.0 * PAGE_INSET).min(MENU_PAGE_W);
        (x0 + (cw - w) / 2.0, w)
    }
}

/// The grid tiles stand in: as many columns as `CATALOG_TILE_MIN` leaves room for, at least one.
pub struct Grid {
    per: usize,
    tile_w: f32,
}

/// The grid for a page `width` wide, at most `most` columns.
pub fn grid(width: f32, most: usize) -> Grid {
    let fit = ((width + MENU_GAP) / (CATALOG_TILE_MIN + MENU_GAP)) as usize;
    let per = fit.clamp(1, most.max(1));
    Grid {
        per,
        tile_w: (width - (per as f32 - 1.0) * MENU_GAP) / per as f32,
    }
}

impl Grid {
    /// Tiles to a row.
    pub fn columns(&self) -> usize {
        self.per
    }

    /// A tile's width.
    pub fn tile_w(&self) -> f32 {
        self.tile_w
    }
}

fn section_label<A: Pressed>(ui: &mut Ui<'_, A>, x: f32, y: f32, label: &Shown<'_>) {
    ui.showing(label, |ui| {
        ui.text_as(x, y, TITLE_S, Role::OnSurfaceVariant, label.as_str());
    });
}

/// The room a row's text has in a card `w` wide.
fn row_room<A: Pressed>(ui: &Ui<'_, A>, face: &Face<'_, A>, w: f32) -> f32 {
    let lead = match face.mark {
        Mark::None => 0.0,
        Mark::Beside(_) | Mark::Above(_) => MENU_ROW_ICON + LIST_PAD,
    };
    w - 2.0 * LIST_PAD - lead - CHEVRON - LIST_PAD - tags_w(ui, face)
}

/// The width a row's tags take before its chevron, with the gap that keeps its name and line
/// clear of them: nothing for a row without tags.
fn tags_w<A: Pressed>(ui: &Ui<'_, A>, face: &Face<'_, A>) -> f32 {
    if face.tags.is_empty() {
        return 0.0;
    }
    face.tags
        .iter()
        .map(|tag| ui.measure_as(LABEL_S.mono(), tag.as_str()) + MENU_TAG_PAD + MENU_TAG_GAP)
        .sum::<f32>()
        + GRID
}

/// A row's height in a card `w` wide: Material's two-line list item, taller where its name or
/// line wraps.
fn row_height<A: Pressed>(ui: &Ui<'_, A>, face: &Face<'_, A>, w: f32) -> f32 {
    let room = row_room(ui, face, w);
    let name = ui.wrap_height_as(BODY_L, face.name.as_str(), room);
    if face.line.as_str().is_empty() {
        return (name + 2.0 * LIST_PAD_V).max(LIST_1);
    }
    let line = ui.wrap_height_as(BODY_M, face.line.as_str(), room);
    (name + line + 2.0 * LIST_PAD_V).max(LIST_2)
}

/// A card's top: the heading's line and the space under it, or the corner radius where it has no
/// heading.
fn card_head<A: Pressed>(ui: &Ui<'_, A>, label: Option<&Shown<'_>>) -> f32 {
    label.map_or(SHAPE_M, |_| LIST_PAD + ui.line_as(TITLE_S) + GRID)
}

fn faces<'a, 's, A>(s: &'a Section<'s, A>) -> &'a [Face<'s, A>] {
    match &s.body {
        Body::Tiles(f) => f,
        _ => &[],
    }
}

/// The height of the card of `s` `w` wide.
fn card_height<A: Pressed>(ui: &Ui<'_, A>, s: &Section<'_, A>, w: f32) -> f32 {
    card_head(ui, s.label.as_ref())
        + faces(s).iter().map(|f| row_height(ui, f, w)).sum::<f32>()
        + SHAPE_M
}

/// The card of `s` at `(x, y)`, `w` wide, `h` tall: the heading, then rows with an icon where
/// the face has one, the name, the line under it and a chevron, a state layer across each row,
/// and a 1 dp outline-variant line at the edge.
fn draw_card<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w, h): (f32, f32, f32, f32),
    s: &Section<'_, A>,
) {
    if !ui.shows(y, h) {
        return;
    }
    ui.fill(x, y, w, h, SHAPE_M, Role::SurfaceContainer);
    if let Some(label) = &s.label {
        section_label(ui, x + LIST_PAD, y + LIST_PAD, label);
    }
    let mut ry = y + card_head(ui, s.label.as_ref());
    for (n, face) in faces(s).iter().enumerate() {
        let rh = row_height(ui, face, w);
        if n > 0 && MENU_ROW_DIVIDERS {
            ui.fill(
                x + LIST_PAD,
                ry,
                w - 2.0 * LIST_PAD,
                1.0,
                0.0,
                Role::OutlineVariant,
            );
        }
        draw_row(ui, (x, ry, w, rh), face);
        ry += rh;
    }
    // The outline is drawn last, so a row's state layer that reaches the card's edge does not
    // cover it.
    ui.stroke(x, y, w, h, SHAPE_M, Role::OutlineVariant);
}

/// One row at `(x, y)`, `w` wide, `h` tall.
fn draw_row<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w, h): (f32, f32, f32, f32),
    face: &Face<'_, A>,
) {
    ui.offered(&face.offered, |ui, press, dimmed| {
        if let Some(action) = press {
            ui.press(Shape::new(x, y, w, h, 0.0), Role::OnSurface.paint(), action);
        }
        let ink = if dimmed {
            Role::OnSurface.at(DISABLED_CONTENT)
        } else {
            Role::OnSurface.paint()
        };
        let mut tx = x + LIST_PAD;
        if let Mark::Beside(glyph) | Mark::Above(glyph) = face.mark {
            let (bg, fg) = if dimmed {
                (
                    Role::OnSurface.at(DISABLED_CONTAINER),
                    Role::OnSurface.at(DISABLED_CONTENT),
                )
            } else {
                (
                    Role::SecondaryContainer.paint(),
                    Role::OnSecondaryContainer.paint(),
                )
            };
            let iy = y + (h - MENU_ROW_ICON) / 2.0;
            ui.fill(tx, iy, MENU_ROW_ICON, MENU_ROW_ICON, SHAPE_M, bg);
            ui.icon(tx, iy, MENU_ROW_ICON, glyph, HOME_TILE_GLYPH, fg);
            tx += MENU_ROW_ICON + LIST_PAD;
        }
        let room = row_room(ui, face, w);
        let (name, line) = (face.name.as_str(), face.line.as_str());
        let name_h = ui.wrap_height_as(BODY_L, name, room);
        let line_h = if line.is_empty() {
            0.0
        } else {
            ui.wrap_height_as(BODY_M, line, room)
        };
        let top = y + (h - name_h - line_h) / 2.0;
        ui.wrap_as((tx, top, room), BODY_L, ink, name);
        let muted = if face.warn {
            Role::Warning
        } else {
            Role::OnSurfaceVariant
        };
        ui.showing(&face.line, |ui| {
            ui.wrap_as((tx, top + name_h, room), BODY_M, muted, line);
        });
        let mut gx = x + w - LIST_PAD - CHEVRON - GRID;
        for tag in face.tags.iter().rev() {
            let gw = ui.measure_as(LABEL_S.mono(), tag.as_str()) + MENU_TAG_PAD;
            let ty = y + (h - MENU_TAG_H) / 2.0;
            gx -= gw;
            if gx < tx {
                break;
            }
            ui.fill(
                gx,
                ty,
                gw,
                MENU_TAG_H,
                shape_full(MENU_TAG_H),
                Role::SurfaceContainerHighest,
            );
            ui.text_mid_as(
                (gx + MENU_TAG_PAD / 2.0, ty, MENU_TAG_H),
                LABEL_S.mono(),
                Role::OnSurfaceVariant,
                tag.as_str(),
            );
            gx -= MENU_TAG_GAP;
        }
        ui.row_chevron(x + w - LIST_PAD, y, h, Role::OnSurfaceVariant);
    });
}

/// The indices the second and later columns start at, so that `columns` columns (one, two or
/// three) of consecutive cards of `heights` with `MENU_GAP` between come out the shortest, then
/// closest in height.
fn column_starts(heights: &[f32], columns: usize) -> Vec<usize> {
    let n = heights.len();
    let col = |a: usize, b: usize| {
        heights[a..b].iter().sum::<f32>() + MENU_GAP * (b - a).saturating_sub(1) as f32
    };
    let score = |cuts: &[usize]| {
        let mut at = 0;
        let (mut tall, mut squares) = (0.0_f32, 0.0_f32);
        for &end in cuts.iter().chain(std::iter::once(&n)) {
            let h = col(at, end);
            tall = tall.max(h);
            squares += h * h;
            at = end;
        }
        (tall, squares)
    };
    let mut best: Option<((f32, f32), Vec<usize>)> = None;
    let mut consider = |cuts: Vec<usize>| {
        let s = score(&cuts);
        if best.as_ref().is_none_or(|(b, _)| s < *b) {
            best = Some((s, cuts));
        }
    };
    match columns {
        0 | 1 => {}
        2 => (1..n).for_each(|i| consider(vec![i])),
        _ => {
            for i in 1..n {
                for j in i + 1..n {
                    consider(vec![i, j]);
                }
            }
        }
    }
    best.map_or_else(Vec::new, |(_, cuts)| cuts)
}

/// The run of sections of tiles from `at`, `width` wide, as flat section cards: two or three to
/// a row where the width holds two `CATALOG_TILE_MIN`, one under it and where the page holds one
/// column; each as tall as its own list, divided into columns where their heights come out
/// closest. Returns the height of the tallest column.
fn section_cards<A: Pressed>(
    m: &MenuPageModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, width): (f32, f32, f32),
    run: &[Section<'_, A>],
) -> f32 {
    let fit = m
        .fixed_columns
        .unwrap_or_else(|| grid(width, m.most_columns).columns());
    let columns = if m.fixed_columns.is_some() {
        1
    } else {
        fit.clamp(1, MENU_CARD_COLUMNS).min(run.len())
    };
    let col_w = (width - (columns as f32 - 1.0) * MENU_GAP) / columns as f32;
    let heights: Vec<f32> = run.iter().map(|s| card_height(ui, s, col_w)).collect();
    let starts = column_starts(&heights, columns);
    let mut used = vec![0.0_f32; columns];
    for (i, s) in run.iter().enumerate() {
        let c = starts.iter().filter(|&&k| i >= k).count();
        let gap = if used[c] > 0.0 { MENU_GAP } else { 0.0 };
        let cx = x + c as f32 * (col_w + MENU_GAP);
        draw_card(ui, (cx, y + used[c] + gap, col_w, heights[i]), s);
        used[c] += gap + heights[i];
    }
    used.into_iter().fold(0.0, f32::max)
}

/// The index the second column starts at so the two columns, cards of `heights` with `MENU_GAP`
/// between, come out closest in height (the shorter taller column on a tie), at least one card in
/// each.
fn balanced_split(heights: &[f32]) -> usize {
    let column = |h: &[f32]| h.iter().sum::<f32>() + MENU_GAP * h.len().saturating_sub(1) as f32;
    let mut best = (f32::MAX, f32::MAX, heights.len());
    for k in 1..heights.len() {
        let (a, b) = (column(&heights[..k]), column(&heights[k..]));
        let score = ((a - b).abs(), a.max(b));
        if score < (best.0, best.1) {
            best = (score.0, score.1, k);
        }
    }
    best.2
}

/// What the kept card heights depend on: the width, the text size, the scale and the cards'
/// count. A card's content changing does not change it; the height drawn does (`draw_cards`).
fn cards_key<A: Pressed>(ui: &Ui<'_, A>, width: f32, columns: usize, n: usize) -> HeightsKey {
    [
        width.to_bits(),
        ui.line_as(BODY_M).to_bits(),
        ui.f.to_bits(),
        (n as u32) << 8 | columns as u32,
    ]
}

/// `cards` from `(x, y)`, `width` wide, in `columns` columns (one or two) with `MENU_GAP` between
/// cards and between the columns; on two, divided where the columns' heights come out closest.
/// Each card stands on a filled `SurfaceContainer`, outlined, its content `LIST_PAD` inside. The
/// cards' heights are kept in the motion store under `id` and read here (`docs/SPEED.md` §3.3):
/// measured only where none is kept under the same width, text size and scale, and kept again
/// as drawn, so a card whose content changed is divided afresh by the next frame. Returns the
/// height of the taller column.
fn draw_cards<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, width): (f32, f32, f32),
    cards: &[Content<'_, A>],
    (columns, id): (usize, Anchor),
) -> f32 {
    let col_w = (width - (columns as f32 - 1.0) * MENU_GAP) / columns as f32;
    let inner = col_w - 2.0 * LIST_PAD;
    let key = cards_key(ui, width, columns, cards.len());
    let heights: Vec<f32> = match ui.kept_heights(id, key) {
        Some(h) if h.len() == cards.len() => h.to_vec(),
        _ => cards
            .iter()
            .map(|c| content::height(c, ui, inner) + 2.0 * LIST_PAD)
            .collect(),
    };
    let second = if columns > 1 {
        balanced_split(&heights)
    } else {
        cards.len()
    };
    let mut used = [0.0_f32; 2];
    let mut drawn = Vec::with_capacity(cards.len());
    for (i, card) in cards.iter().enumerate() {
        let c = usize::from(columns > 1 && i >= second);
        let gap = if used[c] > 0.0 { MENU_GAP } else { 0.0 };
        let (cx, cy) = (x + c as f32 * (col_w + MENU_GAP), y + used[c] + gap);
        ui.fill(cx, cy, col_w, heights[i], SHAPE_M, Role::SurfaceContainer);
        let h = content::draw(card, ui, (cx + LIST_PAD, cy + LIST_PAD, inner)) + 2.0 * LIST_PAD;
        ui.stroke(cx, cy, col_w, heights[i], SHAPE_M, Role::OutlineVariant);
        drawn.push(h);
        used[c] += gap + heights[i];
    }
    ui.keep_heights_drawn(id, key, &drawn);
    used[0].max(used[1])
}

/// The scroll of the card at place `i` opened from the list.
fn card_scroll<A>(list: &CardList<'_, A>, i: usize) -> Anchor {
    Anchor {
        n: list.scroll.n + i as u32,
        ..list.scroll
    }
}

/// A page of cards' list on a compact window: each card's name in a one-line list item with a
/// chevron, which opens it, and its value muted at its right where it has one. Returns its
/// height.
fn card_list<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, width): (f32, f32, f32),
    list: &CardList<'_, A>,
) -> f32 {
    let rows = list
        .items
        .iter()
        .map(|item| RowModel {
            headline: item.name.clone(),
            supporting: Shown::plain(""),
            trailing: (!item.value.as_str().is_empty())
                .then(|| (item.value.clone(), Role::OnSurfaceVariant.paint())),
            offered: item.offered.clone(),
            chosen: false,
            whole: false,
            chevron: true,
        })
        .collect();
    content::draw(&Content(vec![Block::Rows(rows)]), ui, (x, y, width))
}

/// How many of `keys` key rows (two lines each) the box shows: up to `cap`, and only as many as
/// `avail` holds besides the other rows' `rest_h`.
fn keys_fitting(avail: f32, rest_h: f32, keys: usize, cap: usize) -> usize {
    let room = ((avail - rest_h) / LIST_2).floor().max(0.0) as usize;
    keys.min(cap).min(room)
}

/// The surface of a box of what is loaded: a tinted, outlined, rounded container.
fn loaded_surface<A: Pressed>(ui: &mut Ui<'_, A>, (x, y, w, h): (f32, f32, f32, f32)) {
    ui.fill(x, y, w, h, SHAPE_M, Role::SurfaceContainerLow);
    ui.stroke(x, y, w, h, SHAPE_M, Role::OutlineVariant);
}

/// The box of rows from `(bx, y)`, `bw` wide: its heading, the lead, then the rows and as many
/// key rows as the room holds, scrolling within itself where it holds fewer than two rows' worth.
/// `window` is the page's height where the box takes the room under the fixed part. Returns the
/// height it takes.
fn draw_box<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (bx, y, bw): (f32, f32, f32),
    b: &RowsBox<'_, A>,
    window: Option<f32>,
) -> f32 {
    section_label(ui, bx, y, &b.heading);
    let head = ui.line_as(TITLE_S) + GRID;
    let by = y + head;
    let lead_h = b
        .lead
        .as_ref()
        .map_or(0.0, |l| content::draw(l, ui, (bx, by, bw)) + GRID);
    let (by, head) = (by + lead_h, head + lead_h);
    let rest_h = session_pane::rows_h(ui, bw, &b.rows);
    // Without a window height the page scrolls as a whole: up to the most keys. With one, the
    // box's room runs to a margin above the foot.
    let avail = window
        .filter(|_| b.fit)
        .map_or(f32::INFINITY, |h| (h - by - MARGIN_WIDE).floor());
    let n = keys_fitting(avail, rest_h, b.keys.len(), HOME_BOX_KEYS);
    let all_h = rest_h + n as f32 * LIST_2;
    let rows: Vec<&SessionRow<'_, A>> = b.rows.iter().chain(b.keys.iter().take(n)).collect();
    if all_h <= avail || avail < HOME_BOX_MIN_ROWS * LIST_2 {
        let h = session_pane::rows_h(ui, bw, rows.iter().copied());
        loaded_surface(ui, (bx, by, bw, h));
        session_pane::list_rows(ui, (bx, by), bw, rows.iter().copied());
        return head + h;
    }
    // Scrolls within itself: the surface stays, the rows move.
    loaded_surface(ui, (bx, by, bw, avail));
    let clip = ui.rect(bx, by, bw, avail);
    let mark = ui.presses_mark();
    let open = ui.region_open(Region::new(b.scroll, clip).moves());
    session_pane::list_rows(ui, (bx, by), bw, rows.iter().copied());
    ui.clip_presses_since(mark, clip);
    ui.region_close(open, (all_h - avail).max(0.0));
    head + avail
}

/// The sections `all` from `at`, `width` wide, one after the other. A run of sections of tiles is
/// a set of section cards. `window` is the page's height where the page stands on its own.
/// Returns their height.
fn sections<A: Pressed>(
    m: &MenuPageModel<'_, A>,
    all: &[Section<'_, A>],
    ui: &mut Ui<'_, A>,
    (x, y): (f32, f32),
    width: f32,
    window: Option<f32>,
) -> f32 {
    let (mut used, mut i) = (0.0, 0);
    while i < all.len() {
        if i > 0 {
            used += MENU_GAP;
        }
        if let Body::Tiles(_) = all[i].body {
            let run = all[i..]
                .iter()
                .take_while(|s| matches!(s.body, Body::Tiles(_)))
                .count();
            used += section_cards(m, ui, (x, y + used, width), &all[i..i + run]);
            i += run;
            continue;
        }
        if let Some(label) = &all[i].label {
            section_label(ui, x, y + used, label);
            used += ui.line_as(TITLE_S) + GRID;
        }
        match &all[i].body {
            Body::Tiles(_) => {}
            Body::Block(content) => used += content::draw(content, ui, (x, y + used, width)),
            Body::Cards(cards) => match m.listed(ui.compact) {
                Some(list) => {
                    used += match list.open.filter(|&i| i < cards.len()) {
                        Some(i) => draw_cards(
                            ui,
                            (x, y + used, width),
                            &cards[i..=i],
                            (1, card_scroll(list, i)),
                        ),
                        None => card_list(ui, (x, y + used, width), list),
                    };
                }
                None => {
                    let columns = grid(width, m.most_columns).columns().clamp(1, 2);
                    used += draw_cards(ui, (x, y + used, width), cards, (columns, m.scroll));
                }
            },
            Body::Box(b) => used += draw_box(ui, (x, y + used, width), b, window),
        }
        i += 1;
    }
    used
}

/// The small panel's search row at `y`: the field, with Home's first actions beside it where
/// the page has them. Returns the height it takes, the gap under it counted.
fn search_row<A: Pressed>(
    row: &BarSearch<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, width): (f32, f32, f32),
) -> f32 {
    nav::draw_group(
        &row.field,
        row.ways.as_ref(),
        ui,
        ((x, x + width), x + width / 2.0),
        (y, LEAD_MAX),
    );
    SEARCH_BAR_H + GAP
}

/// Draws a page of plain content in the room the screen template left it, as one body that
/// scrolls under the top bar by the wheel and by Tab when it is taller than the room.
pub fn draw_content<A: Pressed>(body: &Content<'_, A>, ui: &mut Ui<'_, A>, scroll: Anchor) {
    let (cw, h) = page_room(ui);
    let (x, width) = page_span(ui.compact, 0.0, cw);
    let clip = ui.rect(0.0, 0.0, cw, h);
    let open = ui.region_open(Region::new(scroll, clip).moves());
    let used = content::draw(body, ui, (x, 0.0, width));
    ui.region_close(open, used + MARGIN_WIDE - h);
}

/// A search view open over a page of content (04 §12.6.5, V29): on a compact window it is
/// Material's search view, which Back and Escape put away before the page is left, so its `close`
/// is recorded as the frame's way out; on a wide one the search is a bar in the page and Back is
/// the page's. A sheet drawn over the page records its own close after this one.
pub fn search_view<A: Pressed>(ui: &mut Ui<'_, A>, close: Option<A>) {
    if let Some(press) = close.filter(|_| ui.compact) {
        ui.close(faraday_atoms::Close::Press(press));
    }
}

/// Draws the page in the room the screen template left it: Home's lead and the search row of the
/// small panel (standing still above the sections where the page says so or the window has room
/// for about three rows under it, else scrolling with them), then the sections or a typed
/// search's results, scrolling; on the wide layout the page's panes through the pane container,
/// the tile raised and padded.
pub fn draw<A: Pressed>(m: &MenuPageModel<'_, A>, ui: &mut Ui<'_, A>) {
    let (cw, h) = page_room(ui);
    let compact = ui.compact;
    let (x, width) = page_span(compact, 0.0, cw);
    // A card opened from the list stands alone: no search row over it, its own scroll, and Back
    // closes it before the page is left (`docs/MENU-PAGE.md` §7).
    let opened = m.listed(compact).filter(|l| l.open.is_some());
    if let Some(list) = opened {
        let back = &list.back;
        ui.close(faraday_atoms::Close::Press(back.press.clone()));
        // The top app bar names the open card, its way back the list's page.
        ui.flow_way(FlowWay {
            title: list
                .open
                .and_then(|i| list.items.get(i))
                .map(|item| item.name.kept()),
            before: Some((back.name.kept(), back.phrase.kept())),
            back: Some(back.press.clone()),
            cancel: None,
            again: None,
        });
    }
    let scroll = opened.map_or(m.scroll, |l| card_scroll(l, l.open.unwrap_or(0)));
    let row = m.row.as_ref().filter(|_| compact && opened.is_none());
    let panes = m
        .results
        .as_ref()
        .and_then(|r| r.panes.as_ref())
        .unwrap_or(&m.panes);
    let panes = (!compact).then_some(panes);
    let all: &[Section<'_, A>] = m.results.as_ref().map_or(&m.sections, |r| &r.sections);
    // The pair's tile lists its own sections and foot where the page gives them, a search's
    // results aside.
    let (tile_all, foot) = match (&m.results, &m.tile) {
        (None, Some(t)) => (&t.sections[..], t.foot.as_ref()),
        _ => (all, None),
    };
    let above_h = match (&m.above, panes) {
        (Some(a), None) => content::height(a, ui, width),
        _ => 0.0,
    };
    let mut y = if row.is_some_and(|r| r.ways.is_some()) {
        0.0
    } else {
        PANE_TOP_BAR
    };
    let pinned = row.is_some() && (m.bar_still || home_pinned(PANE_TOP_BAR + above_h, h));
    let mut top = 0.0;
    let lead = |ui: &mut Ui<'_, A>, y: f32| {
        m.above
            .as_ref()
            .filter(|_| panes.is_none())
            .map_or(0.0, |a| content::draw(a, ui, (x, y, width)))
    };
    if let (true, Some(row)) = (pinned, row) {
        y += lead(ui, y);
        y += search_row(row, ui, (x, y, width));
        top = y;
    }
    let clip = ui.rect(0.0, top, cw, (h - top).max(0.0));
    let open = ui.region_open(Region::new(scroll, clip).moves());
    if let (false, Some(row)) = (pinned, row) {
        y += lead(ui, y);
        y += search_row(row, ui, (x, y, width));
    } else if !pinned {
        y += lead(ui, y);
    }
    y += match panes {
        Some(panes) => {
            // With a foot the container draws the surface round both, and the foot pads below.
            let under = if foot.is_some() { PAD } else { 2.0 * PAD };
            let tile = |ui: &mut Ui<'_, A>, (tx, ty, tw): (f32, f32, f32)| {
                let inner = |ui: &mut Ui<'_, A>, x: f32, y: f32| {
                    sections(m, tile_all, ui, (x + PAD, y + PAD), tw - 2.0 * PAD, None) + under
                };
                if foot.is_none() {
                    let th = ui.measured(|ui| inner(ui, 0.0, 0.0));
                    tile_surface(ui, (tx, ty, tw, th));
                }
                inner(ui, tx, ty)
            };
            let foot_of = |ui: &mut Ui<'_, A>, (fx, fy, fw): (f32, f32, f32)| {
                foot.map_or(0.0, |f| {
                    let one = core::slice::from_ref(f);
                    sections(m, one, ui, (fx + PAD, fy + PAD), fw - 2.0 * PAD, None) + 2.0 * PAD
                })
            };
            let mut own =
                |ui: &mut Ui<'_, A>, at: (f32, f32, f32)| m.own.map_or(0.0, |f| f(ui, at));
            let parts = Parts {
                own: Some(&mut own),
                details: m.details.as_ref(),
                guide: None,
                on_placed: m.on_placed,
                scroll: Some(panes.tile_scroll),
                session: m.session.as_ref(),
                foot: foot.map(|_| &foot_of as crate::panes::FootPane<'_, A>),
            };
            crate::panes::draw_with(panes, ui, (0.0, cw), y, parts, tile)
        }
        None => sections(m, all, ui, (x, y), width, Some(h)),
    };
    let content = y - top + MARGIN_WIDE;
    ui.region_close(open, content - (h - top));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::{FrameModel, draw as draw_screen};
    use faraday_atoms::ui::testing::{P, at_rest, canvas, frame};
    use faraday_organisms::nav::{NavModel, TopBarModel};

    fn face<'s>(name: &'static str, n: u8) -> Face<'s, P> {
        Face {
            mark: Mark::None,
            name: Shown::plain(name),
            line: Shown::plain("a line"),
            warn: false,
            tags: Vec::new(),
            offered: Offered::Yes(P(n)),
        }
    }

    fn page<'s>(sections: Vec<Section<'s, P>>) -> MenuPageModel<'s, P> {
        MenuPageModel::new(
            Anchor {
                scope: "menu",
                n: 0,
            },
            3,
            sections,
            test_panes(),
        )
    }

    fn test_panes() -> Panes {
        use crate::panes::{Left, Narrow, Tile};
        Panes {
            left: Left::Own,
            tile: Tile::Card,
            stacks: false,
            narrow: Narrow::OneColumn,
            tile_scroll: Anchor {
                scope: "menu",
                n: 8,
            },
        }
    }

    /// Invariant: Two or three cards divide into columns so that the columns come out the shortest, then closest in height, read down the first column and on to the next.
    /// Regression: The cards left in the order of the page with one column far taller.
    /// Owner: kit
    #[test]
    fn cards_divide_into_the_shortest_columns() {
        assert_eq!(column_starts(&[100.0, 100.0, 200.0], 2), vec![2]);
        assert_eq!(column_starts(&[100.0, 100.0, 100.0], 3), vec![1, 2]);
        assert!(column_starts(&[100.0, 100.0], 1).is_empty());
    }

    /// Invariant: Each tile of a section card takes its own press, and a tile not offered takes none.
    /// Regression: A menu page's rows that open nothing, or a refused tile that still opens.
    /// Owner: kit
    #[test]
    fn each_offered_tile_takes_its_press() {
        let mut c = canvas(160);
        let mut off = face("Third", 3);
        off.offered = Offered::No;
        let m = page(vec![Section {
            label: Some(Shown::plain("Places")),
            body: Body::Tiles(vec![face("First", 1), face("Second", 2), off]),
        }]);
        let frame_model = FrameModel {
            nav: NavModel {
                dests: Vec::new(),
                many: Shown::plain("999+"),
            },
            top: TopBarModel {
                back: None,
                title: Shown::plain("Home"),
                pill_w: 0.0,
                item_name: false,
                in_sheet: false,
                under: None,
                right: 640.0,
                power: None,
                tools: Vec::new(),
                more: None,
                cancel: None,
                leave: None,
            },
            busy: None,
            search: None,
            side: crate::screen::Side::None,
            keyboard: None,
            pills: None,
            tip: None,
            notices: Vec::new(),
            keyboard_button: None,
            held: None,
        };
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = true;
            draw_screen(
                Anchor { scope: "t", n: 1 },
                &frame_model,
                ui,
                |ui| draw(&m, ui),
                &[] as &[(Anchor, ())],
                |_, _| {},
                None,
                None,
            );
        });
        let presses: Vec<u8> = out.hits.iter().map(|h| h.press.0).collect();
        assert!(presses.contains(&1) && presses.contains(&2));
        assert!(!presses.contains(&3));
        assert_eq!(out.regions.len(), 1);
    }

    fn frame_for<'s>() -> crate::screen::FrameModel<'s, P> {
        crate::screen::FrameModel {
            nav: NavModel {
                dests: Vec::new(),
                many: Shown::plain("999+"),
            },
            top: TopBarModel {
                back: None,
                title: Shown::plain("Home"),
                pill_w: 0.0,
                item_name: false,
                in_sheet: false,
                under: None,
                right: 640.0,
                power: None,
                tools: Vec::new(),
                more: None,
                cancel: None,
                leave: None,
            },
            busy: None,
            search: None,
            side: crate::screen::Side::None,
            keyboard: None,
            pills: None,
            tip: None,
            notices: Vec::new(),
            keyboard_button: None,
            held: None,
        }
    }

    fn presses_of(m: &MenuPageModel<'_, P>) -> Vec<u8> {
        presses_at(m, true)
    }

    fn presses_at(m: &MenuPageModel<'_, P>, compact: bool) -> Vec<u8> {
        let mut c = if compact {
            canvas(160)
        } else {
            faraday_atoms::ui::testing::canvas_sized(160, (1000, 640))
        };
        let f = frame_for();
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = compact;
            draw_screen(
                Anchor { scope: "t", n: 1 },
                &f,
                ui,
                |ui| draw(m, ui),
                &[] as &[(Anchor, ())],
                |_, _| {},
                None,
                None,
            );
        });
        out.hits.iter().map(|h| h.press.0).collect()
    }

    fn out_at(m: &MenuPageModel<'_, P>, compact: bool) -> faraday_atoms::FrameOut<P> {
        let mut c = if compact {
            canvas(160)
        } else {
            faraday_atoms::ui::testing::canvas_sized(160, (1000, 640))
        };
        let f = frame_for();
        frame(&mut c, &at_rest(None), |ui| {
            ui.compact = compact;
            draw_screen(
                Anchor { scope: "t", n: 1 },
                &f,
                ui,
                |ui| draw(m, ui),
                &[] as &[(Anchor, ())],
                |_, _| {},
                None,
                None,
            );
        })
    }

    /// Invariant: On a compact window a page of cards is a list of their names, each opening its card, and an open card stands alone under its own scroll with Back closing it; from medium up every card stands and the list is not drawn.
    /// Regression: Settings' seven cards stacked on a phone-size window, an open card drawn under the list's scroll so closing it loses the list's place, or Back leaving the page with a card open.
    /// Owner: kit
    #[test]
    fn a_compact_page_of_cards_lists_them_and_opens_one_alone() {
        let card_scroll = Anchor {
            scope: "menu",
            n: 9,
        };
        let paged = |open: Option<usize>| {
            let card = |n: u8| {
                Content(vec![
                    Block::Heading(Shown::plain("A card")),
                    Block::Buttons(vec![faraday_organisms::ButtonModel {
                        label: Shown::plain("Act"),
                        style: faraday_organisms::Style::Filled,
                        offered: Offered::Yes(P(n)),
                        chosen: false,
                        icon: None,
                    }]),
                ])
            };
            page(vec![Section {
                label: None,
                body: Body::Cards(vec![card(10), card(11), card(12)]),
            }])
            .with_card_list(CardList {
                items: (1..=3)
                    .map(|n| CardItem {
                        name: Shown::plain("A card"),
                        value: Shown::plain(""),
                        offered: Offered::Yes(P(n)),
                    })
                    .collect(),
                open,
                back: BackLink {
                    name: Shown::plain("Page"),
                    phrase: Shown::plain("Back to Page"),
                    tip: Shown::plain("Back to Page"),
                    press: P(9),
                },
                scroll: card_scroll,
            })
        };
        let presses = |o: &faraday_atoms::FrameOut<P>| -> Vec<u8> {
            o.hits.iter().map(|h| h.press.0).collect()
        };
        let list = out_at(&paged(None), true);
        let p = presses(&list);
        assert!([1, 2, 3].iter().all(|n| p.contains(n)), "{p:?}");
        assert!(![10, 11, 12].iter().any(|n| p.contains(n)), "{p:?}");
        assert!(list.close.is_none());
        let open = out_at(&paged(Some(1)), true);
        let p = presses(&open);
        assert!(p.contains(&11), "{p:?}");
        assert!(![1, 2, 3, 10, 12].iter().any(|n| p.contains(n)), "{p:?}");
        assert_eq!(open.close, Some(faraday_atoms::Close::Press(P(9))));
        let second = Anchor {
            n: card_scroll.n + 1,
            ..card_scroll
        };
        assert!(open.regions.iter().any(|r| r.id == second));
        assert!(
            !list
                .regions
                .iter()
                .any(|r| r.id.scope == card_scroll.scope && r.id.n >= 9)
        );
        let wide = out_at(&paged(Some(1)), false);
        let p = presses(&wide);
        assert!([10, 11, 12].iter().all(|n| p.contains(n)), "{p:?}");
        assert!(![1, 2, 3].iter().any(|n| p.contains(n)), "{p:?}");
        assert!(wide.close.is_none());
    }

    /// Invariant: A typed search's results stand in place of the page's sections: only the results take presses.
    /// Regression: The sections drawn under the results, or the results never shown.
    /// Owner: kit
    #[test]
    fn a_typed_search_shows_its_results_in_place_of_the_sections() {
        let mut m = page(vec![Section {
            label: None,
            body: Body::Tiles(vec![face("Section", 1)]),
        }]);
        m.results = Some(Results {
            sections: vec![Section {
                label: None,
                body: Body::Tiles(vec![face("Result", 2)]),
            }],
            panes: Some(test_panes()),
        });
        let presses = presses_of(&m);
        assert!(presses.contains(&2));
        assert!(!presses.contains(&1));
    }

    /// Invariant: Cards of different heights divide into two columns where the columns come out closest in height, in reading order, and at least one stands in each.
    /// Regression: Settings' cards left in one tall column beside a short one.
    /// Owner: kit
    #[test]
    fn cards_of_different_heights_divide_where_the_columns_come_out_closest() {
        assert_eq!(balanced_split(&[300.0, 100.0, 100.0, 100.0]), 1);
        assert_eq!(balanced_split(&[100.0, 100.0]), 1);
        assert_eq!(balanced_split(&[100.0, 100.0, 100.0, 100.0]), 2);
    }

    /// A card for the cards' tests: a button taking `P(n)`, then `lines` lines of text.
    fn test_card<'s>(n: u8, lines: usize) -> Content<'s, P> {
        use faraday_atoms::button::{ButtonModel, Style};
        use faraday_organisms::content::Block;
        let mut blocks = vec![Block::Buttons(vec![ButtonModel {
            label: Shown::plain("Open"),
            style: Style::Text,
            offered: Offered::Yes(P(n)),
            chosen: false,
            icon: None,
        }])];
        blocks.extend((0..lines).map(|_| Block::Heading(Shown::plain("A line of the card"))));
        Content(blocks)
    }

    /// The left edge of each card's button, by its press, on the wide layout (a window two cards
    /// wide beside the left pane), drawn with `motion` kept from the frame before.
    fn card_lefts(
        m: &MenuPageModel<'_, P>,
        motion: &mut faraday_atoms::MotionStore,
    ) -> Vec<(u8, i32)> {
        let mut c = faraday_atoms::ui::testing::canvas_sized(160, (1600, 640));
        let f = frame_for();
        let out = faraday_atoms::ui::testing::frame_in(&mut c, &at_rest(None), (motion, 0), |ui| {
            draw_screen(
                Anchor { scope: "t", n: 1 },
                &f,
                ui,
                |ui| draw(m, ui),
                &[] as &[(Anchor, ())],
                |_, _| {},
                None,
                None,
            );
        });
        out.hits.iter().map(|h| (h.press.0, h.rect.x)).collect()
    }

    /// Invariant: Settings' cards are divided by the heights they are drawn at: the kept heights are read while drawing, and a card that grows moves the division on the page drawn with it.
    /// Regression: The kept division read and never kept again, so a card whose content grew stays in the column it no longer fits.
    /// Owner: kit
    #[test]
    fn cards_divide_by_the_heights_they_are_drawn_at() {
        let mut motion = faraday_atoms::MotionStore::new();
        let cards = |first: usize| {
            let mut m = page(vec![Section {
                label: None,
                body: Body::Cards(vec![
                    test_card(1, first),
                    test_card(2, 1),
                    test_card(3, 1),
                    test_card(4, 1),
                ]),
            }]);
            m.panes.tile = crate::panes::Tile::Fill;
            m
        };
        let left = |at: &[(u8, i32)], n: u8| at.iter().find(|(p, _)| *p == n).map(|(_, x)| *x);
        let even = card_lefts(&cards(1), &mut motion);
        assert_eq!(left(&even, 1), left(&even, 2));
        assert_ne!(left(&even, 2), left(&even, 3));
        let again = card_lefts(&cards(1), &mut motion);
        assert_eq!(even, again);
        let grown = card_lefts(&cards(12), &mut motion);
        assert_eq!(left(&grown, 2), left(&grown, 4));
        assert_ne!(left(&grown, 1), left(&grown, 2));
    }

    fn key_row<'s>(n: u8) -> SessionRow<'s, P> {
        SessionRow {
            icon: faraday_atoms::Icon::SEARCH.into(),
            head: Shown::plain("Key"),
            sub: Shown::plain("line"),
            trailing: Shown::plain(""),
            accent: false,
            press: P(n),
            button: None,
            wrap: false,
            selected: false,
            open: None,
            home: false,
        }
    }

    fn key_presses(height: u16) -> usize {
        let mut m = page(vec![Section {
            label: None,
            body: Body::Box(RowsBox {
                heading: Shown::plain("Loaded"),
                lead: None,
                rows: Vec::new(),
                keys: (10..20).map(key_row).collect(),
                fit: true,
                scroll: Anchor { scope: "box", n: 0 },
            }),
        }]);
        m.row = None;
        let mut c = faraday_atoms::ui::testing::canvas_sized(160, (480, height));
        let f = frame_for();
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = true;
            draw_screen(
                Anchor { scope: "t", n: 1 },
                &f,
                ui,
                |ui| draw(&m, ui),
                &[] as &[(Anchor, ())],
                |_, _| {},
                None,
                None,
            );
        });
        out.hits.iter().filter(|h| h.press.0 >= 10).count()
    }

    /// Invariant: The box of what is loaded shows more key rows in a tall window than in a short one, and never every key it was given.
    /// Regression: The Pi's box of what is loaded running past the foot of the panel, or showing every key.
    /// Owner: kit
    #[test]
    fn the_box_shows_only_the_key_rows_the_room_holds() {
        let (tall, short) = (key_presses(1600), key_presses(250));
        assert!(tall > short, "{tall} {short}");
        assert!(tall < 10);
    }

    /// Invariant: The search row stands still above the scrolling sections in a tall window and scrolls with them in a short one: the scrolling region starts lower when it stands still.
    /// Regression: Home's search bar pinned on a window with no room left for results, or scrolling away on a tall one.
    /// Owner: kit
    #[test]
    fn the_search_row_pins_only_where_three_rows_fit_under_it() {
        let region_top = |height: u16| {
            let mut m = page(vec![Section {
                label: None,
                body: Body::Tiles(vec![face("One", 1)]),
            }]);
            m.row = Some(crate::screen::BarSearch {
                field: faraday_organisms::nav::SearchBarModel {
                    typed: Shown::plain(""),
                    hint: Shown::plain("Search"),
                    focused: false,
                    here: P(50),
                    clear: (P(51), Shown::plain("Clear")),
                    raise: None,
                    keys: faraday_atoms::KeyFn::root(),
                    edit: None,
                },
                ways: None,
            });
            let mut c = faraday_atoms::ui::testing::canvas_sized(160, (480, height));
            let f = frame_for();
            let out = frame(&mut c, &at_rest(None), |ui| {
                ui.compact = true;
                draw_screen(
                    Anchor { scope: "t", n: 1 },
                    &f,
                    ui,
                    |ui| draw(&m, ui),
                    &[] as &[(Anchor, ())],
                    |_, _| {},
                    None,
                    None,
                );
            });
            out.regions[0].view.y
        };
        assert!(region_top(1600) > region_top(300));
    }

    /// Invariant: A page whose panes say its left pane is its own has it drawn at the place the pair gives, beside the tile.
    /// Regression: The page's own pane never drawn on a menu page.
    /// Owner: kit
    #[test]
    fn a_pages_own_left_pane_is_drawn_beside_its_tile() {
        let drawn = std::cell::Cell::new(false);
        let own = |ui: &mut Ui<'_, P>, (x, y, w): (f32, f32, f32)| {
            drawn.set(true);
            ui.press(
                Shape::new(x, y, w, 20.0, 4.0),
                faraday_atoms::ui::testing::page(),
                P(77),
            );
            20.0
        };
        let mut m = page(vec![Section {
            label: None,
            body: Body::Tiles(vec![face("Section", 1)]),
        }]);
        m.own = Some(&own);
        let presses = presses_at(&m, false);
        assert!(drawn.get());
        assert!(presses.contains(&77) && presses.contains(&1));
    }
}
