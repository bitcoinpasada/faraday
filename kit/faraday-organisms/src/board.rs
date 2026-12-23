//! The board organism (09 §3.3): the backup board, where a wallet's plan is arranged
//! (`docs/BACKUP-FLOW.md` §17 on `main`). Its model holds the fields of `main`'s board view: the
//! places each with paper and sticks, the vaults on a stick, the software, the list of what can be
//! placed, and the sheet (a menu or a question) the board has open. The press each control takes
//! is the app's: the organism draws and hands the press back.
//!
//! Three boxes nest, each in the colours of its kind (`docs/DESIGN.md` §4.17): a place, the stick
//! box in it, the vault box in that; Paper stands in the place beside the sticks. Each is a box
//! that takes a drop. A chip in one is a pill that is picked up by a press on its name, taken
//! off by its ×, opened by its dots, and toggled by its forms. On a wide window the places stand
//! in as many columns as the width holds and a place's boxes stand side by side; anywhere else
//! everything stands in one column, the list behind **Add**.

use faraday_atoms::button::Look;
use faraday_atoms::field::FieldModel;
use faraday_atoms::hits::Shape;
use faraday_atoms::{Glyph, Icon, Pressed, Shown, Ui};
use faraday_tokens::dims::{
    BOARD_ADD_STICK, BOARD_BOX_EDGE, BOARD_BOX_MIN, BOARD_CHIP_GAP, BOARD_DASH, BOARD_EDGE,
    BOARD_HEAD, BOARD_MARK, BOARD_MARK_STROKE, BOARD_MENU_RULE, BOARD_PAD, BOARD_PLACE_GAP,
    BOARD_PLACE_STRIPE, BOARD_PLACE_W, BOARD_STICK_EDGE, BOARD_STICK_HEAD, BOARD_STICK_PAD,
    BOARD_TAG, BOARD_VAULT_HEAD, BOARD_VAULT_PAD, BOARD_VAULT_STROKE, BOARD_ZONE_LABEL, BODY_S,
    GAP, GAP_SMALL, ICON_GLYPH_BUTTON, ICON_SMALL, LABEL_L, LABEL_M, LABEL_S, PAD, SHAPE_M,
    SHAPE_S, SPACER, TOUCH,
};
use faraday_tokens::palette::{Paint, Role};

/// How a chip reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipTone {
    /// A chip as it is.
    Plain,
    /// The chip held: the next press on a box puts it there.
    Held,
    /// A chip that cannot be picked up here.
    Dim,
    /// A chip that carries a warning.
    Warn,
}

/// One form of a chip on a zone: the way it is written, on or off.
pub struct FormModel<'s, A> {
    /// The text shown.
    pub label: Shown<'s>,
    /// Whether it is on.
    pub on: bool,
    /// What a press sends.
    pub press: A,
}

/// A chip: a thing of the plan.
pub struct ChipModel<'s, A> {
    /// The chip's name.
    pub name: Shown<'s>,
    /// Where it is kept, or how many, or what it holds (empty: none).
    pub line: Shown<'s>,
    /// The colour tone of the chip.
    pub tone: ChipTone,
    /// Picks it up.
    pub press: Option<A>,
    /// Takes it off its zone.
    pub off: Option<A>,
    /// Opens its menu.
    pub menu: Option<A>,
    /// The glyph before the name: the fingerprint before a seed, the passphrase glyph before a
    /// passphrase, the closed lock before a vault.
    pub glyph: Option<Icon>,
    /// A placed chip in a vault: the lock mark.
    pub locked: bool,
    /// A vault's chip whose sticks stand at more than one place: the link mark.
    pub linked: bool,
    /// Whether it is a vault's: its cross and its dots are a full touch target each.
    pub vault: bool,
    /// The key forms the chip offers.
    pub forms: Vec<FormModel<'s, A>>,
    /// What a vault holds, said before it is taken off, the Take off button's label and its press.
    pub asks: Option<(Shown<'s>, Shown<'s>, A)>,
    /// A vault's choice to keep a copy of the plan: its label, on or off, and its press.
    pub keeps: Option<KeepsModel<'s, A>>,
}

/// A checkbox row under a chip.
pub struct KeepsModel<'s, A> {
    /// The text shown.
    pub label: Shown<'s>,
    /// Whether it is on.
    pub on: bool,
    /// What a press sends.
    pub press: A,
}

/// A box that takes a drop, with the chips in it.
pub struct ZoneModel<'s, A> {
    /// The text shown.
    pub label: Shown<'s>,
    /// The chips placed in the box.
    pub chips: Vec<ChipModel<'s, A>>,
    /// What a press on the box does: puts the held chip there.
    pub drop: Option<A>,
    /// The box takes the chip held (or being dragged): edged in the accent.
    pub takes: bool,
}

/// A vault on a stick.
pub struct VaultModel<'s, A> {
    /// The head line.
    pub head: ChipModel<'s, A>,
    /// The band's line: "Vault 1 · sealed".
    pub sealed: Shown<'s>,
    /// The band's line where `sealed` does not fit.
    pub sealed_short: Shown<'s>,
    /// The box of chips the vault holds.
    pub inside: ZoneModel<'s, A>,
}

/// A stick at a place.
pub struct StickModel<'s, A> {
    /// The text shown.
    pub label: Shown<'s>,
    /// What a press to remove sends.
    pub remove: Option<A>,
    /// The vaults on the stick.
    pub vaults: Vec<VaultModel<'s, A>>,
    /// The box of files on the stick.
    pub files: ZoneModel<'s, A>,
}

/// A fact about what a place can do alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fact {
    /// Spends in the clear: a warning.
    Warns,
    /// Holds nothing that matters alone: good.
    Good,
    /// Neither.
    Neutral,
}

/// A place: its paper and its sticks.
pub struct PlaceModel<'s, A> {
    /// The place's name.
    pub name: Shown<'s>,
    /// What a press on the name sends, where the name can be typed (while a vault is open).
    pub rename: Option<A>,
    /// The name's field, under the header, while the name is being typed: the text field's box
    /// as its owner holds it.
    pub field: Option<FieldModel<'s, A>>,
    /// What a press to remove sends.
    pub remove: Option<A>,
    /// The box for what is kept on paper.
    pub paper: ZoneModel<'s, A>,
    /// The sticks kept at the place.
    pub sticks: Vec<StickModel<'s, A>>,
    /// The add stick, if any.
    pub add_stick: Option<(Shown<'s>, A)>,
    /// **+ stick** takes the chip held: drawn solid.
    pub add_takes: bool,
    /// What the place can do alone, each with its kind.
    pub facts: Vec<(Shown<'s>, Fact)>,
    /// What the place holds, asked of before it goes.
    pub asks: Option<(Shown<'s>, Shown<'s>, A)>,
}

/// The watch-only software's boxes.
pub struct SoftwareModel<'s, A> {
    /// The software's title.
    pub title: Shown<'s>,
    /// What a press to remove sends.
    pub remove: Option<A>,
    /// The box of what was scanned in.
    pub scanned: ZoneModel<'s, A>,
    /// The stick of public files, if any, and its head's label.
    pub stick: Option<(Shown<'s>, ZoneModel<'s, A>)>,
}

/// A head and the chips under it in the list.
pub struct GroupModel<'s, A> {
    /// The head line.
    pub head: Shown<'s>,
    /// The chips listed under the head.
    pub chips: Vec<ChipModel<'s, A>>,
}

/// A labelled button.
pub struct ButtonRow<'s, A> {
    /// The text shown.
    pub label: Shown<'s>,
    /// How it looks.
    pub look: Look,
    /// What a press sends.
    pub press: A,
}

/// A row of the open sheet: a title, a line, a choice, or a choice that is not offered and why.
pub enum SheetRow<'s, A> {
    /// A heading.
    Head(Shown<'s>),
    /// An item with its press.
    Item(Shown<'s>, A),
    /// An item that is off, with the reason.
    Off(Shown<'s>, Shown<'s>),
}

/// What the board has open over its boxes: a chip's menu or a question.
pub struct SheetModel<'s, A> {
    /// The sheet's title.
    pub title: Shown<'s>,
    /// The line of text.
    pub line: Shown<'s>,
    /// The rows of the sheet.
    pub rows: Vec<SheetRow<'s, A>>,
    /// The buttons at the foot of the sheet.
    pub buttons: Vec<ButtonRow<'s, A>>,
    /// What Back and Escape do while it is open: the press of its way out (04 §12.6.5, V29).
    pub close: A,
}

/// What the board gives the narrow column, where the list stands behind **Add**.
pub struct Narrow<'s, A> {
    /// **Add**, which opens the list.
    pub add: ButtonRow<'s, A>,
    /// The list is open in place of the boxes: its head, its way out's label and what a press on
    /// it sends.
    pub open: Option<(Shown<'s>, Shown<'s>, A)>,
}

/// The model. Its fields are those of `main`'s component, ported (09 §3.4).
pub struct BoardModel<'s, A> {
    /// The read-only board's buttons (the ready plans, the software, Customize backup).
    pub buttons: Vec<ButtonRow<'s, A>>,
    /// The sheet's anchor.
    pub sheet: Option<SheetModel<'s, A>>,
    /// The places the board shows.
    pub places: Vec<PlaceModel<'s, A>>,
    /// The add place, if any.
    pub add_place: Option<(Shown<'s>, A)>,
    /// The software, if any.
    pub software: Option<SoftwareModel<'s, A>>,
    /// The list of what can be placed, a group each.
    pub list: Vec<GroupModel<'s, A>>,
    /// What the narrow column has: **Add** and the list's sheet.
    pub narrow: Option<Box<Narrow<'s, A>>>,
    /// The plan's checks, each a line of fact in its tone.
    pub checks: Vec<(Shown<'s>, Fact)>,
    /// What the plan keeps nowhere, or too much of, or alone.
    pub warnings: Vec<Shown<'s>>,
    /// A line of advice in the body's tone under the warnings, with its action's label and press
    /// (`docs/BACKUP-FLOW.md` §10.3, the passphrase line): it blocks nothing. Boxed: the board
    /// would otherwise size every page's model.
    pub advice: Option<Box<(Shown<'s>, Shown<'s>, A)>>,
    /// The line saying what a held chip is, to let it go.
    pub let_go: Option<(Shown<'s>, A)>,
}

/// What a kind of box is painted in: its fill, its edge and its text (`docs/DESIGN.md` §4.17;
/// the roles `docs/THEMES.md` §6 gives each).
#[derive(Clone, Copy)]
struct Paints {
    fill: Role,
    edge: Role,
    text: Role,
}

/// A place: neutral, its header band a step higher.
const PLACE: Paints = Paints {
    fill: Role::SurfaceContainerLow,
    edge: Role::Outline,
    text: Role::OnSurface,
};
/// A place's header band.
const PLACE_BAND: Role = Role::SurfaceContainerHigh;
/// A stick box: the highest surface.
const STICK: Paints = Paints {
    fill: Role::SurfaceContainerHighest,
    edge: Role::Outline,
    text: Role::OnSurfaceVariant,
};
/// A vault box: the primary family, its band solid in the edge's colour.
const VAULT: Paints = Paints {
    fill: Role::SurfaceContainerLowest,
    edge: Role::Primary,
    text: Role::OnPrimary,
};
/// Paper and Scanned in: the tertiary family.
const PAPER: Paints = Paints {
    fill: Role::SurfaceContainerLowest,
    edge: Role::Tertiary,
    text: Role::Tertiary,
};
/// The files box in a stick: the secondary family.
const FILES: Paints = Paints {
    fill: Role::SecondaryContainer,
    edge: Role::Secondary,
    text: Role::OnSecondaryContainer,
};

/// A chip's pill: its fill, its ink, its edge and the edge's width.
fn tone(t: ChipTone) -> (Role, Role, Role, f32) {
    match t {
        ChipTone::Plain => (Role::Surface, Role::OnSurface, Role::Outline, 1.0),
        ChipTone::Held => (
            Role::PrimaryContainer,
            Role::OnPrimaryContainer,
            Role::Primary,
            BOARD_EDGE,
        ),
        ChipTone::Dim => (
            Role::SurfaceContainerHigh,
            Role::OnSurfaceVariant,
            Role::OutlineVariant,
            1.0,
        ),
        ChipTone::Warn => (
            Role::Surface,
            Role::OnSurface,
            Role::Warning,
            BOARD_BOX_EDGE,
        ),
    }
}

/// The width of one of a chip's marks, `BOARD_PAD` each side.
const fn mark_w() -> f32 {
    BOARD_MARK + BOARD_PAD * 2.0
}

/// The width of a chip's dots, and of its cross: a vault's are a press target square each, as
/// Material's icon buttons are; any other chip's are a mark's.
fn side<A>(m: &ChipModel<'_, A>) -> f32 {
    if m.vault { TOUCH } else { mark_w() }
}

/// The room at a chip's right that its dots and its cross take presses in.
fn presses_w<A>(m: &ChipModel<'_, A>) -> f32 {
    let n = u8::from(m.off.is_some()) + u8::from(m.menu.is_some());
    side(m) * f32::from(n)
}

/// How far what stands left of a chip's cross may run over the empty side of the cross's part.
fn off_slack<A>(m: &ChipModel<'_, A>) -> f32 {
    if m.vault && m.off.is_some() {
        (side(m) - BOARD_MARK) / 2.0 - GAP_SMALL
    } else {
        0.0
    }
}

/// The room a chip's marks take at its right.
fn marks_room<A>(m: &ChipModel<'_, A>) -> f32 {
    let n = u8::from(m.tone == ChipTone::Warn) + u8::from(m.linked) + u8::from(m.locked);
    presses_w(m) - off_slack(m) + mark_w() * f32::from(n)
}

/// Where a chip's forms stand under its name, wrapped at `room`: each one's offset from the first
/// and its row, and how many rows they take.
fn form_rows<A: Pressed>(
    m: &ChipModel<'_, A>,
    ui: &Ui<'_, A>,
    room: f32,
) -> (Vec<(f32, f32)>, f32) {
    let mut at = Vec::new();
    let (mut fx, mut row) = (0.0_f32, 0.0_f32);
    for f in &m.forms {
        let fw = ui.chip_width(f.label.as_str()).min(room);
        if fx > 0.0 && fx + fw > room {
            fx = 0.0;
            row += 1.0;
        }
        at.push((fx, row));
        fx += fw + GAP_SMALL;
    }
    let rows = if at.is_empty() { 0.0 } else { row + 1.0 };
    (at, rows)
}

/// The room a chip's glyph takes before its name.
fn glyph_w<A>(m: &ChipModel<'_, A>) -> f32 {
    if m.glyph.is_some() {
        ICON_SMALL + BOARD_CHIP_GAP
    } else {
        0.0
    }
}

/// The height of a chip's name and the line under it, wrapped at `inner`.
fn text_h<A: Pressed>(m: &ChipModel<'_, A>, ui: &Ui<'_, A>, inner: f32) -> f32 {
    let sub = if m.line.as_str().is_empty() {
        0.0
    } else {
        ui.wrap_height_as(BODY_S, m.line.as_str(), inner)
    };
    ui.line_as(LABEL_L) + sub
}

/// A chip's width for its line, its row's height, and the height with its forms.
fn chip_size<A: Pressed>(m: &ChipModel<'_, A>, ui: &Ui<'_, A>, w: f32) -> (f32, f32, f32) {
    let inner = w - BOARD_PAD * 2.0 - glyph_w(m) - marks_room(m);
    let h = TOUCH.max(PAD + text_h(m, ui, inner));
    // A row of forms is a touch target tall, so each takes a full press.
    let (_, rows) = form_rows(m, ui, w - BOARD_PAD * 2.0);
    (inner, h, h + rows * TOUCH)
}

/// The width a chip is drawn at in a box `w` wide: as wide as its name and marks need, or the
/// box where it carries a line or forms under its name.
fn chip_nat<A: Pressed>(m: &ChipModel<'_, A>, ui: &Ui<'_, A>, w: f32) -> f32 {
    if !m.line.as_str().is_empty() || !m.forms.is_empty() {
        return w;
    }
    (BOARD_PAD * 2.0 + glyph_w(m) + ui.measure_as(LABEL_L, m.name.as_str()) + marks_room(m)).min(w)
}

/// A chip's marks from its right edge in: its dots after a thin rule, then its ×, in `ink`,
/// each its own press. Returns the x where they start.
fn marks<A: Pressed>(
    m: &ChipModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w, h): (f32, f32, f32, f32),
    ink: Role,
) -> f32 {
    let mut right = x + w;
    let side = side(m);
    if let Some(p) = &m.menu {
        right -= side;
        let rule: Paint = ink.into();
        ui.vrule(
            right,
            y + GAP_SMALL,
            h - GAP_SMALL * 2.0,
            rule.with_alpha(BOARD_MENU_RULE),
        );
        ui.icon(
            right,
            y + (h - side) / 2.0,
            side,
            Icon::Ellipsis,
            ICON_SMALL,
            ink,
        );
        ui.press(
            Shape::new(right, y, side, h, SHAPE_S),
            ink.into(),
            p.clone(),
        );
    }
    if let Some(p) = &m.off {
        right -= side;
        ui.cross(
            (right + side / 2.0, y + h / 2.0),
            BOARD_MARK,
            BOARD_MARK_STROKE,
            ink,
        );
        ui.press(
            Shape::new(right, y, side, h, SHAPE_S),
            ink.into(),
            p.clone(),
        );
        right += off_slack(m);
    }
    if m.tone == ChipTone::Warn {
        right -= mark_w();
        ui.icon(
            right,
            y + (h - mark_w()) / 2.0,
            mark_w(),
            Icon::Warning,
            ICON_SMALL,
            Role::Warning,
        );
    }
    if m.linked {
        right -= mark_w();
        link_mark(ui, (right, y, mark_w(), h), ink);
    }
    if m.locked {
        right -= mark_w();
        ui.icon(
            right,
            y + (h - mark_w()) / 2.0,
            mark_w(),
            Icon::Lock,
            ICON_SMALL,
            Role::Primary,
        );
    }
    right
}

/// The link mark in a cell: two links of a chain as stroked boxes, one across the other.
fn link_mark<A: Pressed>(ui: &mut Ui<'_, A>, (x, y, w, h): (f32, f32, f32, f32), _ink: Role) {
    let side = BOARD_MARK - BOARD_MARK_STROKE * 2.0;
    let (left, top) = (x + (w - BOARD_MARK) / 2.0, y + (h - BOARD_MARK) / 2.0);
    for k in [0.0_f32, 1.0] {
        let d = (BOARD_MARK - side) * k;
        ui.stroke_width(
            (left + d, top + (BOARD_MARK - side) - d, side, side),
            side / 2.0,
            BOARD_MARK_STROKE,
            Role::Primary,
        );
    }
}

/// A chip as a pill at (x, y), `w` wide. Returns its height.
fn chip<A: Pressed>(m: &ChipModel<'_, A>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
    let (bg, ink, edge, edge_w) = tone(m.tone);
    let (inner, h, _) = chip_size(m, ui, w);
    ui.fill(x, y, w, h, h / 2.0, bg);
    ui.stroke_width((x, y, w, h), h / 2.0, edge_w, edge);
    if let Some(p) = &m.press {
        ui.press(
            Shape::new(x, y, w - presses_w(m), h, h / 2.0),
            ink.into(),
            p.clone(),
        );
    }
    // The name and its line stand in the middle of the row.
    let ty = y + (h - text_h(m, ui, inner)) / 2.0;
    // A one-line slot beside the chip's buttons: fitted down toward Standard before it is cut
    // (`docs/TEXT-SIZE.md` §3).
    if let Some(g) = m.glyph {
        ui.icon(
            x + BOARD_PAD,
            ty + (ui.line_as(LABEL_L) - ICON_SMALL) / 2.0,
            ICON_SMALL,
            g,
            ICON_SMALL,
            ink,
        );
    }
    let name_x = x + BOARD_PAD + glyph_w(m);
    ui.showing(&m.name, |ui| {
        let at = (name_x, ty, ui.line_as(LABEL_L), inner);
        ui.text_fit_as(at, LABEL_L, ink, m.name.as_str());
    });
    line(ui, (name_x, ty + ui.line_as(LABEL_L), inner), ink, &m.line);
    marks(m, ui, (x, y, w, h), ink);
    if !m.forms.is_empty() {
        let room = w - BOARD_PAD * 2.0;
        let (at, _) = form_rows(m, ui, room);
        for (f, (dx, row)) in m.forms.iter().zip(at) {
            let (fg, back) = if f.on {
                (Role::OnPrimary, Role::Primary)
            } else {
                (Role::OnSurfaceVariant, Role::SurfaceContainerHigh)
            };
            ui.showing(&f.label, |ui| {
                ui.chip_press_in(
                    (x + BOARD_PAD + dx, y + h + row * TOUCH),
                    (room, TOUCH),
                    f.label.as_str(),
                    (fg.into(), back.into()),
                    Some(f.press.clone()),
                )
            });
        }
    }
    chip_size(m, ui, w).2
}

fn line<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    ink: Role,
    s: &Shown<'_>,
) -> f32 {
    if s.as_str().is_empty() {
        return 0.0;
    }
    ui.showing(s, |ui| ui.wrap_as((x, y, w), BODY_S, ink, s.as_str()))
}

fn extras<A: Pressed>(m: &ChipModel<'_, A>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
    let mut cy = y;
    if let Some((ask, label, press)) = &m.asks {
        cy += line(ui, (x + PAD, cy, w - PAD), Role::Warning, ask) + GAP_SMALL;
        cy += text_button(ui, (x + PAD, cy), label, press);
    }
    if let Some(k) = &m.keeps {
        let row = TOUCH;
        ui.press(
            Shape::new(x, cy, w, row, SHAPE_S),
            Role::OnSurface.into(),
            k.press.clone(),
        );
        ui.checkbox(x + PAD, cy + (row - ICON_GLYPH_BUTTON) / 2.0, k.on, true);
        ui.showing(&k.label, |ui| {
            ui.text_as(
                x + PAD + ICON_GLYPH_BUTTON + GAP,
                cy + (row - ui.line_as(LABEL_L)) / 2.0,
                LABEL_L,
                Role::OnSurface,
                k.label.as_str(),
            );
        });
        cy += row;
    }
    cy - y
}

fn buttons<A: Pressed>(
    rows: &[ButtonRow<'_, A>],
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let mut by = y;
    for b in rows {
        ui.showing(&b.label, |ui| {
            ui.button(
                x,
                by,
                Some(w),
                faraday_tokens::dims::BUTTON_H,
                b.label.as_str(),
                b.look,
                b.press.clone(),
            );
        });
        by += TOUCH + GAP_SMALL;
    }
    by - y
}

/// A button with a single press, as a text button. Returns its height.
fn text_button<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y): (f32, f32),
    label: &Shown<'_>,
    press: &A,
) -> f32 {
    ui.showing(label, |ui| {
        ui.text_button(x, y, label.as_str(), Look::Ghost, press.clone())
    });
    TOUCH
}

/// Where a box's chips stand, left to right and wrapping at `w`: each one's offset and width,
/// and the height of them all (a chip's where there are none).
fn flow<A: Pressed>(
    chips: &[ChipModel<'_, A>],
    ui: &Ui<'_, A>,
    w: f32,
) -> (Vec<(f32, f32, f32)>, f32) {
    let mut at = Vec::new();
    let (mut cx, mut cy, mut row) = (0.0_f32, 0.0_f32, 0.0_f32);
    for c in chips {
        let cw = chip_nat(c, ui, w);
        let ch = chip_size(c, ui, cw).2;
        if cx > 0.0 && cx + cw > w {
            cx = 0.0;
            cy += row + BOARD_CHIP_GAP;
            row = 0.0;
        }
        at.push((cx, cy, cw));
        cx += cw + BOARD_CHIP_GAP;
        row = row.max(ch);
    }
    (at, if chips.is_empty() { TOUCH } else { cy + row })
}

/// The edge of a box: its own, and the accent's where it takes the chip held.
fn edges<A: Pressed>(
    ui: &mut Ui<'_, A>,
    rect: (f32, f32, f32, f32),
    r: f32,
    (edge, width): (Role, f32),
    takes: bool,
) {
    ui.stroke_width(rect, r, width, edge);
    if takes {
        ui.stroke_width(rect, r, BOARD_EDGE, Role::Primary);
    }
}

/// The height of a zone's box `w` wide: its label row, its chips, `BOARD_PAD` round.
fn zone_h<A: Pressed>(m: &ZoneModel<'_, A>, ui: &Ui<'_, A>, w: f32) -> f32 {
    BOARD_PAD * 2.0 + BOARD_ZONE_LABEL + flow(&m.chips, ui, w - BOARD_PAD * 2.0).1
}

/// A zone: a box in the colours of its kind that takes a drop, its glyph and label, then its
/// chips. Drawn `h` tall (at least [`zone_h`]).
fn zone_box<A: Pressed>(
    m: &ZoneModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w, h): (f32, f32, f32, f32),
    paints: Paints,
    glyph: impl Into<Glyph>,
) {
    ui.fill(x, y, w, h, SHAPE_S, paints.fill);
    edges(
        ui,
        (x, y, w, h),
        SHAPE_S,
        (paints.edge, BOARD_BOX_EDGE),
        m.takes,
    );
    // The box's press first: of the hits under a point the last drawn wins, so a chip's own
    // presses, drawn after it, are the ones a press on a chip reaches.
    if let Some(p) = &m.drop {
        ui.press(
            Shape::new(x, y, w, h, SHAPE_S),
            paints.edge.into(),
            p.clone(),
        );
    }
    ui.icon(
        x + BOARD_PAD,
        y + BOARD_PAD,
        BOARD_ZONE_LABEL,
        glyph,
        BOARD_MARK,
        paints.text,
    );
    ui.showing(&m.label, |ui| {
        ui.text_mid_as(
            (
                x + BOARD_PAD + BOARD_ZONE_LABEL,
                y + BOARD_PAD,
                BOARD_ZONE_LABEL,
            ),
            LABEL_M,
            paints.text,
            m.label.as_str(),
        );
    });
    let top = y + BOARD_PAD + BOARD_ZONE_LABEL;
    let (at, _) = flow(&m.chips, ui, w - BOARD_PAD * 2.0);
    for (c, (dx, dy, cw)) in m.chips.iter().zip(at) {
        chip(c, ui, (x + BOARD_PAD + dx, top + dy, cw));
    }
}

/// The height of a vault box `w` wide: its band, then what it holds.
fn vault_h<A: Pressed>(v: &VaultModel<'_, A>, ui: &Ui<'_, A>, w: f32) -> f32 {
    let held = if v.inside.chips.is_empty() {
        0.0
    } else {
        BOARD_VAULT_PAD + flow(&v.inside.chips, ui, w - BOARD_VAULT_PAD * 2.0).1
    };
    BOARD_VAULT_HEAD + held + BOARD_VAULT_PAD
}

/// A vault: a box in the vault's colours under a solid band, which is the vault's chip: the
/// closed lock, "Vault n · sealed", its marks.
fn vault_box<A: Pressed>(
    v: &VaultModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w, h): (f32, f32, f32, f32),
) {
    ui.fill(x, y, w, h, SHAPE_S, VAULT.fill);
    edges(
        ui,
        (x, y, w, h),
        SHAPE_S,
        (VAULT.edge, BOARD_VAULT_STROKE),
        v.inside.takes,
    );
    if let Some(p) = &v.inside.drop {
        ui.press(
            Shape::new(x, y, w, h, SHAPE_S),
            VAULT.edge.into(),
            p.clone(),
        );
    }
    ui.fill(x, y, w, BOARD_VAULT_HEAD, SHAPE_S, VAULT.edge);
    ui.fill(
        x,
        y + BOARD_VAULT_HEAD / 2.0,
        w,
        BOARD_VAULT_HEAD / 2.0,
        0.0,
        VAULT.edge,
    );
    if let Some(p) = &v.head.press {
        ui.press(
            Shape::new(x, y, w - presses_w(&v.head), BOARD_VAULT_HEAD, SHAPE_S),
            VAULT.text.into(),
            p.clone(),
        );
    }
    ui.icon(
        x + BOARD_PAD,
        y + (BOARD_VAULT_HEAD - BOARD_ZONE_LABEL) / 2.0,
        BOARD_ZONE_LABEL,
        Icon::Lock,
        BOARD_MARK,
        VAULT.text,
    );
    let start = marks(&v.head, ui, (x, y, w, BOARD_VAULT_HEAD), VAULT.text);
    let room = start - (x + BOARD_PAD + BOARD_ZONE_LABEL + GAP_SMALL);
    let said = if ui.measure_as(LABEL_L, v.sealed.as_str()) <= room {
        &v.sealed
    } else {
        &v.sealed_short
    };
    ui.showing(said, |ui| {
        let at = (
            x + BOARD_PAD + BOARD_ZONE_LABEL + GAP_SMALL,
            y + (BOARD_VAULT_HEAD - ui.line_as(LABEL_L)) / 2.0,
            ui.line_as(LABEL_L),
            room,
        );
        ui.text_fit_as(at, LABEL_L, VAULT.text, said.as_str());
    });
    let (at, _) = flow(&v.inside.chips, ui, w - BOARD_VAULT_PAD * 2.0);
    for (c, (dx, dy, cw)) in v.inside.chips.iter().zip(at) {
        chip(
            c,
            ui,
            (
                x + BOARD_VAULT_PAD + dx,
                y + BOARD_VAULT_HEAD + BOARD_VAULT_PAD + dy,
                cw,
            ),
        );
    }
}

/// What a stick box draws: its label, its × if it has one, the files box and the vaults.
struct StickRef<'m, 's, A> {
    label: &'m Shown<'s>,
    remove: Option<&'m A>,
    files: &'m ZoneModel<'s, A>,
    vaults: &'m [VaultModel<'s, A>],
}

fn stick_ref<'m, 's, A>(m: &'m StickModel<'s, A>) -> StickRef<'m, 's, A> {
    StickRef {
        label: &m.label,
        remove: m.remove.as_ref(),
        files: &m.files,
        vaults: &m.vaults,
    }
}

/// The height of a stick box `w` wide.
fn stick_h<A: Pressed>(m: &StickRef<'_, '_, A>, ui: &Ui<'_, A>, w: f32) -> f32 {
    let iw = w - BOARD_STICK_PAD * 2.0;
    let head = if m.remove.is_some() {
        TOUCH
    } else {
        BOARD_STICK_HEAD
    };
    let mut h = BOARD_STICK_PAD + head + zone_h(m.files, ui, iw);
    for v in m.vaults {
        h += BOARD_STICK_PAD + vault_h(v, ui, iw);
    }
    h + BOARD_STICK_PAD
}

/// A stick: a box in the stick colours, its head (the stick glyph, "Stick n", its ×), the files
/// box and the vaults on it, drawn `h` tall. A press on the box outside the boxes in it keeps
/// the thing on the stick as a file.
fn stick_box<A: Pressed>(
    m: &StickRef<'_, '_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w, h): (f32, f32, f32, f32),
) {
    ui.fill(x, y, w, h, SHAPE_S, STICK.fill);
    edges(
        ui,
        (x, y, w, h),
        SHAPE_S,
        (STICK.edge, BOARD_STICK_EDGE),
        m.files.takes,
    );
    if let Some(p) = &m.files.drop {
        ui.press(
            Shape::new(x, y, w, h, SHAPE_S),
            STICK.edge.into(),
            p.clone(),
        );
    }
    let head = if m.remove.is_some() {
        TOUCH
    } else {
        BOARD_STICK_HEAD
    };
    let (ix, iw) = (x + BOARD_STICK_PAD, w - BOARD_STICK_PAD * 2.0);
    ui.icon(
        ix,
        y + BOARD_STICK_PAD + (head - BOARD_ZONE_LABEL) / 2.0,
        BOARD_ZONE_LABEL,
        Glyph::Stick,
        BOARD_MARK,
        STICK.text,
    );
    ui.showing(m.label, |ui| {
        ui.text_mid_as(
            (ix + BOARD_ZONE_LABEL + GAP_SMALL, y + BOARD_STICK_PAD, head),
            LABEL_M,
            STICK.text,
            m.label.as_str(),
        );
    });
    if let Some(p) = m.remove {
        let at = ix + iw - mark_w();
        ui.cross(
            (at + mark_w() / 2.0, y + BOARD_STICK_PAD + head / 2.0),
            BOARD_MARK,
            BOARD_MARK_STROKE,
            STICK.text,
        );
        ui.press(
            Shape::new(at, y + BOARD_STICK_PAD, mark_w(), head, SHAPE_S),
            STICK.text.into(),
            p.clone(),
        );
    }
    let mut cy = y + BOARD_STICK_PAD + head;
    let zh = zone_h(m.files, ui, iw);
    zone_box(m.files, ui, (ix, cy, iw, zh), FILES, Icon::File);
    cy += zh;
    for v in m.vaults {
        cy += BOARD_STICK_PAD;
        let vh = vault_h(v, ui, iw);
        vault_box(v, ui, (ix, cy, iw, vh));
        cy += vh;
    }
}

/// **+ stick** or **+ place**: a dashed box with its label alone, solid while a chip it takes is
/// held.
fn add_box<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w, h): (f32, f32, f32, f32),
    label: &Shown<'_>,
    press: &A,
    (paints, solid): (Paints, bool),
) {
    ui.fill(x, y, w, h, 0.0, paints.fill);
    if solid {
        ui.stroke_width((x, y, w, h), 0.0, BOARD_BOX_EDGE, paints.edge);
    } else {
        ui.stroke_dashed((x, y, w, h), BOARD_BOX_EDGE, BOARD_DASH, paints.edge);
    }
    ui.press(
        Shape::new(x, y, w, h, SHAPE_S),
        paints.text.into(),
        press.clone(),
    );
    ui.showing(label, |ui| {
        let tw = ui.measure_as(LABEL_M, label.as_str());
        ui.text_mid_as(
            (x + ((w - tw) / 2.0).max(0.0), y, h),
            LABEL_M,
            paints.text,
            label.as_str(),
        );
    });
}

/// A box of a place's body with its x, y, width and height.
type Laid = (Cell, f32, f32, f32, f32);

/// What stands in a place's body: a stick, **+ stick**, Paper.
#[derive(Clone, Copy)]
enum Cell {
    Stick(usize),
    Add,
    Paper,
}

/// Where a place's boxes stand in its body `iw` wide: each with its x, y, width and height, and
/// the body's height. On `wide` the sticks, **+ stick** and Paper share one row, the sticks and
/// Paper equally; where they would be narrower than `BOARD_BOX_MIN` Paper keeps that width and
/// the sticks wrap onto further lines at its left. A row is as tall as its tallest box, every
/// box drawn that tall. Anywhere else the boxes stand one under another.
fn place_cells<A: Pressed>(
    m: &PlaceModel<'_, A>,
    ui: &Ui<'_, A>,
    iw: f32,
    wide: bool,
) -> (Vec<Laid>, f32) {
    let g = BOARD_PAD;
    let n = m.sticks.len();
    let add = m.add_stick.is_some();
    let stick_h_of = |i: usize, w: f32| stick_h(&stick_ref(&m.sticks[i]), ui, w);
    let mut cells = Vec::new();
    if wide {
        let add_w = if add { BOARD_ADD_STICK + g } else { 0.0 };
        let eq = (iw - add_w - g * n as f32) / (n as f32 + 1.0);
        if eq >= BOARD_BOX_MIN {
            let mut h = zone_h(&m.paper, ui, eq).max(TOUCH);
            for i in 0..n {
                h = h.max(stick_h_of(i, eq));
            }
            let mut cx = 0.0;
            for i in 0..n {
                cells.push((Cell::Stick(i), cx, 0.0, eq, h));
                cx += eq + g;
            }
            if add {
                cells.push((Cell::Add, cx, 0.0, BOARD_ADD_STICK, h));
                cx += BOARD_ADD_STICK + g;
            }
            cells.push((Cell::Paper, cx, 0.0, eq, h));
            return (cells, h);
        }
        let region = iw - BOARD_BOX_MIN - g;
        if region >= BOARD_BOX_MIN {
            let mut items: Vec<Cell> = (0..n).map(Cell::Stick).collect();
            if add {
                items.push(Cell::Add);
            }
            let mut lines: Vec<Vec<Cell>> = Vec::new();
            let (mut cur, mut used) = (Vec::new(), 0.0_f32);
            for it in items {
                let need = if matches!(it, Cell::Add) {
                    BOARD_ADD_STICK
                } else {
                    BOARD_BOX_MIN
                };
                if !cur.is_empty() && used + g + need > region {
                    lines.push(std::mem::take(&mut cur));
                    used = need;
                } else {
                    used = if cur.is_empty() {
                        need
                    } else {
                        used + g + need
                    };
                }
                cur.push(it);
            }
            if !cur.is_empty() {
                lines.push(cur);
            }
            let mut y = 0.0;
            for line in &lines {
                let flex = line.iter().filter(|c| matches!(c, Cell::Stick(_))).count();
                let fixed =
                    line.iter().filter(|c| matches!(c, Cell::Add)).count() as f32 * BOARD_ADD_STICK;
                let w = if flex == 0 {
                    0.0
                } else {
                    (region - fixed - g * (line.len() as f32 - 1.0)) / flex as f32
                };
                let mut h = TOUCH;
                for c in line {
                    if let Cell::Stick(i) = c {
                        h = h.max(stick_h_of(*i, w));
                    }
                }
                let mut cx = 0.0;
                for c in line {
                    let cw = if matches!(c, Cell::Add) {
                        BOARD_ADD_STICK
                    } else {
                        w
                    };
                    cells.push((*c, cx, y, cw, h));
                    cx += cw + g;
                }
                y += h + g;
            }
            let total = (y - g).max(zone_h(&m.paper, ui, BOARD_BOX_MIN));
            cells.push((Cell::Paper, iw - BOARD_BOX_MIN, 0.0, BOARD_BOX_MIN, total));
            return (cells, total);
        }
    }
    let mut y = 0.0;
    for i in 0..n {
        let h = stick_h_of(i, iw);
        cells.push((Cell::Stick(i), 0.0, y, iw, h));
        y += h + g;
    }
    if add {
        cells.push((Cell::Add, 0.0, y, iw, TOUCH));
        y += TOUCH + g;
    }
    let ph = zone_h(&m.paper, ui, iw);
    cells.push((Cell::Paper, 0.0, y, iw, ph));
    (cells, y + ph)
}

/// The ink a fact is written in.
fn fact_ink(k: Fact) -> Role {
    match k {
        Fact::Warns => Role::Warning,
        Fact::Good => Role::Ok,
        Fact::Neutral => Role::OnSurfaceVariant,
    }
}

/// A place's box and header band: the place fill at `SHAPE_M`, the band a step higher, the left
/// stripe, the edge.
fn frame<A: Pressed>(ui: &mut Ui<'_, A>, (x, y, w, h): (f32, f32, f32, f32)) {
    ui.fill(x, y, w, h, SHAPE_M, PLACE.fill);
    ui.fill(x, y, w, BOARD_HEAD, SHAPE_M, PLACE_BAND);
    ui.fill(
        x,
        y + BOARD_HEAD / 2.0,
        w,
        BOARD_HEAD / 2.0,
        0.0,
        PLACE_BAND,
    );
    ui.fill(
        x,
        y + SHAPE_M,
        BOARD_PLACE_STRIPE,
        h - SHAPE_M * 2.0,
        0.0,
        PLACE.edge,
    );
    ui.stroke_width((x, y, w, h), SHAPE_M, BOARD_BOX_EDGE, PLACE.edge);
}

/// A place's header band: the glyph, the name and the × at its right. Returns where the name
/// ends and the band's right limit for what stands after it.
fn band<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    glyph: Icon,
    name: &Shown<'_>,
    (rename, remove): (Option<&A>, Option<&A>),
) -> (f32, f32) {
    let gx = x + BOARD_PLACE_STRIPE + BOARD_PAD;
    let gy = y + (BOARD_HEAD - BOARD_MARK) / 2.0;
    ui.icon(gx, gy, BOARD_MARK, glyph, BOARD_MARK, PLACE.text);
    let nx = gx + BOARD_MARK + GAP;
    let end = ui.showing(name, |ui| {
        ui.text_mid_as((nx, y, BOARD_HEAD), LABEL_L, PLACE.text, name.as_str())
    }) + nx;
    if let Some(p) = rename {
        // The name is a target of its own, a touch target tall: a press types it.
        ui.press_to(
            Shape::new(nx, y, end - nx, BOARD_HEAD, SHAPE_S),
            (nx, y + (BOARD_HEAD - TOUCH) / 2.0, end - nx, TOUCH),
            PLACE.text.into(),
            p.clone(),
        );
    }
    let mut limit = x + w - BOARD_PAD;
    if let Some(p) = remove {
        limit = x + w - BOARD_HEAD;
        ui.cross(
            (x + w - BOARD_HEAD / 2.0, y + BOARD_HEAD / 2.0),
            BOARD_MARK,
            BOARD_MARK_STROKE,
            PLACE.text,
        );
        ui.press(
            Shape::new(x + w - BOARD_HEAD, y, BOARD_HEAD, BOARD_HEAD, SHAPE_S),
            PLACE.text.into(),
            p.clone(),
        );
    }
    (end, limit)
}

/// A place: its header band with its line of fact as outlined tags, then its boxes.
fn place<A: Pressed>(
    m: &PlaceModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    wide: bool,
) -> f32 {
    let bx = x + BOARD_PLACE_STRIPE + BOARD_PAD;
    let iw = w - BOARD_PLACE_STRIPE - BOARD_PAD * 2.0;
    let name_end =
        BOARD_PLACE_STRIPE + BOARD_PAD + BOARD_MARK + GAP + ui.measure_as(LABEL_L, m.name.as_str());
    let limit = w - if m.remove.is_some() {
        BOARD_HEAD
    } else {
        BOARD_PAD
    };
    let tags: Vec<f32> = m
        .facts
        .iter()
        .map(|(t, _)| ui.measure_as(LABEL_S, t.as_str()) + BOARD_PAD * 2.0)
        .collect();
    let tags_w = tags.iter().sum::<f32>() + GAP_SMALL * tags.len().saturating_sub(1) as f32;
    let in_band = !tags.is_empty() && name_end + GAP + tags_w <= limit;
    let facts_h: f32 = if in_band {
        0.0
    } else {
        m.facts
            .iter()
            .map(|(t, _)| ui.wrap_height_as(BODY_S, t.as_str(), iw) + GAP_SMALL)
            .sum()
    };
    let asks_h = m.asks.as_ref().map_or(0.0, |(ask, _, _)| {
        ui.wrap_height_as(BODY_S, ask.as_str(), iw) + GAP_SMALL + TOUCH
    });
    let (cells, ch) = place_cells(m, ui, iw, wide);
    let field_h = if m.field.is_some() {
        ui.field_h() + GAP_SMALL
    } else {
        0.0
    };
    let h = BOARD_HEAD + BOARD_PAD + field_h + asks_h + ch + BOARD_PAD + facts_h;
    frame(ui, (x, y, w, h));
    let (end, limit) = band(
        ui,
        (x, y, w),
        Icon::House,
        &m.name,
        (m.rename.as_ref(), m.remove.as_ref()),
    );
    if in_band {
        let mut tx = end + GAP;
        for ((t, k), tw) in m.facts.iter().zip(&tags) {
            let ink = fact_ink(*k);
            let ty = y + (BOARD_HEAD - BOARD_TAG) / 2.0;
            if tx + tw <= limit {
                ui.fill(tx, ty, *tw, BOARD_TAG, BOARD_TAG / 2.0, Role::Surface);
                ui.stroke_width((tx, ty, *tw, BOARD_TAG), BOARD_TAG / 2.0, 1.0, ink);
                ui.showing(t, |ui| {
                    ui.text_mid_as((tx + BOARD_PAD, ty, BOARD_TAG), LABEL_S, ink, t.as_str());
                });
            }
            tx += tw + GAP_SMALL;
        }
    }
    let mut cy = y + BOARD_HEAD + BOARD_PAD;
    if let Some(f) = &m.field {
        cy += faraday_atoms::field::draw(f, ui, (bx, cy, iw)) + GAP_SMALL;
    }
    if let Some((ask, label, press)) = &m.asks {
        cy += line(ui, (bx, cy, iw), Role::Warning, ask) + GAP_SMALL;
        cy += text_button(ui, (bx, cy), label, press);
    }
    for (cell, dx, dy, cw, chh) in cells {
        let at = (bx + dx, cy + dy, cw, chh);
        match cell {
            Cell::Stick(i) => stick_box(&stick_ref(&m.sticks[i]), ui, at),
            Cell::Add => {
                if let Some((label, p)) = &m.add_stick {
                    add_box(ui, at, label, p, (STICK, m.add_takes));
                }
            }
            Cell::Paper => zone_box(&m.paper, ui, at, PAPER, Icon::File),
        }
    }
    cy += ch + BOARD_PAD;
    if !in_band {
        for (t, k) in &m.facts {
            cy += line(ui, (bx, cy, iw), fact_ink(*k), t) + GAP_SMALL;
        }
    }
    cy - y
}

/// The watch-only software place: its band, the box of what was scanned in and the stick of
/// public files.
fn software<A: Pressed>(
    m: &SoftwareModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    wide: bool,
) -> f32 {
    let bx = x + BOARD_PLACE_STRIPE + BOARD_PAD;
    let iw = w - BOARD_PLACE_STRIPE - BOARD_PAD * 2.0;
    let stick = m.stick.as_ref().map(|(label, files)| StickRef {
        label,
        remove: None,
        files,
        vaults: &[],
    });
    let beside = wide && stick.is_some() && (iw - BOARD_PAD) / 2.0 >= BOARD_BOX_MIN;
    let (sw, ph) = if beside {
        let half = (iw - BOARD_PAD) / 2.0;
        (half, half)
    } else {
        (iw, iw)
    };
    let scanned_h = zone_h(&m.scanned, ui, ph);
    let stick_hh = stick.as_ref().map_or(0.0, |s| stick_h(s, ui, sw));
    let body = if beside {
        scanned_h.max(stick_hh)
    } else {
        scanned_h + stick_hh + if stick.is_some() { BOARD_PAD } else { 0.0 }
    };
    let h = BOARD_HEAD + BOARD_PAD + body + BOARD_PAD;
    frame(ui, (x, y, w, h));
    band(
        ui,
        (x, y, w),
        Icon::Download,
        &m.title,
        (None, m.remove.as_ref()),
    );
    let top = y + BOARD_HEAD + BOARD_PAD;
    let first = if beside { body } else { scanned_h };
    zone_box(&m.scanned, ui, (bx, top, ph, first), PAPER, Icon::File);
    if let Some(s) = &stick {
        let (sx, sy, sh) = if beside {
            (bx + ph + BOARD_PAD, top, body)
        } else {
            (bx, top + scanned_h + BOARD_PAD, stick_hh)
        };
        stick_box(s, ui, (sx, sy, sw, sh));
    }
    h
}

fn sheet_height<A: Pressed>(m: &SheetModel<'_, A>, ui: &Ui<'_, A>, w: f32) -> f32 {
    let inner = w - PAD * 2.0;
    let wrapped = |s: &Shown<'_>| {
        if s.as_str().is_empty() {
            0.0
        } else {
            ui.wrap_height_as(BODY_S, s.as_str(), inner)
        }
    };
    let mut h = PAD + ui.line_as(LABEL_L) + GAP_SMALL + wrapped(&m.line);
    for r in &m.rows {
        h += match r {
            SheetRow::Head(_) => ui.line_as(LABEL_M) + GAP_SMALL,
            SheetRow::Item(..) => TOUCH,
            SheetRow::Off(_, why) => ui.line_as(LABEL_L) + wrapped(why) + GAP_SMALL,
        };
    }
    h + (TOUCH + GAP_SMALL) * m.buttons.len() as f32 + PAD
}

/// The open sheet over the board: its card first, then what it holds.
fn sheet<A: Pressed>(m: &SheetModel<'_, A>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
    let h = sheet_height(m, ui, w);
    ui.card(x, y, w, h, Role::OutlineVariant);
    let mut cy = y + PAD;
    ui.showing(&m.title, |ui| {
        ui.text_as(x + PAD, cy, LABEL_L, Role::OnSurface, m.title.as_str());
    });
    cy += ui.line_as(LABEL_L) + GAP_SMALL;
    cy += line(
        ui,
        (x + PAD, cy, w - PAD * 2.0),
        Role::OnSurfaceVariant,
        &m.line,
    );
    for r in &m.rows {
        match r {
            SheetRow::Head(s) => {
                ui.showing(s, |ui| {
                    ui.text_as(x + PAD, cy, LABEL_M, Role::OnSurfaceVariant, s.as_str());
                });
                cy += ui.line_as(LABEL_M) + GAP_SMALL;
            }
            SheetRow::Item(s, p) => {
                cy += text_button(ui, (x + PAD, cy), s, p);
            }
            SheetRow::Off(s, why) => {
                ui.showing(s, |ui| {
                    ui.text_as(x + PAD, cy, LABEL_L, Role::OnSurfaceVariant, s.as_str());
                });
                cy += ui.line_as(LABEL_L);
                cy += line(
                    ui,
                    (x + PAD, cy, w - PAD * 2.0),
                    Role::OnSurfaceVariant,
                    why,
                ) + GAP_SMALL;
            }
        }
    }
    buttons(&m.buttons, ui, (x + PAD, cy, w - PAD * 2.0));
    // Open over the board, it is what Back and Escape close (04 §12.6.5, V29).
    ui.close(faraday_atoms::Close::Press(m.close.clone()));
    h
}

/// The list of what can be placed: a head and its chips for each group. Returns the height.
fn list<A: Pressed>(m: &BoardModel<'_, A>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
    let mut cy = y;
    for g in &m.list {
        ui.showing(&g.head, |ui| {
            ui.text_as(x, cy, LABEL_M, Role::OnSurfaceVariant, g.head.as_str());
        });
        cy += ui.line_as(LABEL_M) + GAP_SMALL;
        for c in &g.chips {
            cy += chip(c, ui, (x, cy, w)) + GAP_SMALL;
            let e = extras(c, ui, (x, cy, w));
            if e > 0.0 {
                cy += e + GAP_SMALL;
            }
        }
    }
    cy - y
}

/// Draws the board from (x, y), `w` wide. On a wide window the places stand in as many columns
/// as `BOARD_PLACE_W` fits; anywhere else in one, the list behind **Add**. Returns the height it
/// took.
pub fn draw<A: Pressed>(
    m: &BoardModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let wide = ui.wide_layout();
    // Where the template stands a pane at the right of the board, the list stands in it and the
    // places keep the room left of it; else the list stands under them.
    let beside = ui.pane_beside().filter(|_| wide);
    let full_w = w;
    let w = beside.map_or(w, |pane| (w - pane - SPACER).max(0.0));
    let mut cy = y;
    if !wide && let Some((head, label, close)) = m.narrow.as_ref().and_then(|n| n.open.as_ref()) {
        // The list stands alone, the board's boxes behind it.
        ui.showing(head, |ui| {
            ui.text_as(x, cy, LABEL_L, Role::OnSurface, head.as_str());
        });
        cy += ui.line_as(LABEL_L) + GAP_SMALL;
        cy += list(m, ui, (x, cy, w));
        cy += text_button(ui, (x, cy), label, close);
        ui.close(faraday_atoms::Close::Press(close.clone()));
        return cy - y;
    }
    cy += buttons(&m.buttons, ui, (x, cy, w));
    if !wide && let Some(n) = &m.narrow {
        cy += buttons(std::slice::from_ref(&n.add), ui, (x, cy, w));
    }
    if let Some(s) = &m.sheet {
        cy += sheet(s, ui, (x, cy, w)) + GAP;
    }
    let columns = if wide {
        (((w + BOARD_PLACE_GAP) / (BOARD_PLACE_W + BOARD_PLACE_GAP)).floor() as usize).max(1)
    } else {
        1
    };
    let col_w = (w - BOARD_PLACE_GAP * (columns as f32 - 1.0)) / columns as f32;
    for row in m.places.chunks(columns) {
        let mut tall = 0.0_f32;
        for (k, p) in row.iter().enumerate() {
            let px = x + k as f32 * (col_w + BOARD_PLACE_GAP);
            tall = tall.max(place(p, ui, (px, cy, col_w), wide));
        }
        cy += tall + BOARD_PLACE_GAP;
    }
    if let Some((label, p)) = &m.add_place {
        add_box(
            ui,
            (x, cy, col_w, BOARD_HEAD),
            label,
            p,
            (
                Paints {
                    fill: Role::Surface,
                    edge: Role::OnSurfaceVariant,
                    text: Role::OnSurfaceVariant,
                },
                false,
            ),
        );
        cy += BOARD_HEAD + BOARD_PLACE_GAP;
    }
    if let Some(s) = &m.software {
        cy += software(s, ui, (x, cy, col_w), wide) + BOARD_PLACE_GAP;
    }
    for (c, k) in &m.checks {
        cy += line(ui, (x, cy, w), fact_ink(*k), c) + GAP_SMALL;
    }
    for wn in &m.warnings {
        ui.icon(x, cy, ICON_SMALL, Icon::Warning, ICON_SMALL, Role::Warning);
        cy += line(
            ui,
            (x + ICON_SMALL + GAP_SMALL, cy, w - ICON_SMALL - GAP_SMALL),
            Role::Warning,
            wn,
        ) + GAP_SMALL;
    }
    if let Some((said, label, p)) = m.advice.as_deref() {
        cy += line(ui, (x, cy, w), Role::OnSurface, said) + GAP_SMALL;
        cy += text_button(ui, (x, cy), label, p) + GAP_SMALL;
    }
    if wide {
        match beside {
            Some(pane) => {
                let shown = list(m, ui, (x + full_w - pane, y, pane));
                cy = cy.max(y + shown);
            }
            None => cy += list(m, ui, (x, cy, w)),
        }
    }
    if let Some((label, p)) = &m.let_go {
        cy += text_button(ui, (x, cy), label, p);
    }
    cy - y
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::hit_at;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, canvas_sized};
    use faraday_atoms::{MotionStore, Theme};

    fn chip_of(off: bool) -> ChipModel<'static, P> {
        ChipModel {
            name: Shown::plain("Seed 1"),
            line: Shown::plain(""),
            tone: ChipTone::Plain,
            glyph: None,
            locked: false,
            linked: false,
            vault: false,
            press: Some(P(1)),
            off: off.then_some(P(2)),
            menu: Some(P(3)),
            forms: vec![FormModel {
                label: Shown::plain("Words"),
                on: true,
                press: P(4),
            }],
            asks: None,
            keeps: None,
        }
    }

    fn empty() -> BoardModel<'static, P> {
        BoardModel {
            buttons: Vec::new(),
            sheet: None,
            places: Vec::new(),
            add_place: None,
            software: None,
            list: Vec::new(),
            narrow: None,
            checks: Vec::new(),
            warnings: Vec::new(),
            advice: None,
            let_go: None,
        }
    }

    /// Invariant: A press at the middle of a chip's name, x, dots or form takes that control and not the box the chip is in.
    /// Regression: The box's press was drawn after the chips in it, so the box took every press on a chip.
    /// Owner: kit
    #[test]
    fn a_press_on_a_chip_in_a_box_takes_the_chips_control() {
        let mut c = canvas(160);
        let mut store = MotionStore::new();
        let pointer = at_rest(None);
        let mut m = empty();
        m.software = Some(SoftwareModel {
            title: Shown::plain("Software"),
            remove: None,
            scanned: ZoneModel {
                label: Shown::plain("Scanned"),
                chips: vec![chip_of(true)],
                drop: Some(P(9)),
                takes: false,
            },
            stick: None,
        });
        let mut ui = Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
        draw(&m, &mut ui, (16.0, 16.0, 448.0));
        let hits = ui.finish().hits;
        for want in [1, 2, 3, 4] {
            let h = hits.iter().find(|h| h.press == P(want)).expect("drawn");
            let at = hit_at(&hits, h.rect.x + h.rect.w / 2, h.rect.y + h.rect.h / 2);
            assert_eq!(at.map(|a| a.press), Some(P(want)));
        }
        // Beside the chip, at the box's edge, the box takes it.
        let zone = hits.iter().find(|h| h.press == P(9)).expect("drawn").rect;
        let at = hit_at(&hits, zone.x + 1, zone.y + zone.h - 2);
        assert_eq!(at.map(|a| a.press), Some(P(9)));
    }

    /// A place with one stick that holds the wallet's description in its three forms (presses 11
    /// to 13) and a vault (its x 22, its dots 23), beside + stick (40).
    fn stick_board() -> BoardModel<'static, P> {
        let zone = |chips, p| ZoneModel {
            label: Shown::plain("Files"),
            chips,
            drop: Some(P(p)),
            takes: false,
        };
        let form = |label: &'static str, p| FormModel {
            label: Shown::plain(label),
            on: true,
            press: P(p),
        };
        let mut whole = chip_of(true);
        whole.name = Shown::plain("Whole");
        whole.forms = vec![
            form("Text file", 11),
            form("QR picture", 12),
            form("Watch-only software file", 13),
        ];
        let mut head = chip_of(true);
        head.vault = true;
        head.forms = Vec::new();
        (head.press, head.off, head.menu) = (Some(P(21)), Some(P(22)), Some(P(23)));
        let mut m = empty();
        m.places = vec![PlaceModel {
            name: Shown::plain("Place 1"),
            rename: None,
            field: None,
            remove: None,
            paper: zone(Vec::new(), 31),
            sticks: vec![StickModel {
                label: Shown::plain("Stick 1"),
                remove: None,
                vaults: vec![VaultModel {
                    head,
                    sealed: Shown::plain("Vault 1 · sealed"),
                    sealed_short: Shown::plain("Vault 1"),
                    inside: zone(Vec::new(), 32),
                }],
                files: zone(vec![whole], 33),
            }],
            add_stick: Some((Shown::plain("+ stick"), P(40))),
            add_takes: false,
            facts: Vec::new(),
            asks: None,
        }];
        m
    }

    /// The hits of [`stick_board`] on a large window, its boxes at their narrowest, and on the
    /// two small panels, each with its dpi and a touch target in its pixels.
    fn stick_boards() -> Vec<(u16, i32, Vec<faraday_atoms::Hit<P>>)> {
        [
            (160, (1280, 800), 430.0),
            (286, (480, 640), 236.0),
            (143, (240, 320), 236.0),
        ]
        .into_iter()
        .map(|(dpi, size, w)| {
            let mut c = canvas_sized(dpi, size);
            let mut store = MotionStore::new();
            let pointer = at_rest(None);
            let mut ui = Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
            draw(&stick_board(), &mut ui, (16.0, 16.0, w));
            let target = ui.px(48.0);
            (dpi, target, ui.finish().hits)
        })
        .collect()
    }

    /// Whether a press anywhere in the touch target round the middle of `want`'s control takes it.
    fn takes_a_full_press(hits: &[faraday_atoms::Hit<P>], target: i32, want: P) -> bool {
        let r = hits.iter().find(|h| h.press == want).expect("drawn").rect;
        let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
        // Half a target, a pixel in from its edge.
        let half = target / 2 - 1;
        [(-half, 0), (half, 0), (0, -half), (0, half)]
            .into_iter()
            .all(|(dx, dy)| hit_at(hits, cx + dx, cy + dy).map(|h| h.press) == Some(want))
    }

    /// Invariant: A press anywhere on a form of a chip on a stick turns that form on or off, the last of three as the first, and never adds a stick.
    /// Regression: The forms stood in one row past the stick's edge and under + stick, which took the press (main 36658def0).
    /// Owner: kit
    #[test]
    fn each_form_of_a_chip_takes_its_own_press_inside_its_stick() {
        for (dpi, _, hits) in stick_boards() {
            let files = hits.iter().find(|h| h.press == P(33)).expect("drawn").rect;
            for want in [P(11), P(12), P(13)] {
                let r = hits.iter().find(|h| h.press == want).expect("drawn").rect;
                for x in [r.x + 1, r.x + r.w / 2, r.x + r.w - 2] {
                    let at = hit_at(&hits, x, r.y + r.h / 2).map(|h| h.press);
                    assert_eq!(at, Some(want), "at {dpi} dpi");
                    assert!(files.contains(x, r.y + r.h / 2), "{want:?} at {dpi} dpi");
                }
            }
        }
    }

    /// Invariant: A vault's x and its dots on the board each take a press over a whole touch target.
    /// Regression: Each was as wide as its mark, and a press beside the mark took the vault or the other of the two (main 438acd7fb).
    /// Owner: kit
    #[test]
    fn a_vaults_x_and_dots_each_take_a_full_press() {
        for (dpi, target, hits) in stick_boards() {
            for want in [P(22), P(23)] {
                assert!(
                    takes_a_full_press(&hits, target, want),
                    "{want:?} at {dpi} dpi"
                );
            }
        }
    }
}
