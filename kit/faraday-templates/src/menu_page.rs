//! The menu page template (09 §3.3, `docs/MENU-PAGE.md`): the width, inset, centring, the
//! search row of the small panel, the columns, gaps and foot of the pages a person picks a place
//! or a tool from. A page declares its sections; this draws the rest. The page's name and, on
//! the wide layout, its search are the screen template's (`FrameModel`).
//!
//! Built: tiles as section cards, a block across the page, a child's card in its own press
//! lifted into the page's (`Child`), cards of different heights, the grid
//! and its column split, the page's panes through the pane container (the tile raised and
//! padded), the session pane in Files' mode declared as sections (`FilesPane`): at the session
//! pane's place in the pair, and on one column under Material's primary tabs with the tile's
//! sections, the shown one's drawn, a line across the page over both (`with_line`), a typed search's results in place of the sections, the session pane's compact box
//! above the search row on a compact window (the organism draws it, this places it), Home's lead
//! under them, the search row's scroll with the page on a short window, the scroll, and a page of
//! cards as a list with one card opened alone on a compact window.

use faraday_atoms::fab::FabModel;
use faraday_atoms::hits::Shape;
use faraday_atoms::region::Region;
use faraday_atoms::{Anchor, Glyph, HeightsKey, Offered, Pressed, Shown, Ui};
use faraday_molecules::row::RowModel;
use faraday_molecules::tabs::{self, Tab, TabKind, TabsModel};
use faraday_organisms::content::{self, Block, Content};
use faraday_organisms::lead::LeadModel;
use faraday_organisms::nav;
use faraday_organisms::row_details::RowDetailsModel;
use faraday_organisms::session_pane::{self, SessionPaneModel};
use faraday_tokens::dims::{
    APP_BAR_H, BODY_L, BODY_M, CATALOG_TILE_MAX, CATALOG_TILE_MIN, CHEVRON, DISABLED_CONTAINER,
    DISABLED_CONTENT, FAB_H_COMPACT, GAP, GRID, HOME_RESULTS_ROWS, HOME_TILE_GLYPH, LABEL_S,
    LEAD_MAX, LIST_1, LIST_2, LIST_PAD, LIST_PAD_V, MARGIN_COMPACT, MARGIN_WIDE, MENU_GAP,
    MENU_ROW_DIVIDERS, MENU_ROW_ICON, MENU_TAG_GAP, MENU_TAG_H, MENU_TAG_PAD, PAD, PAGE_INSET,
    PANE_TOP_BAR, PLAIN_PAGE_W, SEARCH_BAR_H, SHAPE_M, SUPPORT_PANE, TAB_H, TILE_H, TITLE_S,
    shape_full,
};
use faraday_tokens::palette::Role;

use crate::panes::{Panes, Parts};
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
    /// A child's card, its content in the child's own press: drawn across the page as a block
    /// is, its presses lifted into the page's (Files' On the stick, the stick visit's).
    Child(Child<'s, A>),
}

/// A child's content typed to the child's own press and the map of that press into the page's:
/// the composite declares the two and the template draws the content and lifts its presses.
pub struct Child<'s, A>(Box<dyn Lifts<A> + 's>);

impl<'s, A: 's> Child<'s, A> {
    /// The child's `content`, its presses sent as `lift` makes them.
    pub fn new<B: Pressed>(content: Content<'s, B>, lift: fn(B) -> A) -> Self {
        Child(Box::new(Lifted { content, lift }))
    }
}

/// What draws a child's content in the page's press.
trait Lifts<A> {
    fn draw(&self, ui: &mut Ui<'_, A>, at: (f32, f32, f32)) -> f32
    where
        A: Pressed;
}

struct Lifted<'s, B, A> {
    content: Content<'s, B>,
    lift: fn(B) -> A,
}

impl<B: Pressed, A> Lifts<A> for Lifted<'_, B, A> {
    fn draw(&self, ui: &mut Ui<'_, A>, at: (f32, f32, f32)) -> f32
    where
        A: Pressed,
    {
        ui.within(self.lift, |ui| content::draw(&self.content, ui, at))
    }
}

/// An optional label over one body.
pub struct Section<'s, A> {
    /// The text shown.
    pub label: Option<Shown<'s>>,
    /// The body text.
    pub body: Body<'s, A>,
}

/// What the session pane holds where the page's [`Panes`] say `Left::Session(Mode::Files)`,
/// declared as data: its sections, which the template draws in the pane the container stands at
/// the session pane's place, as it draws the tile's (Files' In Faraday beside On the stick). On
/// one column (a compact window, or a room that does not hold the pair) the template draws
/// Material's primary tabs, the pane's and the tile's, over the shown one's sections, and a tab's
/// press goes to the page, which keeps which is shown.
pub struct FilesPane<'s, A> {
    /// The pane's sections.
    pub sections: Vec<Section<'s, A>>,
    /// The pane's tab on one column: its label and its press; its label is the pane's heading.
    pub tab: (Shown<'s>, A),
    /// The tile's tab on one column: its label and its press.
    pub tile_tab: (Shown<'s>, A),
    /// On one column the tile's sections are shown, else the pane's.
    pub tile_shown: bool,
    /// Where the pane's own scroll stands where its content is taller than the pair.
    pub scroll: Anchor,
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
/// stands alone on the page under its own scroll, so the list keeps where it was scrolled, and
/// Back closes it to the list. From medium up the cards stand as §6 says and this is not drawn.
pub struct CardList<'s, A> {
    /// Each card's name, the value shown muted at the right of its row where it has one (the
    /// mode in use), and its press, in the cards' order.
    pub items: Vec<(Shown<'s>, Option<Shown<'s>>, Offered<A>)>,
    /// The card opened on a compact window, by its place among the cards.
    pub open: Option<usize>,
    /// What closes the open card: Back's and Escape's press while it is open.
    pub close: A,
    /// The open cards' scrolls: the card at place `i` scrolls under this anchor with `i` added
    /// to its number, so each card opens where it was last left and the list keeps its own.
    pub scroll: Anchor,
}

/// The model: what a menu page declares of itself.
pub struct MenuPageModel<'s, A: Pressed> {
    /// The page's scroll, keyed in the motion store.
    scroll: Anchor,
    /// The search row the small panel's page draws; on the wide layout the bar holds it.
    row: Option<BarSearch<'s, A>>,
    /// The most columns the page takes.
    most_columns: usize,
    /// The search row stands still while the sections scroll under it.
    bar_still: bool,
    /// The page's panes, declared with it: drawn on the wide layout; the small panel draws the
    /// compact layout and none.
    panes: Panes,
    /// The session pane the frame filled in where the panes say `Left::Session`
    /// ([`MenuPageModel::fill_session`]): a page declares the pane and never holds one of its own.
    session: Option<SessionPaneModel<'s, A>>,
    sections: Vec<Section<'s, A>>,
    /// Home's lead on the one-column Homes: under the box of what is loaded and the search row,
    /// across the page's width.
    lead: Option<Content<'s, A>>,
    /// What a typed search shows in place of the sections.
    results: Option<Results<'s, A>>,
    /// The page has the one search: its ways (Home's three actions) beside the field, or none.
    /// The frame fills the field and the results in ([`MenuPageModel::fill_find`]).
    searching: Option<Option<nav::WaysModel<'s, A>>>,
    /// The open row's details, which stand in the tile's place beside or under This session.
    details: Option<RowDetailsModel<'s, A>>,
    /// What the session pane holds where the page's [`Panes`] say `Left::Session(Mode::Files)`.
    files: Option<FilesPane<'s, A>>,
    /// A line at the top of the menu pane, over the tabs of one column (Files' boot medium).
    line: Option<Shown<'s>>,
    /// What the pair's tile lists in place of the sections, with its foot.
    tile: Option<PairTile<'s, A>>,
    /// The button that floats at the page's foot on the one-column layouts (Home's Scan on the
    /// Pi's panel and the phone-size window).
    floating: Option<FabModel<'s, A>>,
    /// A page of cards' list and open card on a compact window.
    card_list: Option<CardList<'s, A>>,
    /// The page's first actions (Home's), which stand as a row of pills at the top of the menu
    /// pane where the pair stands.
    first: Option<nav::FirstActionsModel<'s, A>>,
    /// The card a search found, by its place among the cards: from medium up it is brought into
    /// view and focused while the page declares it.
    found: Option<(usize, u32)>,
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
            bar_still: false,
            panes,
            session: None,
            sections,
            lead: None,
            results: None,
            searching: None,
            details: None,
            files: None,
            line: None,
            tile: None,
            floating: None,
            card_list: None,
            first: None,
            found: None,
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

    /// The search row stands still while the sections scroll under it.
    pub fn with_bar_still(mut self) -> Self {
        self.bar_still = true;
        self
    }

    /// Home's lead on the one-column Homes (none: nothing leads). The template places it: under
    /// the box of what is loaded on the Pi, under the search row on the phone.
    pub fn with_lead(mut self, lead: Option<LeadModel<'s, A>>) -> Self {
        self.lead = lead.map(|l| Content(vec![Block::Lead(l)]));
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

    /// The frame fills the session pane into the page it draws: what the session owner built, in
    /// this page's press, with the rows of the mode the page's panes declare kept for the pane
    /// beside it. Drawn where the page's panes say `Left::Session`; the page declares that and
    /// holds no model.
    pub fn fill_session(&mut self, pane: SessionPaneModel<'s, A>) {
        let crate::panes::Left::Session(mode) = self.panes.left;
        self.session = Some(pane.in_mode(mode));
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

    /// The button that floats over the page at its foot, at the right, on a compact window
    /// (`docs/LAYOUT.md` §15): the page declares it and the template stands it, the page's scroll
    /// keeping room under its last row for it. Where the pair stands the page has none.
    pub fn with_floating(mut self, button: FabModel<'s, A>) -> Self {
        self.floating = Some(button);
        self
    }

    /// What the session pane holds in Files' mode, and its tabs on one column.
    pub fn with_files(mut self, files: FilesPane<'s, A>) -> Self {
        self.files = Some(files);
        self
    }

    /// A line (none: no line), which the template stands at the top of the menu pane, the session
    /// pane keeping its place, and, on one column, over the tabs: the page declares the words and
    /// nothing places them.
    pub fn with_line(mut self, line: Option<Shown<'s>>) -> Self {
        self.line = line;
        self
    }

    /// The page's first actions, as a row of text pills the template stands at the top of the menu
    /// pane where the pair stands, wrapping where the column is narrow (Home's, F350 point 10).
    /// Where the pair does not stand the page's other ways hold them (the bar's or the row's), and
    /// while a search is typed its results take the pane.
    pub fn with_first_actions(mut self, first: nav::FirstActionsModel<'s, A>) -> Self {
        self.first = Some(first);
        self
    }

    /// A page of cards shows a list of them on a compact window, one opened alone.
    pub fn with_card_list(mut self, list: CardList<'s, A>) -> Self {
        self.card_list = Some(list);
        self
    }

    /// The card a search found, by its place among the cards and the number of the ask (a new
    /// number brings it again): where the cards stand together
    /// (medium up) the tile scrolls to its top once and its first press takes the keyboard
    /// focus; the page stops declaring it when the next press comes. A compact window opens the
    /// card through [`CardList::open`] instead.
    pub fn with_found(mut self, found: Option<(usize, u32)>) -> Self {
        self.found = found;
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
/// under it scrolling: where `above` (the box of what is loaded) and the bar leave `window` room
/// for `HOME_RESULTS_ROWS` rows.
/// Where they do not, the whole page scrolls as one.
pub fn home_pinned(above: f32, window: f32) -> bool {
    above + SEARCH_BAR_H + HOME_RESULTS_ROWS * TILE_H <= window
}

/// Where a page of plain content starts and how wide it is in an area `cw` wide from `x0`: the
/// area less its margins on a compact window, else at most `PLAIN_PAGE_W` centred in it.
pub fn page_span(compact: bool, x0: f32, cw: f32) -> (f32, f32) {
    if compact {
        (x0 + MARGIN_COMPACT, cw - 2.0 * MARGIN_COMPACT)
    } else {
        let w = (cw - 2.0 * PAGE_INSET).min(PLAIN_PAGE_W);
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

/// The height of the card of `s` `w` wide: its heading, then one row for each tile, each as tall
/// as its own name and line.
fn card_height<A: Pressed>(ui: &Ui<'_, A>, s: &Section<'_, A>, w: f32) -> f32 {
    card_head(ui, s.label.as_ref())
        + faces(s)
            .iter()
            .map(|face| row_height(ui, face, w))
            .sum::<f32>()
        + SHAPE_M
}

/// The card of `s` at `(x, y)`, `w` wide, `h` tall: the heading, then a row for each tile with an
/// icon where the face has one, the name, the line under it and a chevron, a state layer across
/// each row, and a 1 dp outline-variant line at the edge. A tile is always a full-width row, never
/// a cell of a grid (`docs/LAYOUT.md` §4).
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

/// One tile's width in a grid of `columns` in `width`: the equal share, and at most
/// `CATALOG_TILE_MAX`.
fn tile_share(width: f32, columns: usize) -> f32 {
    let share = (width - (columns as f32 - 1.0) * MENU_GAP) / columns as f32;
    share.min(CATALOG_TILE_MAX)
}

/// The run of sections of tiles from `at`, `width` wide, as flat section cards: as many to a row as
/// the width holds `CATALOG_TILE_MIN`, one under it and where the page holds one column; the cards
/// share the width equally up to `CATALOG_TILE_MAX` and stand centred in it (F350 point 6); each
/// as tall as its own list, divided into columns where their heights come out closest. Returns
/// the height of the tallest column.
fn section_cards<A: Pressed>(
    m: &MenuPageModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, width): (f32, f32, f32),
    run: &[Section<'_, A>],
) -> f32 {
    let columns = grid(width, m.most_columns).columns().max(1).min(run.len());
    let col_w = tile_share(width, columns);
    let x = x + (width - (columns as f32 * col_w + (columns as f32 - 1.0) * MENU_GAP)) / 2.0;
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
    found: Option<(usize, u32)>,
) -> f32 {
    let col_w = tile_share(width, columns);
    let x = x + (width - (columns as f32 * col_w + (columns as f32 - 1.0) * MENU_GAP)) / 2.0;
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
        let first = ui.hits_so_far();
        let h = content::draw(card, ui, (cx + LIST_PAD, cy + LIST_PAD, inner)) + 2.0 * LIST_PAD;
        ui.stroke(cx, cy, col_w, heights[i], SHAPE_M, Role::OutlineVariant);
        if let Some((_, serial)) = found.filter(|&(at, _)| at == i) {
            ui.bring((cx, cy, col_w, heights[i]), first, serial);
        }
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
/// chevron, which opens it. Returns its height.
fn card_list<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, width): (f32, f32, f32),
    list: &CardList<'_, A>,
) -> f32 {
    let rows = list
        .items
        .iter()
        .map(|(name, value, offered)| RowModel {
            headline: name.clone(),
            supporting: Shown::plain(""),
            trailing: value
                .clone()
                .map(|value| (value, Role::OnSurfaceVariant.paint())),
            offered: offered.clone(),
            chosen: false,
            whole: false,
            chevron: true,
        })
        .collect();
    content::draw(&Content(vec![Block::Rows(rows)]), ui, (x, y, width))
}

/// The sections `all` from `at`, `width` wide, one after the other. A run of sections of tiles is
/// a set of section cards. Returns their height.
fn sections<A: Pressed>(
    m: &MenuPageModel<'_, A>,
    all: &[Section<'_, A>],
    ui: &mut Ui<'_, A>,
    (x, y): (f32, f32),
    width: f32,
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
            Body::Child(child) => used += child.0.draw(ui, (x, y + used, width)),
            Body::Cards(cards) => match m.listed(ui.compact) {
                Some(list) => {
                    used += match list.open.filter(|&i| i < cards.len()) {
                        Some(i) => draw_cards(
                            ui,
                            (x, y + used, width),
                            &cards[i..=i],
                            (1, card_scroll(list, i)),
                            None,
                        ),
                        None => card_list(ui, (x, y + used, width), list),
                    };
                }
                None => {
                    let columns = grid(width, m.most_columns).columns().clamp(1, 2);
                    used += draw_cards(
                        ui,
                        (x, y + used, width),
                        cards,
                        (columns, m.scroll),
                        m.found,
                    );
                }
            },
        }
        i += 1;
    }
    used
}

/// A page's own pane and its tile on one column: Material's primary tabs at `(x, y)`, `w` wide,
/// the pane's and the tile's, each press the page's. Returns the height it takes, the gap under
/// it counted.
fn pane_tabs<'s, A: Pressed>(
    o: &FilesPane<'s, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let tab = |(label, press): &(Shown<'s>, A), on: bool| Tab {
        label: label.clone(),
        on,
        done: false,
        offered: Offered::Yes(press.clone()),
    };
    let row = TabsModel {
        kind: TabKind::Primary,
        items: vec![tab(&o.tab, !o.tile_shown), tab(&o.tile_tab, o.tile_shown)],
    };
    tabs::draw(&row, ui, (x, y, w, TAB_H)) + GAP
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
    draw_content_under(body, ui, scroll, 0.0);
}

/// Draws a sheet's content with the sheet's tools: a sheet covers the window, so it has no top
/// app bar to declare them on; its tools stand in a row at its right end, the way the bar's do,
/// and the content scrolls under the row.
pub fn draw_content_tools<A: Pressed>(
    body: &Content<'_, A>,
    tools: &[nav::BarTool<'_, A>],
    ui: &mut Ui<'_, A>,
    scroll: Anchor,
) {
    if tools.is_empty() {
        return draw_content(body, ui, scroll);
    }
    let (cw, _) = page_room(ui);
    let mut right = cw - MARGIN_COMPACT;
    for tool in tools {
        right = nav::icon_action(
            ui,
            (right, APP_BAR_H / 2.0),
            tool.icon,
            (tool.press.clone(), tool.lit, &tool.tip),
        );
    }
    draw_content_under(body, ui, scroll, APP_BAR_H);
}

/// [`draw_content`] below `top` units that something else holds.
fn draw_content_under<A: Pressed>(
    body: &Content<'_, A>,
    ui: &mut Ui<'_, A>,
    scroll: Anchor,
    top: f32,
) {
    let (cw, h) = page_room(ui);
    // What the page declares beside its work (`Block::Beside`) stands in a column at the right
    // where the room keeps the work's least width beside it, and in the page otherwise.
    let column = body
        .beside()
        .filter(|_| crate::panes::column_stands(cw, ui.compact));
    let room = if column.is_some() {
        cw - crate::panes::guide_room()
    } else {
        cw
    };
    let (x, width) = page_span(ui.compact, 0.0, room);
    let clip = ui.rect(0.0, top, room, h - top);
    let open = ui.region_open(Region::new(scroll, clip).moves());
    ui.set_pane_beside(column.map(|_| SUPPORT_PANE));
    let used = content::draw(body, ui, (x, top, width));
    ui.set_pane_beside(None);
    ui.region_close(open, top + used + MARGIN_WIDE - h);
    if let Some(column) = column {
        let at = Anchor {
            scope: "menu_page.Beside",
            n: scroll.n,
        };
        crate::panes::draw_column(column, ui, (cw, h), at);
    }
}

/// Draws a page of one card of content beside the session pane the page declares in `panes`
/// (Explore: the keys it acts on at the left, its content in the card at the right, up to a
/// card's width), in the room the screen template left it. Where the room holds one column, and
/// on a compact window, the pane stands over the content where it offers a choice. The page
/// scrolls as one body under the top bar by the wheel and by Tab; the card within the pair's
/// height as the pane container says (`Panes::tile_scroll`).
pub fn draw_beside<A: Pressed>(
    panes: &Panes,
    session: Option<&SessionPaneModel<'_, A>>,
    body: &Content<'_, A>,
    ui: &mut Ui<'_, A>,
    scroll: Anchor,
) {
    draw_beside_by(panes, session, (body, None), body, ui, scroll);
}

/// Whether the page's pair stands in the room the screen template left it: not on a compact
/// window, and with the room [`Panes`] ask for (`docs/HUB-LAYOUT.md` §1).
fn pair_stands<A: Pressed>(panes: &Panes, ui: &Ui<'_, A>) -> bool {
    let (cw, _) = page_room(ui);
    !ui.compact
        && panes
            .place_by(cw, ui.session_pane_xl(), ui.guide_stands())
            .is_some()
}

/// A tile's way out: its press, and the name of where it returns to and "Back to" it, which the
/// bar's Back chevron reads.
pub type TileWay<A> = (A, (Shown<'static>, Shown<'static>));

/// [`draw_beside`] for a page whose tile and one-column layout differ (Backups: the list or a
/// backup's detail in the tile, the detail with Previous and Next on one column): `tile` is drawn
/// where the pair stands, `one` where the room is one column and on a compact window. `tile` is
/// the content with its way out, if it has one: the press (Back and Escape press it) and the
/// names the bar's Back chevron reads, "Backups" and "Back to Backups", the chevron pressing it
/// too, recorded where the pair stands: on one column the page's own Back leaves.
pub fn draw_beside_by<A: Pressed>(
    panes: &Panes,
    session: Option<&SessionPaneModel<'_, A>>,
    (tile, tile_close): (&Content<'_, A>, Option<TileWay<A>>),
    one: &Content<'_, A>,
    ui: &mut Ui<'_, A>,
    scroll: Anchor,
) {
    let (cw, h) = page_room(ui);
    let compact = ui.compact;
    // Where the pair stands the panes are the window's height and fixed, the content scrolling
    // inside the menu pane (F350 point 1): the page has no scroll of its own.
    if pair_stands(panes, ui) {
        if let Some((press, before)) = tile_close {
            ui.close(faraday_atoms::Close::Press(press.clone()));
            // The bar's chevron closes it as well, named after the list it returns to.
            ui.flow_way(faraday_atoms::FlowWay {
                before: Some(before),
                back: Some(press),
                cancel: None,
                again: None,
                choices: None,
            });
        }
        let tile = |ui: &mut Ui<'_, A>, at: (f32, f32, f32)| content::draw(tile, ui, at);
        let parts = Parts {
            scroll: Some(panes.tile_scroll),
            session,
            ..Parts::none()
        };
        crate::panes::draw_with(panes, ui, (0.0, cw), PANE_TOP_BAR, parts, tile);
        return;
    }
    let (x, width) = page_span(compact, 0.0, cw);
    let clip = ui.rect(0.0, 0.0, cw, h);
    let open = ui.region_open(Region::new(scroll, clip).moves());
    let used = if compact {
        let above = crate::panes::supporting_above(panes, session, ui, (x, 0.0, width));
        above + content::draw(one, ui, (x, above, width))
    } else {
        let tile = |ui: &mut Ui<'_, A>, at: (f32, f32, f32)| content::draw(one, ui, at);
        let parts = Parts {
            scroll: Some(panes.tile_scroll),
            session,
            ..Parts::none()
        };
        PANE_TOP_BAR + crate::panes::draw_with(panes, ui, (0.0, cw), PANE_TOP_BAR, parts, tile)
    };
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

/// Draws the page in the room the screen template left it: on a compact window the session pane's
/// box of what is loaded (Home's), the search row of the small panel under it (box and row
/// standing still above the sections where the page says so or the window has room for about
/// three rows under them, else scrolling with them), Home's lead, then the sections or a typed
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
        ui.close(faraday_atoms::Close::Press(list.close.clone()));
    }
    let scroll = opened.map_or(m.scroll, |l| card_scroll(l, l.open.unwrap_or(0)));
    let row = m.row.as_ref().filter(|_| compact && opened.is_none());
    let panes = m
        .results
        .as_ref()
        .and_then(|r| r.panes.as_ref())
        .unwrap_or(&m.panes);
    // The session pane of Files' mode and the tile stand under their tabs where the page has one
    // column: on a compact window, and where the room does not hold the pair (DESIGN §5, Files).
    let own = m.files.as_ref().filter(|_| m.results.is_none());
    let xl = ui.session_pane_xl();
    let stacked = own.filter(|_| compact || m.panes.place(cw, xl).is_none());
    let panes = (!compact && stacked.is_none()).then_some(panes);
    // Where the pair stands its panes are the window's height and fixed, the content scrolling
    // inside the menu pane (F350 point 1): the page has no scroll of its own.
    let paired = panes.is_some_and(|p| p.place_by(cw, xl, ui.guide_stands()).is_some());
    let all: &[Section<'_, A>] = m.results.as_ref().map_or(&m.sections, |r| &r.sections);
    // The pair's tile lists its own sections and foot where the page gives them, a search's
    // results aside.
    let (tile_all, foot) = match (&m.results, &m.tile) {
        (None, Some(t)) => (&t.sections[..], t.foot.as_ref()),
        _ => (all, None),
    };
    // The box of what is loaded stands first on a compact window, where the page's panes say
    // Home's session pane and the box has a row; the search row (the phone's) and the lead stand
    // under it.
    let boxed = m
        .session
        .as_ref()
        .filter(|s| {
            compact
                && opened.is_none()
                && matches!(
                    m.panes.left,
                    crate::panes::Left::Session(crate::panes::Mode::Home)
                )
                && s.has_compact()
        })
        .map(|s| {
            (
                s,
                session_pane::compact_height(s, ui, width, None) + MENU_GAP,
            )
        });
    let above_h = boxed.map_or(0.0, |(_, h)| h);
    let mut y = if boxed.is_none() && row.is_some_and(|r| r.ways.is_some()) {
        0.0
    } else {
        PANE_TOP_BAR
    };
    let pinned = row.is_some() && (m.bar_still || home_pinned(PANE_TOP_BAR + above_h, h));
    let mut top = 0.0;
    let place_box = |ui: &mut Ui<'_, A>, y: f32| {
        boxed.map_or(0.0, |(s, box_h)| {
            session_pane::draw_compact(s, ui, (x, y, width), None);
            box_h
        })
    };
    let lead = |ui: &mut Ui<'_, A>, y: f32| {
        m.lead
            .as_ref()
            .filter(|_| panes.is_none())
            .map_or(0.0, |a| content::draw(a, ui, (x, y, width)) + GAP)
    };
    if let (true, Some(row)) = (pinned, row) {
        y += place_box(ui, y);
        y += search_row(row, ui, (x, y, width));
        top = y;
    }
    let clip = ui.rect(0.0, top, cw, (h - top).max(0.0));
    let open = (!paired).then(|| ui.region_open(Region::new(scroll, clip).moves()));
    if let (false, Some(row)) = (pinned, row) {
        y += place_box(ui, y);
        y += search_row(row, ui, (x, y, width));
    } else if !pinned {
        y += place_box(ui, y);
    }
    y += lead(ui, y);
    // The line stands over the tabs of one column; where the pair stands the pane container
    // stands it at the top of the menu pane.
    if panes.is_none() {
        y += m
            .line
            .as_ref()
            .map_or(0.0, |l| crate::panes::line_over(ui, l, (x, y, width)));
    }
    y += match panes {
        Some(panes) => {
            // The container raises the surfaces and insets the content; the page's sections
            // stand where it says.
            let first = m.first.as_ref().filter(|_| paired && m.results.is_none());
            let tile = |ui: &mut Ui<'_, A>, (tx, ty, tw): (f32, f32, f32)| {
                let above = first.map_or(0.0, |f| nav::draw_first_actions(f, ui, (tx, ty, tw)));
                above + sections(m, tile_all, ui, (tx, ty + above), tw)
            };
            // The foot's gap above its sections is its own.
            let foot_of = |ui: &mut Ui<'_, A>, (fx, fy, fw): (f32, f32, f32)| {
                foot.map_or(0.0, |f| {
                    let one = core::slice::from_ref(f);
                    PAD + sections(m, one, ui, (fx, fy + PAD), fw)
                })
            };
            // The session pane's content in Files' mode.
            let mut files_body = |ui: &mut Ui<'_, A>, (ox, oy, ow): (f32, f32, f32)| {
                own.map_or(0.0, |o| sections(m, &o.sections, ui, (ox, oy), ow))
            };
            let parts = Parts {
                files: own.map(|o| crate::panes::FilesPart {
                    heading: &o.tab.0,
                    scroll: o.scroll,
                    body: &mut files_body,
                }),
                line: m.line.as_ref(),
                details: m.details.as_ref(),
                empty: m
                    .results
                    .is_none()
                    .then(|| tile_all.first().and_then(|s| sole_empty(tile_all, s)))
                    .flatten(),
                scroll: Some(panes.tile_scroll),
                session: m.session.as_ref(),
                foot: foot.map(|_| &foot_of as crate::panes::FootPane<'_, A>),
            };
            crate::panes::draw_with(panes, ui, (0.0, cw), y, parts, tile)
        }
        None => match stacked {
            // The two under their tabs, the shown one's sections alone.
            Some(o) => {
                let above = pane_tabs(o, ui, (x, y, width));
                let shown: &[Section<'_, A>] = if o.tile_shown { all } else { &o.sections };
                above + sections(m, shown, ui, (x, y + above), width)
            }
            None => sections(m, all, ui, (x, y), width),
        },
    };
    // A floating button leaves the page's last row room above it (`docs/LAYOUT.md` §15).
    let floating = m.floating.as_ref().filter(|_| compact && opened.is_none());
    // The frame's own floating button (Check, Wallets, Files, Vaults, Tools) takes the room too.
    let room = floating.is_some() || (ui.floating_room() && compact && opened.is_none());
    if let Some(open) = open {
        let foot = if room {
            2.0 * MARGIN_WIDE + FAB_H_COMPACT
        } else {
            MARGIN_WIDE
        };
        let content = y - top + foot;
        ui.region_close(open, content - (h - top));
    }
    // It is drawn last of the page, over what scrolled under it: its whole target is its own.
    if let Some(button) = floating {
        faraday_atoms::fab::draw(button, ui, (cw - MARGIN_WIDE, h - MARGIN_WIDE));
    }
}

/// The empty state a page's menu pane holds alone: its one section is a block that is only an
/// empty state, which the pane draws centred (F350 point 6).
fn sole_empty<'a, 's, A>(
    all: &'a [Section<'s, A>],
    first: &'a Section<'s, A>,
) -> Option<&'a content::EmptyModel<'s, A>> {
    let [_] = all else {
        return None;
    };
    match &first.body {
        Body::Block(Content(blocks)) => match blocks.as_slice() {
            [Block::Empty(e)] => Some(e),
            [Block::List { rows, empty }] if rows.is_empty() => Some(empty),
            _ => None,
        },
        _ => None,
    }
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
        use crate::panes::{Left, Mode, Narrow, Tile};
        Panes {
            left: Left::Session(Mode::Files),
            tile: Tile::Card,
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
                pill: None,
                item_name: false,
                in_sheet: false,
                under: None,
                right: 640.0,
                power: None,
                tools: Vec::new(),
                more: None,
                cancel: None,
                choices: None,
                leave: None,
                close: None,
            },
            busy: None,
            search: None,
            side: crate::screen::Side::None,
            keyboard: None,
            pills: None,
            tip: None,
            floating: None,
            room: None,
            warning: None,
            notices: Vec::new(),
            keyboard_button: None,
            head: None,
            mode: None,
            start: None,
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
                pill: None,
                item_name: false,
                in_sheet: false,
                under: None,
                right: 640.0,
                power: None,
                tools: Vec::new(),
                more: None,
                cancel: None,
                choices: None,
                leave: None,
                close: None,
            },
            busy: None,
            search: None,
            side: crate::screen::Side::None,
            keyboard: None,
            pills: None,
            tip: None,
            floating: None,
            room: None,
            warning: None,
            notices: Vec::new(),
            keyboard_button: None,
            head: None,
            mode: None,
            start: None,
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
            faraday_atoms::ui::testing::canvas_sized(160, (1366, 768))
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
                None,
            );
        });
        out.hits.iter().map(|h| h.press.0).collect()
    }

    fn out_at(m: &MenuPageModel<'_, P>, compact: bool) -> faraday_atoms::FrameOut<P> {
        let mut c = if compact {
            canvas(160)
        } else {
            faraday_atoms::ui::testing::canvas_sized(160, (1366, 768))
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
                    .map(|n| (Shown::plain("A card"), None, Offered::Yes(P(n))))
                    .collect(),
                open,
                close: P(9),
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
    /// Regression: Settings' cards left in one tall column beside a short one (main c4cf85d5d).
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
        let mut c = faraday_atoms::ui::testing::canvas_sized(160, (1600, 1000));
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
                    keys: faraday_atoms::KeyFn::root(faraday_atoms::Typing::Private),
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
                    None,
                );
            });
            out.regions[0].view.y
        };
        assert!(region_top(1600) > region_top(300));
    }

    /// A page of Files' mode: a tile of one section and the pane's one section.
    fn files_page<'s>(tile_shown: bool) -> MenuPageModel<'s, P> {
        page(vec![Section {
            label: None,
            body: Body::Tiles(vec![face("Section", 1)]),
        }])
        .with_files(FilesPane {
            sections: vec![Section {
                label: None,
                body: Body::Tiles(vec![face("Own", 77)]),
            }],
            tab: (Shown::plain("Own"), P(90)),
            tile_tab: (Shown::plain("Tile"), P(91)),
            tile_shown,
            scroll: Anchor {
                scope: "menu_page.test",
                n: 9,
            },
        })
    }

    /// Invariant: A page whose panes say Files' mode has the pane's declared sections drawn in the session pane beside the tile where the pair stands, with no tabs; on one column Material's tabs, the pane's and the tile's, stand over the shown one's sections alone, each tab's press the page's.
    /// Regression: The page's own pane never drawn on a menu page, or drawn on the small panel under the tile with no tabs, so its second card was a scroll away.
    /// Owner: kit
    #[test]
    fn files_mode_session_pane_stands_beside_its_tile_or_under_its_tab() {
        let wide = presses_at(&files_page(false), false);
        assert!(wide.contains(&77) && wide.contains(&1));
        assert!(!wide.contains(&90) && !wide.contains(&91));
        let pane = presses_at(&files_page(false), true);
        assert!(pane.contains(&90) && pane.contains(&91));
        assert!(pane.contains(&77) && !pane.contains(&1));
        let tile = presses_at(&files_page(true), true);
        assert!(tile.contains(&90) && tile.contains(&91));
        assert!(tile.contains(&1) && !tile.contains(&77));
        // Where the pair stands the pane is the session pane: it reports the place a page change
        // glides the session pane from.
        let out = out_at(&files_page(false), false);
        assert!(
            out.anchors
                .iter()
                .any(|(a, _)| *a == faraday_atoms::motion::PANE_MENU)
        );
    }

    /// Invariant: A line a page declares stands at the top of the menu pane where the pair stands, and the session pane keeps its place; on one column it stands over the tabs, whichever tab is shown.
    /// Regression: Files' boot-medium line stood inside On the stick's card alone, so it showed on one tab only; then across the page, which pushed the session pane down while it showed.
    /// Owner: kit
    #[test]
    fn a_line_stands_in_the_menu_pane_and_the_session_pane_keeps_its_place() {
        let top = |m: &MenuPageModel<'_, P>, compact: bool, press: u8| {
            out_at(m, compact)
                .hits
                .iter()
                .filter(|h| h.press.0 == press)
                .map(|h| h.rect.y)
                .min()
                .unwrap_or(i32::MAX)
        };
        let lined = |shown: bool| files_page(shown).with_line(Some(Shown::plain("A line across")));
        let (with, without) = (lined(false), files_page(false));
        assert_eq!(
            top(&with, false, 77),
            top(&without, false, 77),
            "the session pane keeps its place"
        );
        for (compact, press) in [(false, 1), (true, 90), (true, 91)] {
            assert!(
                top(&with, compact, press) > top(&without, compact, press),
                "press {press}, compact {compact}: under the line"
            );
        }
        let (with, without) = (lined(true), files_page(true));
        assert!(
            top(&with, true, 1) > top(&without, true, 1),
            "over the tile's tab too"
        );
    }

    fn pills<'s>(labels: &[&'static str]) -> nav::FirstActionsModel<'s, P> {
        nav::FirstActionsModel {
            pills: labels
                .iter()
                .zip(40u8..)
                .map(|(label, n)| faraday_organisms::ButtonModel {
                    label: Shown::plain(*label),
                    style: faraday_organisms::Style::Tonal,
                    offered: Offered::Yes(P(n)),
                    chosen: false,
                    icon: None,
                })
                .collect(),
            raise: None,
        }
    }

    /// Invariant: Where the pair stands the page's first actions are pills in the menu pane that wrap to another row where the column is too narrow, none of them cut off by the window's edge, and a typed search's results take the pane from them; on one column the page draws none.
    /// Regression: The first actions drawn in one row past the pane's edge, over the results of a search, or on a one-column page that has them in its search row.
    /// Owner: kit
    #[test]
    fn first_actions_wrap_in_the_menu_pane_and_give_way_to_a_search() {
        let labels = [
            "A long action one",
            "A long action two",
            "A long action three",
            "A long action four",
            "A long action five",
            "A long action six",
            "A long action seven",
            "A long action eight",
            "A long action nine",
            "A long action ten",
        ];
        let m = page(Vec::new()).with_first_actions(pills(&labels));
        let out = out_at(&m, false);
        let hits: Vec<_> = out.hits.iter().filter(|h| h.press.0 >= 40).collect();
        assert_eq!(hits.len(), labels.len(), "every action is drawn");
        let mut rows: Vec<_> = hits.iter().map(|h| h.rect.y).collect();
        rows.dedup();
        assert!(rows.len() > 1, "the actions wrap");
        assert!(
            hits.iter().all(|h| h.rect.x + h.rect.w <= 1366),
            "an action runs off the window"
        );
        // One column draws none: the page's search carries them.
        assert!(
            presses_at(&m, true).iter().all(|p| *p < 40),
            "a compact page draws the pane's first actions"
        );
        // A typed search's results take the pane.
        let searched = page(Vec::new())
            .with_first_actions(pills(&labels))
            .with_results(Results {
                sections: vec![Section {
                    label: None,
                    body: Body::Tiles(vec![face("Found", 7)]),
                }],
                panes: None,
            });
        let shown = presses_at(&searched, false);
        assert!(shown.contains(&7) && shown.iter().all(|p| *p < 40));
    }
}
