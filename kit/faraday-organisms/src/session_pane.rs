//! The session pane organism (09 §3.3): what the session holds, drawn as This session's card
//! (`docs/SESSION-PANE.md`). It draws names, fingerprints and marks the model gives it, in
//! groups (Keys, Wallets, the Waiting band at the foot), as rows. It holds no key material and
//! keeps no copy of a model's text between frames.
//!
//! The model is data: which rows the session has, which one is open, what a vault holds of each
//! (the mark at a row's end and Save where one is offered) is worked out by the feature that
//! fills it. This file is the geometry and the drawing: the card with its groups in columns, the
//! pane in a menu page's mode (one list in the pane's width), the Waiting band, the scan in the
//! pane's place and the pick's rows, which a flow's first step draws through [`draw_pick`].
//!
//! The compact mode is the small panel's and the phone's box of what is loaded: one tinted,
//! outlined container of one-line rows (what needs the person, the keys no wallet uses with their
//! own Make a wallet, All keys), as many key rows as the room holds ([`draw_compact`]). The
//! session owner fills it ([`SessionPaneModel::compact`]); the menu page template places it. Home's
//! lead is not in it: the lead is Home's, drawn under the box.

use faraday_atoms::button::Look;
use faraday_atoms::hits::Shape;
use faraday_atoms::region::Region;
use faraday_atoms::{Anchor, Close, Glyph, Icon, Laid, Offered, Pressed, Shown, Ui};
use faraday_molecules::buttons::{self, ButtonsModel};
use faraday_tokens::dims::{
    BODY_L, BODY_M, BUTTON_H, COLUMN_MAX, DISABLED_CONTENT, ELEVATION_SHEET, GAP, GAP_SMALL, GRID,
    HOME_BOX_KEYS, HOME_BOX_MIN_ROWS, HOME_CARD_GAP, HOME_CARD_HEAD, ICON_GLYPH, ICON_GLYPH_BUTTON,
    ICON_SMALL, LABEL_L, LIST_1, LIST_2, LIST_PAD, LIST_PAD_V, MARGIN_WIDE, NAV_ICON, PAD,
    PICK_RADIO_DOT_INSET, ROW_CHEVRON_ROOM, SCAN_PANE_ASPECT, SCAN_PANE_MIN_H, SESSION_BAND_SHARE,
    SESSION_COL_MIN, SHAPE_M, SHAPE_S, SPACER, TITLE_M, TITLE_S,
};
use faraday_tokens::palette::{Paint, Role};
use faraday_tokens::type_roles::{LABEL_M, TypeRole};

use crate::content::{self, Content};
use crate::viewfinder::{self, ViewfinderModel};

/// Which rows a pane shows beside a page (`docs/SESSION-PANE.md`): the page declares it with its
/// panes and the frame's fill keeps the rows of that mode ([`SessionPaneModel::in_mode`]). Home's
/// card and the pane over a page's one column show every row, whatever the
/// mode; the organism draws every mode alike.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Home's: Keys, Wallets and the whole Waiting band.
    Home,
    /// A page's own (Tools, Check, Settings): Keys, Wallets, and the band without the jobs only
    /// Home shows.
    Page,
    /// Tools': a page's own, with the Files group after the Wallets group (`main`'s order).
    Tools,
    /// Check's: a page's own, with the Files group first.
    Check,
    /// Wallets': the wallets are the page's tile, so Keys and the band, no Wallets group.
    Wallets,
    /// Vaults': Keys, Wallets, and the band without the jobs only Home shows.
    Vaults,
    /// A supporting role (Explore): the keys the page acts on, nothing else.
    Keys,
    /// Files': In Faraday, F290's list of everything Faraday holds, which is the page's own and
    /// not the session owner's: the pane draws the surface, its heading and its scroll, and the
    /// page's content stands in it ([`draw_files`]); none of the session's groups.
    Files,
}

/// What a group holds: the pane's modes keep or leave a group by it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// The keys the session holds.
    Keys,
    /// The wallets the session holds.
    Wallets,
    /// The files held that a tool takes, beside Tools' and Check's pages only.
    Files,
    /// The flows in progress, each with Resume, above the band.
    Progress,
    /// What waits: the band at the foot.
    Waiting,
}

/// One row of the pane: its icon, its headline, the line under it, the small text at its end
/// (a vault's mark; `accent` draws it as an action), what a press does, and either a chevron or
/// one button under the lines. `open` is what a press on a row with a button opens (its
/// details); the button is its own press, from the gate's `Offered`.
#[derive(Clone)]
pub struct SessionRow<'s, A> {
    /// The row's icon.
    pub icon: Glyph,
    /// The head line.
    pub head: Shown<'s>,
    /// The line under the headline; empty for none.
    pub sub: Shown<'s>,
    /// The small text at the row's end; empty for none.
    pub trailing: Shown<'s>,
    /// Whether accent.
    pub accent: bool,
    /// What a press sends.
    pub press: A,
    /// The button under the row's lines at the text's start: its label and what the one gate
    /// offers of its press (a vault's Save, a wallet's Add a key).
    pub button: Option<(Shown<'s>, Offered<A>)>,
    /// The second line takes as many lines as it needs.
    pub wrap: bool,
    /// The row whose details stand open in the page's second pane.
    pub selected: bool,
    /// The row of what a scan brought in, `Just scanned` (`docs/SESSION-PANE.md` §1): the
    /// number of the landing that named it, which the pane scrolls to once for each. Distinct
    /// from `selected`; the session owner fills it, the organism alone draws it.
    pub scanned: Option<u32>,
    /// What a press to open sends.
    pub open: Option<A>,
    /// A job only Home's card shows (a backup not finished, the files to write or brought in): a
    /// page's own mode leaves it out of its band.
    pub home: bool,
    /// A flow in progress, with Resume: Tools' and Check's modes draw these rows as a group of
    /// their own after the others, every other mode keeps them in the band after the jobs.
    pub flow: bool,
}

impl<A> SessionRow<'_, A> {
    /// The row ends in a chevron: a press of it opens something, a button's row too where its
    /// press beyond the button opens details.
    fn chevron(&self) -> bool {
        self.button.is_none() || self.open.is_some()
    }
}

/// What a page's owner marks a row of its mode with (`SessionPaneModel::marking`): the text at
/// the row's end, and the button under its lines where it has one.
pub type RowMark<'s, A> = (Shown<'s>, Option<(Shown<'s>, Offered<A>)>);

/// A group of rows under a small label. The band is the pane's last group, drawn across the
/// foot of the card outside the part that scrolls.
#[derive(Clone)]
pub struct Group<'s, A> {
    /// What the group holds.
    pub kind: Kind,
    /// The text shown.
    pub label: Shown<'s>,
    /// The rows of the group.
    pub rows: Vec<SessionRow<'s, A>>,
    /// Whether band.
    pub band: bool,
}

/// What the scan in the pane's place holds: a title, then the camera's picture with its ways
/// under it, or the card of what was read with its ways.
pub struct ScanModel<'s, A> {
    /// The scan's title.
    pub title: Shown<'s>,
    /// The body text.
    pub body: ScanBody<'s, A>,
}

/// The two states of a scan in the pane.
pub enum ScanBody<'s, A> {
    /// The camera is showing its picture.
    Camera(Box<CameraModel<'s, A>>),
    /// A card of what was read is showing.
    Read(Box<ReadModel<'s, A>>),
}

/// The camera's picture and the buttons under it (Paste, Cancel).
pub struct CameraModel<'s, A> {
    /// The camera's viewfinder.
    pub finder: ViewfinderModel<'s, A>,
    /// The buttons that use what the camera sees (Paste).
    pub ways: ButtonsModel<'s, A>,
}

/// What was read: its card, then the ways to use it and the buttons that leave the scan.
pub struct ReadModel<'s, A> {
    /// The card of what was read.
    pub card: Content<'s, A>,
    /// The buttons that use what was read.
    pub ways: ButtonsModel<'s, A>,
    /// The buttons that leave the scan (Cancel).
    pub leaves: ButtonsModel<'s, A>,
}

/// The pane's model: its heading, the groups the session holds and, while nothing is held, the
/// line that says so. Its fields are private: only the session owner builds one
/// ([`SessionPaneModel::empty`], [`SessionPaneModel::holding`]; `lint-layers` K8 holds who
/// calls them), and the frame fills a page with it ([`SessionPaneModel::map`]); a page never
/// builds one or reads one.
///
/// ```compile_fail,E0451
/// use faraday_organisms::session_pane::SessionPaneModel;
/// // A literal needs the private fields: no page can write one.
/// let _ = SessionPaneModel::<()> { groups: Vec::new() };
/// ```
///
/// ```compile_fail,E0616
/// use faraday_organisms::session_pane::SessionPaneModel;
/// // A field is not readable or writable from outside this crate.
/// fn f(m: &mut SessionPaneModel<'static, ()>) {
///     m.groups.clear();
/// }
/// ```
pub struct SessionPaneModel<'s, A> {
    /// The card's heading.
    heading: Shown<'s>,
    /// The line shown while the session holds nothing.
    none: Shown<'s>,
    /// The search stands in the top bar: the card starts where a page's content does, with no
    /// gap over it.
    in_bar: bool,
    groups: Vec<Group<'s, A>>,
    /// The files group Tools' and Check's panes add ([`SessionPaneModel::with_files`]).
    files: Option<Group<'s, A>>,
    /// The label of the group Tools' and Check's panes lift the flows in progress into
    /// ([`SessionPaneModel::in_mode`]).
    progress_label: Option<Shown<'s>>,
    /// The groups beside a page in its mode, where it is not Home's ([`SessionPaneModel::in_mode`]);
    /// none: `groups`.
    page: Option<Vec<Group<'s, A>>>,
    /// A scan stands in the pane's place.
    scan: Option<ScanModel<'s, A>>,
    /// The rows of the compact mode, on a compact window ([`SessionPaneModel::compact`]).
    compact: Option<Compact<'s, A>>,
    /// The scroll of the groups, and of the band at the foot.
    scroll: Anchor,
    band_scroll: Anchor,
    /// The compact box's own scroll, where it holds the room under the fixed part.
    box_scroll: Anchor,
}

/// The rows of the compact box: what needs the person first, then the keys no wallet uses (shown
/// as many as the room holds), then the All keys row.
struct Compact<'s, A> {
    rows: Vec<SessionRow<'s, A>>,
    keys: Vec<SessionRow<'s, A>>,
    all: Option<SessionRow<'s, A>>,
}

impl<'s, A> SessionPaneModel<'s, A> {
    /// The pane with nothing held.
    pub fn empty(heading: Shown<'s>, none: Shown<'s>, in_bar: bool) -> Self {
        Self {
            heading,
            none,
            in_bar,
            groups: Vec::new(),
            files: None,
            progress_label: None,
            page: None,
            scan: None,
            compact: None,
            scroll: Anchor {
                scope: "session-pane",
                n: 0,
            },
            band_scroll: Anchor {
                scope: "session-pane",
                n: 1,
            },
            box_scroll: Anchor {
                scope: "session-pane",
                n: 2,
            },
        }
    }

    /// The same pane with the rows of its compact mode: `rows` (what needs the person), `keys`
    /// (the keys no wallet uses, shown as many as the room holds) and the All keys row. Only the
    /// session owner calls it, on a compact window (`docs/SESSION-PANE.md` §3). Rows are one line
    /// each and one press each; none is the lead.
    pub fn compact(
        mut self,
        rows: Vec<SessionRow<'s, A>>,
        keys: Vec<SessionRow<'s, A>>,
        all: Option<SessionRow<'s, A>>,
    ) -> Self {
        self.compact = Some(Compact { rows, keys, all });
        self
    }

    /// Whether the compact box has a row to show: where it has none the box is not drawn.
    pub fn has_compact(&self) -> bool {
        self.compact
            .as_ref()
            .is_some_and(|c| !c.rows.is_empty() || !c.keys.is_empty() || c.all.is_some())
    }

    /// The same pane holding `groups`.
    pub fn holding(mut self, groups: Vec<Group<'s, A>>) -> Self {
        self.groups = groups;
        self
    }

    /// The same pane with the files group of Tools' and Check's panes: the files held that a tool
    /// takes (`docs/SESSION-PANE.md` §1). Home's card and the other modes do not show it.
    pub fn with_files(mut self, files: Group<'s, A>) -> Self {
        self.files = Some(files).filter(|g| !g.rows.is_empty());
        self
    }

    /// The same pane with the label of the group the flows in progress stand in on Tools and
    /// Check (everywhere else they are rows of the band).
    pub fn with_progress_label(mut self, label: Shown<'s>) -> Self {
        self.progress_label = Some(label);
        self
    }

    /// The same pane with the groups it shows beside a page in `mode` worked out once: the frame's
    /// fill keeps them, and Home's card and the one column keep every group.
    /// Wallets' mode has no Wallets group; every mode but Home's leaves Home's jobs out of the
    /// band; a group left with no rows goes.
    pub fn in_mode(mut self, mode: Mode) -> Self
    where
        A: Clone,
    {
        if mode == Mode::Home {
            self.page = None;
            return self;
        }
        // Files' mode holds none of the session's groups: its content is the page's.
        if mode == Mode::Files {
            self.page = Some(Vec::new());
            return self;
        }
        let mut page: Vec<Group<'s, A>> = self
            .groups
            .iter()
            .filter(|g| !(mode == Mode::Wallets && g.kind == Kind::Wallets))
            .filter(|g| mode != Mode::Keys || g.kind == Kind::Keys)
            .map(|g| Group {
                rows: g.rows.iter().filter(|r| !r.home).cloned().collect(),
                ..g.clone()
            })
            .filter(|g| !g.rows.is_empty())
            .collect();
        // Tools' and Check's flows in progress are a group of their own after the others.
        if matches!(mode, Mode::Tools | Mode::Check) {
            let mut flows = Vec::new();
            for g in &mut page {
                let (flow, rest): (Vec<_>, Vec<_>) = g.rows.drain(..).partition(|r| r.flow);
                g.rows = rest;
                flows.extend(flow);
            }
            page.retain(|g| !g.rows.is_empty());
            if !flows.is_empty() {
                let label = self.progress_label.clone();
                let at = page.iter().position(|g| g.band).unwrap_or(page.len());
                page.insert(
                    at,
                    Group {
                        kind: Kind::Progress,
                        band: false,
                        label: label.unwrap_or(Shown::plain("")),
                        rows: flows,
                    },
                );
            }
        }
        // Tools' files follow its wallets, Check's lead (`main`'s order of each page's groups).
        if let Some(files) = self.files.clone() {
            let at = match mode {
                Mode::Check => Some(0),
                Mode::Tools => Some(
                    page.iter()
                        .position(|g| matches!(g.kind, Kind::Progress | Kind::Waiting))
                        .unwrap_or(page.len()),
                ),
                _ => None,
            };
            if let Some(at) = at {
                page.insert(at, files);
            }
        }
        self.page = Some(page);
        self
    }

    /// The same pane with the row whose press is `open` marked as the one whose details stand
    /// open in the page's second pane (`SessionRow::selected`).
    pub fn selecting(mut self, open: &A) -> Self
    where
        A: PartialEq,
    {
        let mark = |groups: &mut Vec<Group<'s, A>>| {
            for r in groups.iter_mut().flat_map(|g| g.rows.iter_mut()) {
                r.selected = r.press == *open || r.open.as_ref() == Some(open);
            }
        };
        mark(&mut self.groups);
        if let Some(page) = self.page.as_mut() {
            mark(page);
        }
        self
    }

    /// The same pane with the marks a page's owner gives its rows, by each row's press
    /// (`docs/SESSION-PANE.md` §2, Vaults' mode): the text at the row's end (`trailing`), and
    /// where a button is given it, the button under the row's lines, the row's own press moving
    /// to its chevron (`open`). A row `mark` gives nothing keeps what it has; the compact box's
    /// rows are not marked.
    pub fn marking(mut self, mark: impl Fn(&A) -> Option<RowMark<'s, A>>) -> Self
    where
        A: Clone,
    {
        let put = |groups: &mut Vec<Group<'s, A>>| {
            for r in groups.iter_mut().flat_map(|g| g.rows.iter_mut()) {
                let Some((trailing, button)) = mark(&r.press) else {
                    continue;
                };
                r.trailing = trailing;
                if let Some(button) = button {
                    r.button = Some(button);
                    r.open = Some(r.press.clone());
                }
            }
        };
        put(&mut self.groups);
        if let Some(page) = self.page.as_mut() {
            put(page);
        }
        self
    }

    /// The groups beside a page: its mode's, or every group.
    fn page_groups(&self) -> &[Group<'s, A>] {
        self.page.as_deref().unwrap_or(&self.groups)
    }

    /// Every row of the card's groups, in order: what a test of a fill reads.
    pub fn rows(&self) -> impl Iterator<Item = &SessionRow<'s, A>> {
        self.groups.iter().flat_map(|g| g.rows.iter())
    }

    /// Whether the pane beside a page holds more than one row: a page's one column draws it for
    /// the choice among them, and not where there is none to make.
    pub fn offers_choice(&self) -> bool {
        self.page_groups()
            .iter()
            .map(|g| g.rows.len())
            .sum::<usize>()
            > 1
    }

    /// Whether a scan stands in the pane's place.
    pub fn has_scan(&self) -> bool {
        self.scan.is_some()
    }

    /// The same pane with each press (a row's, and the one its details open) taken to `B`: the
    /// frame fills a page with the session owner's pane in the page's own press. The pane the
    /// session owner builds holds no scan (a scan is a page's own); a scan is dropped here.
    pub fn map<B>(self, lift: fn(A) -> B) -> SessionPaneModel<'s, B> {
        debug_assert!(self.scan.is_none(), "a pane that is mapped holds no scan");
        SessionPaneModel {
            heading: self.heading,
            none: self.none,
            in_bar: self.in_bar,
            groups: self
                .groups
                .into_iter()
                .map(|g| group_map(g, lift))
                .collect(),
            files: self.files.map(|g| group_map(g, lift)),
            progress_label: self.progress_label,
            page: self
                .page
                .map(|page| page.into_iter().map(|g| group_map(g, lift)).collect()),
            scan: None,
            compact: self.compact.map(|c| Compact {
                rows: c.rows.into_iter().map(|r| row_map(r, lift)).collect(),
                keys: c.keys.into_iter().map(|r| row_map(r, lift)).collect(),
                all: c.all.map(|r| row_map(r, lift)),
            }),
            scroll: self.scroll,
            band_scroll: self.band_scroll,
            box_scroll: self.box_scroll,
        }
    }

    fn gap(&self) -> f32 {
        if self.in_bar { 0.0 } else { HOME_CARD_GAP }
    }
}

/// A group with each press taken to `B` ([`SessionPaneModel::map`]).
fn group_map<'s, A, B>(g: Group<'s, A>, lift: fn(A) -> B) -> Group<'s, B> {
    Group {
        kind: g.kind,
        label: g.label,
        rows: g.rows.into_iter().map(|r| row_map(r, lift)).collect(),
        band: g.band,
    }
}

/// A row with each press taken to `B`.
fn row_map<'s, A, B>(r: SessionRow<'s, A>, lift: fn(A) -> B) -> SessionRow<'s, B> {
    SessionRow {
        icon: r.icon,
        head: r.head,
        sub: r.sub,
        trailing: r.trailing,
        accent: r.accent,
        press: lift(r.press),
        button: r.button.map(|(label, offered)| {
            (
                label,
                match offered {
                    Offered::Yes(a) => Offered::Yes(lift(a)),
                    Offered::Refused(a, d) => Offered::Refused(lift(a), d),
                    Offered::No => Offered::No,
                },
            )
        }),
        wrap: r.wrap,
        selected: r.selected,
        scanned: r.scanned,
        open: r.open.map(lift),
        home: r.home,
        flow: r.flow,
    }
}

// ---- rows ----

/// Where a row's text starts, from the row's left edge.
fn text_dx() -> f32 {
    LIST_PAD + ICON_SMALL + LIST_PAD
}

/// The type of the small text at a row's end: Label Medium on the row a scan brought in (the
/// mark), Body Medium otherwise.
fn trailing_face<A>(r: &SessionRow<'_, A>) -> TypeRole {
    if r.scanned.is_some() { LABEL_M } else { BODY_M }
}

/// The width a row's lines have in a row `w` wide, the chevron and the small text at its end
/// taken off.
fn text_room<A: Pressed>(ui: &Ui<'_, A>, w: f32, r: &SessionRow<'_, A>) -> f32 {
    let mut right = w - LIST_PAD;
    if r.chevron() {
        right -= ICON_SMALL + GRID;
    }
    if !r.trailing.as_str().is_empty() {
        right -= ui.measure_as(trailing_face(r), r.trailing.as_str()) + GRID;
    }
    (right - text_dx()).max(0.0)
}

fn sub_lines<A: Pressed>(ui: &Ui<'_, A>, w: f32, r: &SessionRow<'_, A>) -> usize {
    if r.sub.as_str().is_empty() {
        0
    } else if r.wrap {
        ui.wrap_lines_as(BODY_M, r.sub.as_str(), text_room(ui, w, r))
    } else {
        1
    }
}

fn row_h<A: Pressed>(ui: &Ui<'_, A>, w: f32, r: &SessionRow<'_, A>) -> f32 {
    let base = match sub_lines(ui, w, r) {
        0 => LIST_1,
        n => LIST_2 + (n - 1) as f32 * ui.line_as(BODY_M),
    };
    base + r.button.as_ref().map_or(0.0, |_| GRID + BUTTON_H)
}

/// The height of `rows` in a list `w` wide, the padding over and under them counted.
pub fn rows_h<'a, 's: 'a, A: Pressed + 'a>(
    ui: &Ui<'_, A>,
    w: f32,
    rows: impl IntoIterator<Item = &'a SessionRow<'s, A>>,
) -> f32 {
    rows.into_iter().map(|r| row_h(ui, w, r)).sum::<f32>() + 2.0 * GAP_SMALL
}

/// `rows` from the top of a list at `(x, y)`, `w` wide: the rows alone.
pub fn list_rows<'a, 's: 'a, A: Pressed + 'a>(
    ui: &mut Ui<'_, A>,
    (x, y): (f32, f32),
    w: f32,
    rows: impl IntoIterator<Item = &'a SessionRow<'s, A>>,
) {
    let mut cy = y + GAP_SMALL;
    let text_x = x + text_dx();
    let chevron_x = x + w - LIST_PAD - ICON_SMALL;
    for r in rows {
        let rh = row_h(ui, w, r);
        if r.scanned.is_some() {
            // What a scan brought in, in tertiary container (Material 3's color roles: tertiary,
            // for an element given heightened attention), over the selected row's secondary.
            ui.fill(
                x + GAP_SMALL,
                cy,
                w - 2.0 * GAP_SMALL,
                rh,
                SHAPE_M,
                Role::TertiaryContainer,
            );
        } else if r.selected {
            // Material 3's selected list row.
            ui.fill(
                x + GAP_SMALL,
                cy,
                w - 2.0 * GAP_SMALL,
                rh,
                SHAPE_M,
                Role::SecondaryContainer,
            );
        }
        // A row with a button is not a press, but for what opens it (`open`): the button is,
        // drawn after it and so on top.
        let pressed = if r.button.is_none() {
            Some(r.press.clone())
        } else {
            r.open.clone()
        };
        if let Some(press) = pressed {
            ui.press(
                Shape::new(x + GAP_SMALL, cy, w - 2.0 * GAP_SMALL, rh, SHAPE_M),
                Role::OnSurface.paint(),
                press,
            );
        }
        draw_row(ui, (x, cy, w, rh), (text_x, chevron_x), r);
        if let Some(landing) = r.scanned {
            // The pane scrolls so the row stands in view, once for each landing; no press of the
            // row takes the focus.
            let first = ui.hits_so_far();
            ui.bring((x + GAP_SMALL, cy, w - 2.0 * GAP_SMALL, rh), first, landing);
        }
        cy += rh;
    }
}

/// One row, `rh` high at `(x, cy)`: icon, lines, then the chevron and the small text at its
/// end, or the one button under the lines.
fn draw_row<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, cy, w, rh): (f32, f32, f32, f32),
    (text_x, chevron_x): (f32, f32),
    r: &SessionRow<'_, A>,
) {
    let lines = sub_lines(ui, w, r);
    let line = ui.line_as(BODY_L);
    let sub_line = ui.line_as(BODY_M);
    let content = line + lines as f32 * sub_line;
    let boxed = if r.button.is_some() {
        rh - GRID - BUTTON_H
    } else {
        rh
    };
    let top = cy + (boxed - content) / 2.0;
    // On tertiary container the row's text takes its own role; its icon too (Material 3).
    let (on, on_variant) = if r.scanned.is_some() {
        (Role::OnTertiaryContainer, Role::OnTertiaryContainer)
    } else {
        (Role::OnSurface, Role::OnSurfaceVariant)
    };
    let tone = if r.icon == Glyph::Icon(Icon::Warning) {
        Role::Warning
    } else {
        on_variant
    };
    ui.icon(
        x + LIST_PAD,
        if r.wrap {
            // On the headline's own line: its centre, not the line's top.
            top + (line - ICON_SMALL) / 2.0
        } else {
            cy + (rh - ICON_SMALL) / 2.0
        },
        ICON_SMALL,
        r.icon,
        NAV_ICON + GAP_SMALL,
        tone,
    );
    let mut right = x + w - LIST_PAD;
    if r.chevron() {
        ui.icon(
            chevron_x,
            cy + (rh - ICON_SMALL) / 2.0,
            ICON_SMALL,
            Icon::ChevronRight,
            NAV_ICON + GAP_SMALL,
            Role::OnSurfaceVariant,
        );
        right = chevron_x - GRID;
    }
    if !r.trailing.as_str().is_empty() {
        let tone = if r.scanned.is_some() {
            on
        } else if r.accent {
            Role::Primary
        } else {
            Role::OnSurfaceVariant
        };
        let face = trailing_face(r);
        let tw = ui.measure_as(face, r.trailing.as_str());
        ui.showing(&r.trailing, |ui| {
            ui.text_right_as((right, cy, rh), face, tone, r.trailing.as_str());
        });
        right -= tw + GRID;
    }
    let room = (right - text_x).max(0.0);
    let head = ui.fit_as(BODY_L, r.head.as_str(), room);
    ui.showing(&r.head, |ui| {
        ui.text_mid_as((text_x, top, line), BODY_L, on, &head);
    });
    if lines > 0 {
        ui.showing(&r.sub, |ui| {
            if r.wrap {
                ui.wrap_as(
                    (text_x, top + line, room),
                    BODY_M,
                    on_variant,
                    r.sub.as_str(),
                );
            } else {
                let sub = ui.fit_as(BODY_M, r.sub.as_str(), room);
                ui.text_mid_as((text_x, top + line, sub_line), BODY_M, on_variant, &sub);
            }
        });
    }
    if let Some((label, offered)) = &r.button {
        ui.offered(offered, |ui, press, dimmed| {
            let look = if dimmed { Look::TonalOff } else { Look::Tonal };
            ui.button_offered(
                (text_x, top + content + GRID, None, BUTTON_H),
                label.as_str(),
                None,
                look,
                press,
            );
        });
    }
}

fn section_label<A: Pressed>(ui: &mut Ui<'_, A>, x: f32, y: f32, label: &Shown<'_>) {
    ui.showing(label, |ui| {
        ui.text_as(x, y, TITLE_S, Role::OnSurfaceVariant, label.as_str());
    });
}

/// The card's surface: raised at level 1, an outline in its place at High contrast.
fn card_surface<A: Pressed>(ui: &mut Ui<'_, A>, (x, y, w, h): (f32, f32, f32, f32)) {
    ui.shadow(x, y, w, h, SHAPE_M, ELEVATION_SHEET);
    ui.fill(x, y, w, h, SHAPE_M, Role::SurfaceContainerLow);
    if ui.theme.is_high_contrast() {
        ui.stroke(x, y, w, h, SHAPE_M, Role::Outline);
    }
}

// ---- the compact mode ----

/// How many of `keys` key rows (two lines each) the box shows: up to `cap`, and only as many as
/// `avail` holds besides the other rows' `rest_h`.
fn keys_fitting(avail: f32, rest_h: f32, keys: usize, cap: usize) -> usize {
    let room = ((avail - rest_h) / LIST_2).floor().max(0.0) as usize;
    keys.min(cap).min(room)
}

/// The surface of the compact box: a tinted, outlined, rounded container.
fn loaded_surface<A: Pressed>(ui: &mut Ui<'_, A>, (x, y, w, h): (f32, f32, f32, f32)) {
    ui.fill(x, y, w, h, SHAPE_M, Role::SurfaceContainerLow);
    ui.stroke(x, y, w, h, SHAPE_M, Role::OutlineVariant);
}

/// The height the compact box takes at `(w, window)`, as [`draw_compact`] draws it: none where it
/// has no row.
pub fn compact_height<A: Pressed>(
    m: &SessionPaneModel<'_, A>,
    ui: &mut Ui<'_, A>,
    w: f32,
    window: Option<f32>,
) -> f32 {
    if !m.has_compact() {
        return 0.0;
    }
    ui.measured(|ui| draw_compact(m, ui, (0.0, 0.0, w), window))
}

/// The compact box from `(x, y)`, `w` wide: its heading, then the rows (what needs the person)
/// and as many key rows as the room holds, then All keys, scrolling within itself where it holds
/// fewer than two rows' worth. `window` is the page's height where the box takes the room under
/// the fixed part (the page then scrolls the rest); without one the page scrolls as a whole and
/// the box shows up to the most keys. Returns the height it takes, none where it has no row.
pub fn draw_compact<A: Pressed>(
    m: &SessionPaneModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    window: Option<f32>,
) -> f32 {
    let Some(c) = m.compact.as_ref().filter(|_| m.has_compact()) else {
        return 0.0;
    };
    section_label(ui, x, y, &m.heading);
    let head = ui.line_as(TITLE_S) + GRID;
    let by = y + head;
    let rest_h = rows_h(ui, w, c.rows.iter().chain(c.all.iter()));
    // Without a window height the page scrolls as a whole: up to the most keys. With one, the
    // box's room runs to a margin above the foot.
    let avail = window.map_or(f32::INFINITY, |h| (h - by - MARGIN_WIDE).floor());
    let n = keys_fitting(avail, rest_h, c.keys.len(), HOME_BOX_KEYS);
    let all_h = rest_h + n as f32 * LIST_2;
    let rows: Vec<&SessionRow<'_, A>> = c
        .rows
        .iter()
        .chain(c.keys.iter().take(n))
        .chain(c.all.iter())
        .collect();
    if all_h <= avail || avail < HOME_BOX_MIN_ROWS * LIST_2 {
        let h = rows_h(ui, w, rows.iter().copied());
        loaded_surface(ui, (x, by, w, h));
        list_rows(ui, (x, by), w, rows.iter().copied());
        return head + h;
    }
    // Scrolls within itself: the surface stays, the rows move.
    loaded_surface(ui, (x, by, w, avail));
    let clip = ui.rect(x, by, w, avail);
    let mark = ui.presses_mark();
    let open = ui.region_open(Region::new(m.box_scroll, clip).moves());
    list_rows(ui, (x, by), w, rows.iter().copied());
    ui.clip_presses_since(mark, clip);
    ui.region_close(open, (all_h - avail).max(0.0));
    head + avail
}

// ---- columns ----

fn column_count(inner: f32) -> usize {
    (((inner + SPACER) / (SESSION_COL_MIN + SPACER)).floor() as usize).max(1)
}

fn column_w(inner: f32, n: usize) -> f32 {
    (inner - (n - 1) as f32 * SPACER) / n as f32
}

/// How the groups stand in the card: the groups of each column in order, `n` columns of at
/// least `SESSION_COL_MIN` across `inner`, each group whole and the next into the shortest
/// column. Returns the columns' groups, their width and their heights.
fn columns<A: Pressed>(
    ui: &Ui<'_, A>,
    inner: f32,
    groups: &[Group<'_, A>],
) -> (Vec<Vec<usize>>, f32, Vec<f32>) {
    let n = column_count(inner).min(groups.len().max(1));
    let col_w = column_w(inner, n);
    let label_h = ui.line_as(TITLE_S) + GRID;
    let mut cols: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut heights = vec![0.0_f32; n];
    for (i, g) in groups.iter().enumerate() {
        let c = (0..n)
            .min_by(|&a, &b| heights[a].total_cmp(&heights[b]))
            .unwrap_or(0);
        if !cols[c].is_empty() {
            heights[c] += SPACER;
        }
        heights[c] += label_h + rows_h(ui, col_w, &g.rows);
        cols[c].push(i);
    }
    (cols, col_w, heights)
}

// ---- the band ----

/// The groups with the band split off: the band is the last group, when there is one.
fn split<'g, 's, A>(groups: &'g [Group<'s, A>]) -> (&'g [Group<'s, A>], Option<&'g Group<'s, A>>) {
    match groups.split_last() {
        Some((last, rest)) if last.band => (rest, Some(last)),
        _ => (groups, None),
    }
}

/// How the band's rows stand: the rows of each column in order, the columns' width and the
/// height the rows take whole, label and padding included.
struct BandLayout {
    cols: Vec<Vec<usize>>,
    col_w: f32,
    need: f32,
}

fn band_layout<A: Pressed>(ui: &Ui<'_, A>, w: f32, g: &Group<'_, A>) -> BandLayout {
    let inner = w - 2.0 * PAD;
    let n = column_count(inner).min(g.rows.len()).max(1);
    let col_w = column_w(inner, n);
    let mut cols: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut heights = vec![0.0_f32; n];
    for (i, r) in g.rows.iter().enumerate() {
        let c = (0..n)
            .min_by(|&a, &b| heights[a].total_cmp(&heights[b]))
            .unwrap_or(0);
        heights[c] += row_h(ui, col_w, r);
        cols[c].push(i);
    }
    let tallest = heights.iter().copied().fold(0.0, f32::max);
    let need = GRID + ui.line_as(TITLE_S) + GRID + tallest + 2.0 * GAP_SMALL;
    BandLayout { cols, col_w, need }
}

/// The height the band takes in a pane `pane_h` tall: all it needs, or a third of the pane, but
/// never less than its label and one row.
fn band_shown_h<A: Pressed>(ui: &Ui<'_, A>, need: f32, pane_h: f32) -> f32 {
    let least = GRID + ui.line_as(TITLE_S) + GRID + LIST_2 + 2.0 * GAP_SMALL;
    need.min((pane_h * SESSION_BAND_SHARE).max(least))
}

/// The band at `(x, y)`, `w` wide and `h` tall: the hairline across the card, the heading, then
/// the rows in columns, scrolling within where `h` cuts them.
fn draw_band<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w, h): (f32, f32, f32, f32),
    scroll: Anchor,
    g: &Group<'_, A>,
    lay: &BandLayout,
) {
    ui.rule(x, y, w, Role::OutlineVariant);
    let top = y + GRID;
    section_label(ui, x + PAD + LIST_PAD, top, &g.label);
    let rows_y = top + ui.line_as(TITLE_S) + GRID;
    let view = (y + h - rows_y).max(0.0);
    let clip = ui.rect(x, rows_y, w, view);
    let mark = ui.presses_mark();
    let open = ui.region_open(
        Region::new(scroll, clip)
            .on(Role::SurfaceContainerLow)
            .fades_into(Role::SurfaceContainerLow),
    );
    let mut colx = x + PAD;
    let mut tallest = 0.0_f32;
    for c in &lay.cols {
        let rows = || c.iter().map(|&i| &g.rows[i]);
        list_rows(ui, (colx, rows_y), lay.col_w, rows());
        tallest = tallest.max(rows_h(ui, lay.col_w, rows()));
        colx += lay.col_w + SPACER;
    }
    ui.clip_presses_since(mark, clip);
    ui.region_close(open, (tallest - view).max(0.0));
}

// ---- the card ----

/// The card as measured: where its parts stand, read once for the height and for the drawing.
struct Card<'g, 's, A> {
    gap: f32,
    rest: &'g [Group<'s, A>],
    cols: Vec<Vec<usize>>,
    col_w: f32,
    band: Option<(&'g Group<'s, A>, BandLayout, f32)>,
    head: f32,
    body: f32,
    tallest: f32,
    scrolls: bool,
    card_h: f32,
    cw: f32,
}

/// Measures the card in `w`, `y` from the top of a window `window` tall (none: as tall as its
/// groups): its heading, the groups in as many columns as fit, the band at its foot.
fn card_layout<'g, 's, A: Pressed>(
    m: &'g SessionPaneModel<'s, A>,
    ui: &Ui<'_, A>,
    (y, w): (f32, f32),
    window: Option<f32>,
) -> Card<'g, 's, A> {
    let cw = w.min(COLUMN_MAX);
    let gap = m.gap();
    let head = PAD + ui.line_as(HOME_CARD_HEAD) + GRID;
    let (rest, band_group) = split(&m.groups);
    let (cols, col_w, heights) = columns(ui, cw - 2.0 * PAD, rest);
    let tallest = heights.iter().copied().fold(0.0, f32::max);
    let tail = if band_group.is_some() { 0.0 } else { GRID };
    let band_lay = band_group.map(|g| band_layout(ui, cw, g));
    let need = band_lay.as_ref().map_or(0.0, |l| l.need);
    let none_h = ui.line_as(BODY_L) + PAD;
    let content = if m.groups.is_empty() { none_h } else { tallest };
    let natural = head + content + need + tail;
    let room = window.map(|h| (h - (y + gap) - MARGIN_WIDE).floor());
    let pane_h = room.map_or(natural, |r| r.min(natural));
    // The band is held to its share only where the card does not stand whole.
    let shown = match room {
        Some(r) if natural > r => band_shown_h(ui, need, r),
        _ => need,
    };
    let avail = pane_h - head - shown - tail;
    let scrolls = !rest.is_empty() && tallest > avail && avail >= HOME_BOX_MIN_ROWS * LIST_2;
    let body = if scrolls { avail } else { content };
    let band_h = shown.min(need);
    Card {
        gap,
        rest,
        cols,
        col_w,
        band: band_group.zip(band_lay).map(|(g, lay)| (g, lay, band_h)),
        head,
        body,
        tallest,
        scrolls,
        card_h: head + body + band_h + tail,
        cw,
    }
}

/// The height the card takes in `w`, with the gap over it, read from its groups without drawing
/// them. A scan in the pane's place is not counted: the
/// card's own height is what it reads.
pub fn height<A: Pressed>(m: &SessionPaneModel<'_, A>, ui: &Ui<'_, A>, w: f32) -> f32 {
    let c = card_layout(m, ui, (0.0, w), None);
    c.gap + c.card_h
}

/// Draws the card whole from (x, y) in `w`: at most `COLUMN_MAX` wide and centred. Returns its
/// height with the gap.
pub fn draw<A: Pressed>(
    m: &SessionPaneModel<'_, A>,
    ui: &mut Ui<'_, A>,
    at: (f32, f32, f32),
) -> f32 {
    draw_in(m, ui, at, None)
}

/// [`draw`] in a window `window` tall: the card scrolls within itself, as one, the band and the
/// heading staying, where the window is short.
pub fn draw_in<A: Pressed>(
    m: &SessionPaneModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    window: Option<f32>,
) -> f32 {
    if let Some(scan) = &m.scan {
        return scan_block(scan, ui, (x, y, w), f32::INFINITY);
    }
    let c = card_layout(m, ui, (y, w), window);
    let cx = x + (w - c.cw) / 2.0;
    let top = y + c.gap;
    let rows_y = top + c.head;
    card_surface(ui, (cx, top, c.cw, c.card_h));
    ui.showing(&m.heading, |ui| {
        ui.text_as(
            cx + PAD + LIST_PAD,
            top + PAD,
            HOME_CARD_HEAD,
            Role::OnSurface,
            m.heading.as_str(),
        );
    });
    if m.groups.is_empty() {
        ui.text_as(
            cx + PAD + LIST_PAD,
            rows_y,
            BODY_L,
            Role::OnSurfaceVariant,
            m.none.as_str(),
        );
        return c.gap + c.card_h;
    }
    let draw_cols = |ui: &mut Ui<'_, A>| {
        let mut colx = cx + PAD;
        for col in &c.cols {
            let mut cy = rows_y;
            for &gi in col {
                let g = &c.rest[gi];
                section_label(ui, colx + LIST_PAD, cy, &g.label);
                cy += ui.line_as(TITLE_S) + GRID;
                list_rows(ui, (colx, cy), c.col_w, &g.rows);
                cy += rows_h(ui, c.col_w, &g.rows) + SPACER;
            }
            colx += c.col_w + SPACER;
        }
    };
    if c.scrolls {
        let clip = ui.rect(cx, rows_y, c.cw, c.body);
        let mark = ui.presses_mark();
        let open = ui.region_open(Region::new(m.scroll, clip));
        draw_cols(ui);
        ui.clip_presses_since(mark, clip);
        ui.region_close(open, (c.tallest - c.body).max(0.0));
    } else {
        draw_cols(ui);
    }
    if let Some((g, lay, shown)) = &c.band {
        draw_band(
            ui,
            (cx, rows_y + c.body, c.cw, *shown),
            m.band_scroll,
            g,
            lay,
        );
    }
    c.gap + c.card_h
}

// ---- the pane in a menu page's mode ----

/// The groups in the pane's width as one list: each group's small heading then its rows, whole.
fn page_groups_h<A: Pressed>(m: &SessionPaneModel<'_, A>, ui: &Ui<'_, A>, w: f32) -> f32 {
    let label_h = ui.line_as(TITLE_S) + GRID;
    split(m.page_groups())
        .0
        .iter()
        .map(|g| label_h + rows_h(ui, w - 2.0 * PAD, &g.rows))
        .sum()
}

/// The height the pane in a page's mode needs, `w` wide, to show everything it holds: the
/// level of a pair is the longer of this and the tile's.
pub fn page_content_h<A: Pressed>(m: &SessionPaneModel<'_, A>, ui: &mut Ui<'_, A>, w: f32) -> f32 {
    if let Some(scan) = &m.scan {
        return ui.measured(|ui| scan_content(scan, ui, (0.0, 0.0, w), f32::INFINITY));
    }
    let head = PAD + ui.line_as(TITLE_M) + GRID;
    let (_, band) = split(m.page_groups());
    let band_h = band.map_or(0.0, |g| band_layout(ui, w, g).need);
    let none_h = if m.page_groups().is_empty() {
        ui.line_as(BODY_L)
    } else {
        0.0
    };
    head + page_groups_h(m, ui, w) + none_h + band_h + PAD / 2.0
}

/// The anchor the scan in the pane's place is drawn under: the frame draws it as a sheet without
/// the scrim and the layer (`Ui::session_pane_box`).
pub use faraday_atoms::motion::PANE_SCAN;

/// The scan in the session pane's place, the box `(x, y, w, h)`: the pane's card with the scan
/// in it, a read card taller than the pane scrolling within it under `scroll`.
pub fn draw_scan<A: Pressed>(
    m: &ScanModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w, h): (f32, f32, f32, f32),
    scroll: Anchor,
) {
    card_surface(ui, (x, y, w, h));
    let clip = ui.rect(x, y, w, h);
    let mark = ui.presses_mark();
    let open = ui.region_open(
        Region::new(scroll, clip)
            .on(Role::SurfaceContainerLow)
            .fades_into(Role::SurfaceContainerLow),
    );
    let used = scan_content(m, ui, (x, y, w), h);
    ui.clip_presses_since(mark, clip);
    ui.region_close(open, (used - h).max(0.0));
}

/// The scan in the place the page's session pane stands in this frame, if one does: the title,
/// the picture or the read card, the page beside it live. Escape and Back are `close`, and where
/// a sheet was drawn over the page before this the scan lays that fact under `covered`, for the
/// scan feature to end by. Returns false where the page stood no pane (the scan then stands in
/// its sheet).
pub fn draw_scan_beside<A: Pressed>(
    m: &ScanModel<'_, A>,
    ui: &mut Ui<'_, A>,
    scroll: Anchor,
    close: A,
    covered: (Anchor, fn(Laid) -> A),
) -> bool {
    let Some(at) = ui.session_pane_box() else {
        return false;
    };
    let free = !ui.sheets_drawn();
    ui.laid(covered.0, Laid::Room(free), covered.1);
    // Under a sheet the scan stands aside: its own Cancel and Escape are the sheet's to answer
    // for, and the update ends the scan on the fact laid above.
    if free {
        ui.close(Close::Press(close));
        draw_scan(m, ui, at, scroll);
    }
    true
}

/// The pane in a page's mode in the box `(x, y, w, h)`: the heading, the groups scrolling
/// within where `h` cuts them, and the band at its foot with its own scroll. A scan stands in
/// its place, a read card taller than the pane scrolling as the groups do.
pub fn draw_page<A: Pressed>(
    m: &SessionPaneModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w, h): (f32, f32, f32, f32),
) {
    card_surface(ui, (x, y, w, h));
    if let Some(scan) = &m.scan {
        let clip = ui.rect(x, y, w, h);
        let mark = ui.presses_mark();
        let open = ui.region_open(
            Region::new(m.scroll, clip)
                .on(Role::SurfaceContainerLow)
                .fades_into(Role::SurfaceContainerLow),
        );
        let used = scan_content(scan, ui, (x, y, w), h);
        ui.clip_presses_since(mark, clip);
        ui.region_close(open, (used - h).max(0.0));
        return;
    }
    let head_h = ui.line_as(TITLE_M) + GRID;
    ui.showing(&m.heading, |ui| {
        ui.text_as(
            x + PAD + LIST_PAD,
            y + PAD,
            TITLE_M,
            Role::OnSurface,
            m.heading.as_str(),
        );
    });
    let top = y + PAD + head_h;
    let (rest, band) = split(m.page_groups());
    let band = band.map(|g| (g, band_layout(ui, w, g)));
    let shown = band
        .as_ref()
        .map_or(0.0, |(_, lay)| band_shown_h(ui, lay.need, h).min(lay.need));
    let view = if band.is_some() {
        (h - (top - y) - shown).max(0.0)
    } else {
        (h - (top - y) - PAD).max(0.0)
    };
    let clip = ui.rect(x, top, w, view);
    let total = page_groups_h(m, ui, w);
    let mark = ui.presses_mark();
    let open = ui.region_open(
        Region::new(m.scroll, clip)
            .on(Role::SurfaceContainerLow)
            .fades_into(Role::SurfaceContainerLow),
    );
    // What the pane holds nothing of is said in the middle of it (DESIGN §4.14).
    if m.page_groups().is_empty() {
        ui.text_mid_as(
            (x + PAD + LIST_PAD, top, view),
            BODY_L,
            Role::OnSurfaceVariant,
            m.none.as_str(),
        );
    }
    let mut cy = top;
    for g in rest {
        section_label(ui, x + PAD + LIST_PAD, cy, &g.label);
        cy += ui.line_as(TITLE_S) + GRID;
        list_rows(ui, (x + PAD, cy), w - 2.0 * PAD, &g.rows);
        cy += rows_h(ui, w - 2.0 * PAD, &g.rows);
    }
    ui.clip_presses_since(mark, clip);
    ui.region_close(open, (total - view).max(0.0));
    if let Some((g, lay)) = &band {
        draw_band(ui, (x, y + h - shown, w, shown), m.band_scroll, g, lay);
    }
}

/// The pane in Files' mode in the box `(x, y, w, h)`: the surface and the heading as every mode
/// has them, and under the heading the page's content, `content` drawn at `(x, y, w)` in the
/// pane's padding and returning its height, scrolling within the pane under `scroll` where it is
/// taller (`docs/SESSION-PANE.md`, Files' mode). The pane holds none of the session's groups.
pub fn draw_files<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w, h): (f32, f32, f32, f32),
    (heading, scroll): (&Shown<'_>, Anchor),
    content: impl FnOnce(&mut Ui<'_, A>, (f32, f32, f32)) -> f32,
) {
    card_surface(ui, (x, y, w, h));
    ui.showing(heading, |ui| {
        ui.text_as(
            x + PAD + LIST_PAD,
            y + PAD,
            TITLE_M,
            Role::OnSurface,
            heading.as_str(),
        );
    });
    let top = y + PAD + ui.line_as(TITLE_M) + GRID;
    let view = (h - (top - y) - PAD).max(0.0);
    let clip = ui.rect(x, top, w, view);
    let mark = ui.presses_mark();
    let open = ui.region_open(
        Region::new(scroll, clip)
            .on(Role::SurfaceContainerLow)
            .fades_into(Role::SurfaceContainerLow),
    );
    let used = content(ui, (x + PAD, top, w - 2.0 * PAD));
    ui.clip_presses_since(mark, clip);
    ui.region_close(open, (used - view).max(0.0));
}

// ---- the scan in the pane ----

/// What the pane holds while it scans, in a card `w` wide with at most `room` of height: the
/// title, the camera's picture with its ways under it, or the read card with its ways. Returns
/// the height it takes.
fn scan_content<A: Pressed>(
    m: &ScanModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    room: f32,
) -> f32 {
    let (cx, cw) = (x + PAD + LIST_PAD, w - 2.0 * (PAD + LIST_PAD));
    let mut cy = y + PAD;
    ui.showing(&m.title, |ui| {
        cy += ui.wrap_as((cx, cy, cw), BODY_L, Role::OnSurface, m.title.as_str()) + GAP;
    });
    match &m.body {
        ScanBody::Read(read) => {
            // The card's lines stand on the title's and the buttons' edge.
            let at = (x + LIST_PAD, cy - PAD, w - 2.0 * LIST_PAD);
            cy = at.1 + content::draw(&read.card, ui, at);
            if !read.ways.items.is_empty() {
                cy += buttons::draw(&read.ways, ui, (cx, cy, cw)) + GAP;
            }
            cy += buttons::draw(&read.leaves, ui, (cx, cy, cw));
        }
        ScanBody::Camera(cam) => {
            let under = ui.button_height(BUTTON_H) + GAP + PAD;
            let h = (cw * SCAN_PANE_ASPECT).min((room - (cy - y) - under).max(SCAN_PANE_MIN_H));
            let fw = h / SCAN_PANE_ASPECT;
            let fx = cx + (cw - fw) / 2.0;
            viewfinder::draw(&cam.finder, ui, (fx, cy, fw, h));
            cy += h + GAP;
            cy += buttons::draw(&cam.ways, ui, (cx, cy, cw));
        }
    }
    cy + PAD - y
}

/// The card where the scan stands among a menu page's sections, as tall
/// as what it holds, its picture sized to at most `room` of height. Returns that height.
pub fn scan_block<A: Pressed>(
    m: &ScanModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    room: f32,
) -> f32 {
    let h = ui.measured(|ui| scan_content(m, ui, (x, y, w), room));
    card_surface(ui, (x, y, w, h));
    scan_content(m, ui, (x, y, w), room);
    h
}

// ---- the pick ----

/// What a pick row is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickKind {
    /// Something loaded the flow takes: a radio, ticked when `chosen`.
    Pick {
        /// The index chosen, if any.
        chosen: bool,
    },
    /// Something loaded a step that takes several uses: a checkbox.
    Tick {
        /// Whether ticked.
        ticked: bool,
    },
    /// A way to get what the flow takes (Add a key): no radio.
    WayIn,
    /// An item whose press leads on from it rather than chooses it: a chevron at the end.
    Opens,
}

/// One row of a pick: a Material single-choice list row, the chosen one in the secondary
/// container. Built by the presentation kernel's fill alone (`disallowed-methods`, 04 V32). A row
/// the pick refuses is `Offered::No`: it stays, dimmed, its reason as its line, and takes no
/// press; one the gate refuses is `Refused` and its press is answered with its note (04 V11).
pub struct PickRow<'s, A> {
    icon: Icon,
    head: Shown<'s>,
    line: Shown<'s>,
    kind: PickKind,
    offered: Offered<A>,
}

impl<'s, A> PickRow<'s, A> {
    /// A row: its icon, head and second line, what it is for and what a press on it does.
    #[must_use]
    pub fn new(
        icon: Icon,
        head: Shown<'s>,
        line: Shown<'s>,
        kind: PickKind,
        offered: Offered<A>,
    ) -> Self {
        PickRow {
            icon,
            head,
            line,
            kind,
            offered,
        }
    }

    /// The row's head.
    #[must_use]
    pub fn head(&self) -> &Shown<'s> {
        &self.head
    }

    /// The row's second line: the pane's, the flow's, or the reason the pick refuses it.
    #[must_use]
    pub fn line(&self) -> &Shown<'s> {
        &self.line
    }

    /// What a press on the row does.
    #[must_use]
    pub fn offered(&self) -> &Offered<A> {
        &self.offered
    }
}

/// A group of pick rows under its heading. Built by the fill alone (04 V32).
pub struct PickGroup<'s, A> {
    head: Shown<'s>,
    rows: Vec<PickRow<'s, A>>,
    /// The line in the rows' place when there are none.
    none: Option<Shown<'s>>,
}

impl<'s, A> PickGroup<'s, A> {
    /// The rows under their heading.
    #[must_use]
    pub fn new(head: Shown<'s>, rows: Vec<PickRow<'s, A>>) -> Self {
        PickGroup {
            head,
            rows,
            none: None,
        }
    }

    /// A group with nothing in it: its heading over the line that says so ("No cosigner's copy
    /// in Files"), drawn as the session pane says it holds nothing.
    #[must_use]
    pub fn empty(head: Shown<'s>, none: Shown<'s>) -> Self {
        PickGroup {
            head,
            rows: Vec::new(),
            none: Some(none),
        }
    }

    /// The group's rows.
    #[must_use]
    pub fn rows(&self) -> &[PickRow<'s, A>] {
        &self.rows
    }
}

fn pick_line_role(on: bool, dimmed: bool) -> Paint {
    if dimmed {
        Role::OnSurface.at(DISABLED_CONTENT)
    } else if on {
        Role::OnSecondaryContainer.paint()
    } else {
        Role::OnSurfaceVariant.paint()
    }
}

/// Draws a pick's groups from `y`, each under its heading, one under another: the pane's and
/// the narrow card's alike. Returns the height used.
pub fn draw_pick<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    groups: &[PickGroup<'_, A>],
) -> f32 {
    let mut cy = y;
    for g in groups {
        let h = ui.advance_as(LABEL_L, ICON_GLYPH + GAP);
        let text = ui.fit_as(LABEL_L, g.head.as_str(), w);
        ui.showing(&g.head, |ui| {
            ui.text_mid_as((x, cy, h), LABEL_L, Role::OnSurfaceVariant, &text);
        });
        cy += h;
        if let (true, Some(none)) = (g.rows.is_empty(), &g.none) {
            let laid = ui.wrapped_as(BODY_L, none.as_str(), w - LIST_PAD);
            ui.showing(none, |ui| {
                ui.draw_wrapped((x + LIST_PAD, cy), Role::OnSurfaceVariant.paint(), &laid);
            });
            cy += laid.h + GAP_SMALL;
        }
        for r in &g.rows {
            cy += ui.offered(&r.offered, |ui, press, dimmed| {
                pick_row(ui, (x, cy, w), r, (press, dimmed))
            }) + GAP_SMALL;
        }
    }
    cy - y
}

fn pick_row<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    r: &PickRow<'_, A>,
    (press, dimmed): (Option<A>, bool),
) -> f32 {
    let two = !r.line.as_str().is_empty();
    let radio = if matches!(r.kind, PickKind::Pick { .. } | PickKind::Tick { .. }) {
        ICON_GLYPH_BUTTON + GAP
    } else {
        0.0
    };
    let opens = r.kind == PickKind::Opens;
    let chevron = if opens { ROW_CHEVRON_ROOM } else { 0.0 };
    let room = w - LIST_PAD - chevron - (LIST_PAD + radio + ICON_GLYPH + GAP);
    // Both lines wrap, so a long head or verdict is read whole; each is broken once and drawn
    // from that.
    let head_laid = ui.wrapped_as(BODY_L, r.head.as_str(), room);
    let line_laid = two.then(|| ui.wrapped_as(BODY_M, r.line.as_str(), room));
    let (lh, vh) = (ui.line_as(BODY_L), ui.line_as(BODY_M));
    let head_lines = (head_laid.h / lh).round() as usize;
    let line_lines = line_laid
        .as_ref()
        .map_or(0, |l| (l.h / vh).round() as usize);
    let lines = head_laid.h + line_laid.as_ref().map_or(0.0, |l| l.h);
    let mut h = ui.row_height(
        if two { LIST_2 } else { LIST_1 },
        if two { lh + vh } else { lh },
        LIST_PAD_V,
    );
    if head_lines + line_lines > if two { 2 } else { 1 } {
        h = h.max(lines + 2.0 * LIST_PAD_V);
    }
    let on = matches!(
        r.kind,
        PickKind::Pick { chosen: true } | PickKind::Tick { ticked: true }
    );
    let ink = |role: Role| -> Paint {
        if dimmed {
            Role::OnSurface.at(DISABLED_CONTENT)
        } else if on {
            Role::OnSecondaryContainer.paint()
        } else {
            role.paint()
        }
    };
    let ground = if on {
        Role::SecondaryContainer
    } else {
        Role::SurfaceContainerHighest
    };
    ui.fill(x, y, w, h, SHAPE_S, ground);
    let mut tx = x + LIST_PAD;
    if let PickKind::Pick { chosen } = r.kind {
        let d = ICON_GLYPH_BUTTON / 2.0;
        let (cx, cy) = (tx + d, y + h / 2.0);
        ui.dot(cx, cy, d, ink(Role::OnSurfaceVariant));
        ui.dot(cx, cy, d - 2.0, ground);
        if chosen {
            ui.dot(cx, cy, d - PICK_RADIO_DOT_INSET, ink(Role::OnSurface));
        }
        tx += ICON_GLYPH_BUTTON + GAP;
    }
    if let PickKind::Tick { ticked } = r.kind {
        ui.checkbox(tx, y + (h - ICON_GLYPH_BUTTON) / 2.0, ticked, !dimmed);
        tx += ICON_GLYPH_BUTTON + GAP;
    }
    ui.icon(
        tx,
        y + (h - ICON_GLYPH) / 2.0,
        ICON_GLYPH,
        r.icon,
        ICON_GLYPH,
        ink(Role::OnSurfaceVariant),
    );
    tx += ICON_GLYPH + GAP;
    if opens {
        ui.row_chevron(x + w - LIST_PAD, y, h, ink(Role::OnSurfaceVariant));
    }
    let top = y + (h - lines) / 2.0;
    ui.showing(&r.head, |ui| {
        ui.draw_wrapped((tx, top), ink(Role::OnSurface), &head_laid);
    });
    if let Some(laid) = &line_laid {
        let tone = pick_line_role(on, dimmed);
        ui.showing(&r.line, |ui| {
            ui.draw_wrapped((tx, top + head_laid.h), tone, laid);
        });
    }
    // A row not offered takes no press: nothing is registered for it.
    if let Some(press) = press {
        ui.press_box(x, y, w, h, press);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, frame};

    fn row(head: &'static str, n: u8) -> SessionRow<'static, P> {
        SessionRow {
            icon: Glyph::Icon(Icon::Keys),
            head: Shown::plain(head),
            sub: Shown::plain("a line"),
            trailing: Shown::plain(""),
            accent: false,
            press: P(n),
            button: None,
            wrap: false,
            selected: false,
            scanned: None,
            open: None,
            home: false,
            flow: false,
        }
    }

    fn group(
        label: &'static str,
        rows: Vec<SessionRow<'static, P>>,
        band: bool,
    ) -> Group<'static, P> {
        Group {
            kind: if band { Kind::Waiting } else { Kind::Keys },
            label: Shown::plain(label),
            rows,
            band,
        }
    }

    fn pane(groups: Vec<Group<'static, P>>) -> SessionPaneModel<'static, P> {
        SessionPaneModel::empty(
            Shown::plain("This session"),
            Shown::plain("Nothing loaded"),
            false,
        )
        .holding(groups)
    }

    /// Invariant: The pane beside a page shows that page's mode: Home's card keeps every group, a page drops Home's jobs, and Wallets also drops the wallets it already lists.
    /// Regression: The backup job shown beside every page, or Wallets listing its wallets twice.
    /// Owner: kit
    #[test]
    fn a_page_mode_keeps_only_its_groups() {
        let keys = group("Keys", vec![row("key", 1)], false);
        let wallets = Group {
            kind: Kind::Wallets,
            ..group("Wallets", vec![row("wallet", 2)], false)
        };
        let job = SessionRow {
            home: true,
            flow: false,
            ..row("backup", 3)
        };
        let waiting = group("Waiting", vec![job, row("signing", 4)], true);
        let held = || pane(vec![keys.clone(), wallets.clone(), waiting.clone()]);
        let shape = |m: &SessionPaneModel<'static, P>| {
            m.page_groups()
                .iter()
                .map(|g| (g.kind, g.rows.len()))
                .collect::<Vec<_>>()
        };
        let home = held().in_mode(Mode::Home);
        assert_eq!(
            shape(&home),
            [(Kind::Keys, 1), (Kind::Wallets, 1), (Kind::Waiting, 2)]
        );
        assert_eq!(
            shape(&held().in_mode(Mode::Page)),
            [(Kind::Keys, 1), (Kind::Wallets, 1), (Kind::Waiting, 1)]
        );
        assert_eq!(
            shape(&held().in_mode(Mode::Wallets)),
            [(Kind::Keys, 1), (Kind::Waiting, 1)]
        );
        assert_eq!(
            home.groups.len(),
            held().in_mode(Mode::Wallets).groups.len()
        );
    }

    /// Invariant: A flow in progress is a row of the Waiting band after the jobs on Home and Wallets, and on Tools and Check a group of its own after the others, Files before it on Tools and first on Check; no mode that has none of them draws the group.
    /// Regression: The flows in progress stood in a group above the band on every page, where `main` has them in the band on Home and Wallets.
    /// Owner: kit
    #[test]
    fn flows_in_progress_stand_in_the_band_but_on_tools_and_check() {
        let keys = group("Keys", vec![row("key", 1)], false);
        let flow = SessionRow {
            flow: true,
            ..row("flow", 5)
        };
        let waiting = group("Waiting", vec![row("signing", 4), flow], true);
        let files = Group {
            kind: Kind::Files,
            ..group("Files", vec![row("file", 6)], false)
        };
        let held = || {
            pane(vec![keys.clone(), waiting.clone()])
                .with_files(files.clone())
                .with_progress_label(Shown::plain("In progress"))
        };
        let shape = |m: &SessionPaneModel<'static, P>| {
            m.page_groups()
                .iter()
                .map(|g| (g.kind, g.rows.len()))
                .collect::<Vec<_>>()
        };
        for mode in [Mode::Home, Mode::Wallets, Mode::Page, Mode::Vaults] {
            assert_eq!(
                shape(&held().in_mode(mode)),
                [(Kind::Keys, 1), (Kind::Waiting, 2)],
                "{mode:?}: the flow is a row of the band"
            );
        }
        assert_eq!(
            shape(&held().in_mode(Mode::Tools)),
            [
                (Kind::Keys, 1),
                (Kind::Files, 1),
                (Kind::Progress, 1),
                (Kind::Waiting, 1)
            ]
        );
        assert_eq!(
            shape(&held().in_mode(Mode::Check)),
            [
                (Kind::Files, 1),
                (Kind::Keys, 1),
                (Kind::Progress, 1),
                (Kind::Waiting, 1)
            ]
        );
    }

    /// Invariant: With nothing held the card is centred in the room, at most the menu page's width, and the height it reports is the height it drew.
    /// Regression: The next section drawn over the card, or the card off the page's column.
    /// Owner: kit
    #[test]
    fn the_empty_card_reports_the_height_it_takes() {
        let mut c = canvas(160);
        let mut drawn = 0.0;
        let mut said = 0.0;
        frame(&mut c, &at_rest(None), |ui| {
            let m = SessionPaneModel::<P>::empty(
                Shown::plain("This session"),
                Shown::plain("Nothing loaded"),
                false,
            );
            said = height(&m, ui, 400.0);
            drawn = draw(&m, ui, (0.0, 0.0, 400.0));
        });
        assert_eq!(drawn, said);
        assert!(drawn > 0.0);
    }

    /// Invariant: A card holding keys, wallets and what waits reports the height it drew, each row of it takes its own press, and the band's row takes one too.
    /// Regression: A group's rows drawn but not pressable, or the band left out of the card's height so the page under it overlaps.
    /// Owner: kit
    #[test]
    fn a_card_with_groups_reports_its_height_and_each_row_takes_a_press() {
        let mut c = canvas(160);
        let (mut drawn, mut said) = (0.0, 0.0);
        let out = frame(&mut c, &at_rest(None), |ui| {
            let m = pane(vec![
                group("Keys", vec![row("Savings", 1), row("Spending", 2)], false),
                group("Wallets", vec![row("Joint", 3)], false),
                group("Waiting", vec![row("Spend", 4)], true),
            ]);
            said = height(&m, ui, 700.0);
            drawn = draw(&m, ui, (0.0, 0.0, 700.0));
        });
        assert_eq!(drawn, said);
        let empty = {
            let mut e = 0.0;
            frame(&mut c, &at_rest(None), |ui| {
                e = height(&pane(Vec::new()), ui, 700.0);
            });
            e
        };
        assert!(drawn > empty);
        assert_eq!(out.hits.len(), 4);
    }

    /// Invariant: A row with a button draws the button under the row's lines with its own press, and the rest of the row keeps the row's open press; a row with a button and no open press has the button as its only press.
    /// Regression: The button's press replaced by the row's (Add a key opening the wallet), the row's open press lost, or a phone's row keeping a press beside its button.
    /// Owner: kit
    #[test]
    fn a_row_with_a_button_takes_the_button_and_its_open_press() {
        let hits = |open: Option<u8>| {
            let mut c = canvas(160);
            let out = frame(&mut c, &at_rest(None), |ui| {
                let mut r = row("Savings", 1);
                r.trailing = Shown::plain("Not saved");
                r.button = Some((Shown::plain("Save"), Offered::Yes(P(7))));
                r.open = open.map(P);
                let m = pane(vec![group("Keys", vec![r], false)]);
                draw(&m, ui, (0.0, 0.0, 700.0));
            });
            let mut pressed: Vec<u8> = out.hits.iter().map(|h| h.press.0).collect();
            pressed.sort_unstable();
            pressed
        };
        assert_eq!(hits(Some(9)), vec![7, 9]);
        assert_eq!(hits(None), vec![7]);
    }

    /// Invariant: A page's owner marks the pane's rows by their presses, beside a page as on the card: a row given a button draws it with its own press and keeps the row's press on the rest of it; a row given only a mark keeps its one press; a row given nothing is left as it was.
    /// Regression: Vaults' Save drawn under the wrong row, the row's own press lost under the button, or the marks given to the card but not to the rows beside the page.
    /// Owner: kit
    #[test]
    fn marked_rows_take_their_button_and_keep_their_press() {
        let hits = |mode: Option<crate::session_pane::Mode>| {
            let mut c = canvas(240);
            let out = frame(&mut c, &at_rest(None), |ui| {
                let m = pane(vec![group(
                    "Keys",
                    vec![row("Savings", 1), row("Spending", 2), row("Cold", 3)],
                    false,
                )]);
                let m = match mode {
                    Some(mode) => m.in_mode(mode),
                    None => m,
                };
                let m = m.marking(|p| match p.0 {
                    1 => Some((
                        Shown::plain("Not saved"),
                        Some((Shown::plain("Save"), Offered::Yes(P(7)))),
                    )),
                    2 => Some((Shown::plain("In a vault"), None)),
                    _ => None,
                });
                let marked: Vec<&str> = m.page_groups()[0]
                    .rows
                    .iter()
                    .map(|r| r.trailing.as_str())
                    .collect();
                assert_eq!(marked, vec!["Not saved", "In a vault", ""]);
                draw(&m, ui, (0.0, 0.0, 700.0));
            });
            let mut pressed: Vec<u8> = out.hits.iter().map(|h| h.press.0).collect();
            pressed.sort_unstable();
            pressed
        };
        assert_eq!(hits(None), vec![1, 2, 3, 7]);
        assert_eq!(
            hits(Some(crate::session_pane::Mode::Vaults)),
            vec![1, 2, 3, 7]
        );
    }

    /// Invariant: A button the gate refuses is drawn from its `Offered`, and a press on it still sends the button's press so the refusal is answered; a button not offered takes none.
    /// Regression: A refused button that takes no press (the person sees no answer), or one drawn enabled by a flag of the organism's own.
    /// Owner: kit
    #[test]
    fn a_refused_button_still_answers_its_press() {
        let hits = |offered: Offered<P>| {
            let mut c = canvas(160);
            let out = frame(&mut c, &at_rest(None), |ui| {
                let mut r = row("Savings", 1);
                r.button = Some((Shown::plain("Add a key"), offered));
                r.open = Some(P(9));
                let m = pane(vec![group("Wallets", vec![r], false)]);
                draw(&m, ui, (0.0, 0.0, 700.0));
            });
            let mut pressed: Vec<u8> = out.hits.iter().map(|h| h.press.0).collect();
            pressed.sort_unstable();
            pressed
        };
        assert_eq!(
            hits(Offered::Refused(P(7), faraday_atoms::Drawn::Dimmed)),
            vec![7, 9]
        );
        assert_eq!(hits(Offered::No), vec![9]);
    }

    /// Invariant: A pick row takes its press by what is offered: one offered or refused by the gate takes it (the refusal is answered with its note), one the pick refuses takes none.
    /// Regression: A row the step cannot take that still answers a press, or a row the gate refuses that swallows the press so no note says why.
    /// Owner: kit
    #[test]
    #[allow(
        clippy::disallowed_methods,
        reason = "V32: the test builds the rows the presentation kernel's fill builds"
    )]
    fn a_pick_row_takes_its_press_by_what_is_offered() {
        let mut c = canvas(160);
        let pick = |head: &'static str, offered: Offered<P>| {
            PickRow::new(
                Icon::Keys,
                Shown::plain(head),
                Shown::plain(""),
                PickKind::Pick { chosen: false },
                offered,
            )
        };
        let mut used = 0.0;
        let out = frame(&mut c, &at_rest(None), |ui| {
            let g = PickGroup::new(
                Shown::plain("Keys"),
                vec![
                    pick("Savings", Offered::Yes(P(1))),
                    pick("Old", Offered::No),
                    pick("Held", Offered::Refused(P(3), faraday_atoms::Drawn::Dimmed)),
                ],
            );
            used = draw_pick(ui, (0.0, 0.0, 400.0), &[g]);
        });
        assert!(used > 0.0);
        let pressed: Vec<u8> = out.hits.iter().map(|h| h.press.0).collect();
        assert_eq!(pressed, vec![1, 3]);
    }

    /// Invariant: The pane in a page's mode takes at least the height of its heading and its rows, more as groups are added.
    /// Regression: A pane that reports the same height whatever it holds, so a tile beside it is levelled to the wrong end.
    /// Owner: kit
    #[test]
    fn the_page_pane_needs_more_height_for_more_rows() {
        let mut c = canvas(160);
        let (mut few, mut many) = (0.0, 0.0);
        frame(&mut c, &at_rest(None), |ui| {
            few = page_content_h(
                &pane(vec![group("Keys", vec![row("A", 1)], false)]),
                ui,
                400.0,
            );
            many = page_content_h(
                &pane(vec![group(
                    "Keys",
                    vec![row("A", 1), row("B", 2), row("C", 3)],
                    false,
                )]),
                ui,
                400.0,
            );
        });
        assert!(many > few);
    }

    fn key_presses(window: f32) -> usize {
        let m = SessionPaneModel::<P>::empty(
            Shown::plain("Loaded"),
            Shown::plain("Nothing loaded"),
            false,
        )
        .compact(Vec::new(), (10..20).map(|n| row("Key", n)).collect(), None);
        let mut c = canvas(160);
        let out = frame(&mut c, &at_rest(None), |ui| {
            draw_compact(&m, ui, (0.0, 0.0, 400.0), Some(window));
        });
        out.hits.iter().filter(|h| h.press.0 >= 10).count()
    }

    /// Invariant: The box of what is loaded shows more key rows in a tall window than in a short one, and never every key it was given.
    /// Regression: The Pi's box of what is loaded running past the foot of the panel, or showing every key.
    /// Owner: kit
    #[test]
    fn the_box_shows_only_the_key_rows_the_room_holds() {
        let (tall, short) = (key_presses(1600.0), key_presses(150.0));
        assert!(tall > short, "{tall} {short}");
        assert!(tall < 10);
    }

    /// Invariant: The compact box reports the height it draws (the page places what stands under it by it), and has none where it holds no row.
    /// Regression: The lead or the search row drawn over the box, or an empty box drawn as a bare heading.
    /// Owner: kit
    #[test]
    fn the_compact_box_reports_the_height_it_draws_and_none_when_empty() {
        let held = SessionPaneModel::<P>::empty(Shown::plain("Loaded"), Shown::plain(""), false)
            .compact(
                vec![row("Backups", 1)],
                vec![row("Key", 2)],
                Some(row("All", 3)),
            );
        let none = SessionPaneModel::<P>::empty(Shown::plain("Loaded"), Shown::plain(""), false)
            .compact(Vec::new(), Vec::new(), None);
        let mut c = canvas(160);
        let (mut said, mut drawn, mut empty) = (0.0, 0.0, 1.0);
        frame(&mut c, &at_rest(None), |ui| {
            said = compact_height(&held, ui, 400.0, None);
            drawn = draw_compact(&held, ui, (0.0, 0.0, 400.0), None);
            empty = draw_compact(&none, ui, (0.0, 0.0, 400.0), None);
        });
        assert_eq!(said, drawn);
        assert!(drawn > 0.0);
        assert_eq!(empty, 0.0);
    }

    /// Invariant: A row marked as what a scan brought in keeps its press and, as its landing's number says, asks the runtime to bring it into view once for each landing; a pane with no marked row asks for none.
    /// Regression: The marked row was out of view in a pane that scrolls, so the person landed on a Home that showed nothing new.
    /// Owner: kit
    #[test]
    fn a_scanned_row_asks_to_be_brought_into_view_once_for_each_landing() {
        let brought = |scanned: Option<u32>| {
            let mut c = canvas(160);
            let out = frame(&mut c, &at_rest(None), |ui| {
                let mut r = row("Savings", 1);
                r.scanned = scanned;
                r.trailing = Shown::plain("Just scanned");
                let m = pane(vec![group("Wallets", vec![r, row("Other", 2)], false)]);
                draw(&m, ui, (0.0, 0.0, 700.0));
            });
            let mut pressed: Vec<u8> = out.hits.iter().map(|h| h.press.0).collect();
            pressed.sort_unstable();
            (out.bring.map(|b| b.serial), pressed)
        };
        assert_eq!(brought(Some(3)), (Some(3), vec![1, 2]));
        assert_eq!(brought(Some(4)).0, Some(4));
        assert_eq!(brought(None), (None, vec![1, 2]));
    }
}
