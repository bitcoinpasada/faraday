//! The board organism (09 §3.3): the backup board, where a wallet's plan is arranged
//! (`docs/BACKUP-FLOW.md` §17 on `main`). Its model holds the fields of `main`'s board view: the
//! places each with paper and sticks, the vaults on a stick, the software, the list of what can be
//! placed, and the sheet (a menu or a question) the board has open. The press each control takes
//! is the app's: the organism draws and hands the press back.
//!
//! One column: each zone is a box that takes a drop; a chip in it is a row that is picked up by a
//! press on its name, taken off by its ×, opened by its dots, and toggled by its forms.

use faraday_atoms::button::Look;
use faraday_atoms::hits::Shape;
use faraday_atoms::{Icon, Pressed, Shown, Ui};
use faraday_tokens::dims::{BODY_S, GAP, GAP_SMALL, LABEL_L, LABEL_M, PAD, SHAPE_S, TOUCH};
use faraday_tokens::palette::Role;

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
    pub label: Shown<'s>,
    pub on: bool,
    pub press: A,
}

/// A chip: a thing of the plan.
pub struct ChipModel<'s, A> {
    pub name: Shown<'s>,
    /// Where it is kept, or how many, or what it holds (empty: none).
    pub line: Shown<'s>,
    pub tone: ChipTone,
    /// Picks it up.
    pub press: Option<A>,
    /// Takes it off its zone.
    pub off: Option<A>,
    /// Opens its menu.
    pub menu: Option<A>,
    pub forms: Vec<FormModel<'s, A>>,
}

/// A box that takes a drop, with the chips in it.
pub struct ZoneModel<'s, A> {
    pub label: Shown<'s>,
    pub chips: Vec<ChipModel<'s, A>>,
    /// What a press on the box does: puts the held chip there.
    pub drop: Option<A>,
}

/// A vault on a stick.
pub struct VaultModel<'s, A> {
    pub head: ChipModel<'s, A>,
    /// "Sealed" and what it was sealed with.
    pub sealed: Shown<'s>,
    pub inside: ZoneModel<'s, A>,
}

/// A stick at a place.
pub struct StickModel<'s, A> {
    pub label: Shown<'s>,
    pub remove: Option<A>,
    pub vaults: Vec<VaultModel<'s, A>>,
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
    pub name: Shown<'s>,
    pub remove: Option<A>,
    pub paper: ZoneModel<'s, A>,
    pub sticks: Vec<StickModel<'s, A>>,
    pub add_stick: Option<(Shown<'s>, A)>,
    pub facts: Vec<(Shown<'s>, Fact)>,
    /// What the place holds, asked of before it goes.
    pub asks: Option<Shown<'s>>,
}

/// The watch-only software's boxes.
pub struct SoftwareModel<'s, A> {
    pub title: Shown<'s>,
    pub remove: Option<A>,
    pub scanned: ZoneModel<'s, A>,
    pub stick: Option<ZoneModel<'s, A>>,
}

/// A head and the chips under it in the list.
pub struct GroupModel<'s, A> {
    pub head: Shown<'s>,
    pub chips: Vec<ChipModel<'s, A>>,
}

/// A labelled button.
pub struct ButtonRow<'s, A> {
    pub label: Shown<'s>,
    pub look: Look,
    pub press: A,
}

/// A row of the open sheet: a title, a line, a choice, or a choice that is not offered and why.
pub enum SheetRow<'s, A> {
    Head(Shown<'s>),
    Item(Shown<'s>, A),
    Off(Shown<'s>, Shown<'s>),
}

/// What the board has open over its boxes: a chip's menu or a question.
pub struct SheetModel<'s, A> {
    pub title: Shown<'s>,
    pub line: Shown<'s>,
    pub rows: Vec<SheetRow<'s, A>>,
    pub buttons: Vec<ButtonRow<'s, A>>,
}

/// The model. Its fields are those of `main`'s component, ported (09 §3.4).
pub struct BoardModel<'s, A> {
    /// The read-only board's buttons (the ready plans, the software, Customize backup).
    pub buttons: Vec<ButtonRow<'s, A>>,
    pub sheet: Option<SheetModel<'s, A>>,
    pub places: Vec<PlaceModel<'s, A>>,
    pub add_place: Option<(Shown<'s>, A)>,
    pub software: Option<SoftwareModel<'s, A>>,
    /// The list of what can be placed, a group each.
    pub list: Vec<GroupModel<'s, A>>,
    /// What the plan keeps nowhere, or too much of, or alone.
    pub warnings: Vec<Shown<'s>>,
    /// The line saying what a held chip is, to let it go.
    pub let_go: Option<(Shown<'s>, A)>,
}

/// The paint a tone gives a chip: its fill and its ink.
fn tone(t: ChipTone) -> (Role, Role) {
    match t {
        ChipTone::Plain => (Role::SecondaryContainer, Role::OnSecondaryContainer),
        ChipTone::Held => (Role::PrimaryContainer, Role::OnPrimaryContainer),
        ChipTone::Dim => (Role::SurfaceContainerHigh, Role::OnSurfaceVariant),
        ChipTone::Warn => (Role::ErrorContainer, Role::OnErrorContainer),
    }
}

/// A line of `s` wrapped at `w`, in the body's small role. Returns its height.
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

/// A chip as a row at (x, y), `w` wide. Returns its height.
fn chip<A: Pressed>(m: &ChipModel<'_, A>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
    let (bg, ink) = tone(m.tone);
    let side = TOUCH;
    let inner = w
        - PAD * 2.0
        - side * f32::from(u8::from(m.off.is_some()))
        - side * f32::from(u8::from(m.menu.is_some()));
    let sub = if m.line.as_str().is_empty() {
        0.0
    } else {
        ui.wrap_height_as(BODY_S, m.line.as_str(), inner)
    };
    let h = (TOUCH).max(PAD + ui.line_as(LABEL_L) + sub);
    ui.fill(x, y, w, h, SHAPE_S, bg);
    if let Some(p) = &m.press {
        ui.press(
            Shape::new(x, y, w - (w - inner - PAD), h, SHAPE_S),
            ink.into(),
            p.clone(),
        );
    }
    ui.showing(&m.name, |ui| {
        ui.text_as(x + PAD, y + PAD / 2.0, LABEL_L, ink, m.name.as_str());
    });
    line(
        ui,
        (x + PAD, y + PAD / 2.0 + ui.line_as(LABEL_L), inner),
        ink,
        &m.line,
    );
    let mut right = x + w;
    if let Some(p) = &m.off {
        right -= side;
        ui.icon(right, y + (h - side) / 2.0, side, Icon::Remove, 20.0, ink);
        ui.press(
            Shape::new(right, y, side, h, SHAPE_S),
            ink.into(),
            p.clone(),
        );
    }
    if let Some(p) = &m.menu {
        right -= side;
        ui.icon(right, y + (h - side) / 2.0, side, Icon::Ellipsis, 20.0, ink);
        ui.press(
            Shape::new(right, y, side, h, SHAPE_S),
            ink.into(),
            p.clone(),
        );
    }
    let mut total = h;
    if !m.forms.is_empty() {
        let mut fx = x + PAD;
        let fy = y + h + GAP_SMALL;
        for f in &m.forms {
            let (fg, back) = if f.on {
                (Role::OnPrimary, Role::Primary)
            } else {
                (Role::OnSurfaceVariant, Role::SurfaceContainerHigh)
            };
            fx += ui.showing(&f.label, |ui| {
                ui.chip_press(
                    fx,
                    fy,
                    f.label.as_str(),
                    (fg.into(), back.into()),
                    Some(f.press.clone()),
                )
            }) + GAP_SMALL;
        }
        total += GAP_SMALL + faraday_tokens::dims::TAG_H;
    }
    total
}

/// A zone: its label, its chips, and a box that takes a drop. Returns its height.
fn zone<A: Pressed>(m: &ZoneModel<'_, A>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
    let head = ui.line_as(LABEL_M);
    let mut cy = y + head + GAP_SMALL;
    for c in &m.chips {
        cy += chip(c, ui, (x + GAP_SMALL, cy, w - GAP_SMALL * 2.0)) + GAP_SMALL;
    }
    if m.chips.is_empty() {
        cy += TOUCH / 2.0;
    }
    let h = cy - y;
    ui.stroke(x, y, w, h, SHAPE_S, Role::OutlineVariant);
    ui.showing(&m.label, |ui| {
        ui.text_as(
            x + GAP_SMALL * 2.0,
            y + 2.0,
            LABEL_M,
            Role::OnSurfaceVariant,
            m.label.as_str(),
        );
    });
    if let Some(p) = &m.drop {
        ui.press(
            Shape::new(x, y, w, h, SHAPE_S),
            Role::Primary.into(),
            p.clone(),
        );
    }
    h
}

/// A button row. Returns its height.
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

/// A place: its name, paper and sticks.
fn place<A: Pressed>(m: &PlaceModel<'_, A>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
    let mut cy = y;
    ui.showing(&m.name, |ui| {
        ui.text_as(x, cy, LABEL_L, Role::OnSurface, m.name.as_str());
    });
    if let Some(p) = &m.remove {
        ui.icon(
            x + w - TOUCH,
            cy - GAP_SMALL,
            TOUCH,
            Icon::Remove,
            20.0,
            Role::OnSurfaceVariant,
        );
        ui.press(
            Shape::new(x + w - TOUCH, cy - GAP_SMALL, TOUCH, TOUCH, SHAPE_S),
            Role::OnSurface.into(),
            p.clone(),
        );
    }
    cy += TOUCH;
    if let Some(a) = &m.asks {
        cy += line(ui, (x, cy, w), Role::Error, a) + GAP_SMALL;
    }
    cy += zone(&m.paper, ui, (x, cy, w)) + GAP_SMALL;
    for s in &m.sticks {
        cy += stick(s, ui, (x, cy, w)) + GAP_SMALL;
    }
    if let Some((label, p)) = &m.add_stick {
        cy += text_button(ui, (x, cy), label, p);
    }
    for (fact, kind) in &m.facts {
        let ink = match kind {
            Fact::Warns => Role::Error,
            Fact::Good => Role::Primary,
            Fact::Neutral => Role::OnSurfaceVariant,
        };
        cy += line(ui, (x, cy, w), ink, fact) + GAP_SMALL;
    }
    cy - y
}

/// A stick: its files and the vaults on it.
fn stick<A: Pressed>(m: &StickModel<'_, A>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
    let mut cy = y;
    ui.showing(&m.label, |ui| {
        ui.text_as(x, cy, LABEL_M, Role::OnSurfaceVariant, m.label.as_str());
    });
    if let Some(p) = &m.remove {
        ui.icon(
            x + w - TOUCH,
            cy - GAP_SMALL,
            TOUCH,
            Icon::Remove,
            20.0,
            Role::OnSurfaceVariant,
        );
        ui.press(
            Shape::new(x + w - TOUCH, cy - GAP_SMALL, TOUCH, TOUCH, SHAPE_S),
            Role::OnSurface.into(),
            p.clone(),
        );
    }
    cy += ui.line_as(LABEL_M) + GAP_SMALL;
    for v in &m.vaults {
        cy += chip(&v.head, ui, (x, cy, w)) + GAP_SMALL;
        cy += line(
            ui,
            (x + PAD, cy, w - PAD),
            Role::OnSurfaceVariant,
            &v.sealed,
        );
        cy += zone(&v.inside, ui, (x + PAD, cy, w - PAD)) + GAP_SMALL;
    }
    cy += zone(&m.files, ui, (x, cy, w));
    cy - y
}

/// The open sheet over the board.
fn sheet<A: Pressed>(m: &SheetModel<'_, A>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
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
    cy += buttons(&m.buttons, ui, (x + PAD, cy, w - PAD * 2.0));
    let h = cy - y + PAD;
    ui.card(x, y, w, h, Role::OutlineVariant);
    h
}

/// Draws the board from (x, y), `w` wide, in one column. Returns the height it took.
pub fn draw<A: Pressed>(
    m: &BoardModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let mut cy = y;
    cy += buttons(&m.buttons, ui, (x, cy, w));
    if let Some(s) = &m.sheet {
        cy += sheet(s, ui, (x, cy, w)) + GAP;
    }
    for p in &m.places {
        cy += place(p, ui, (x, cy, w)) + GAP;
    }
    if let Some((label, p)) = &m.add_place {
        cy += text_button(ui, (x, cy), label, p);
    }
    if let Some(s) = &m.software {
        ui.showing(&s.title, |ui| {
            ui.text_as(x, cy, LABEL_L, Role::OnSurface, s.title.as_str());
        });
        cy += TOUCH;
        cy += zone(&s.scanned, ui, (x, cy, w)) + GAP_SMALL;
        if let Some(z) = &s.stick {
            cy += zone(z, ui, (x, cy, w)) + GAP_SMALL;
        }
    }
    for g in &m.list {
        ui.showing(&g.head, |ui| {
            ui.text_as(x, cy, LABEL_M, Role::OnSurfaceVariant, g.head.as_str());
        });
        cy += ui.line_as(LABEL_M) + GAP_SMALL;
        for c in &g.chips {
            cy += chip(c, ui, (x, cy, w)) + GAP_SMALL;
        }
    }
    for wn in &m.warnings {
        cy += line(ui, (x, cy, w), Role::Error, wn) + GAP_SMALL;
    }
    if let Some((label, p)) = &m.let_go {
        cy += text_button(ui, (x, cy), label, p);
    }
    cy - y
}
