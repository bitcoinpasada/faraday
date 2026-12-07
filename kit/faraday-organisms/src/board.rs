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
use faraday_tokens::dims::{
    BODY_S, GAP, GAP_SMALL, ICON_GLYPH_BUTTON, ICON_SMALL, LABEL_L, LABEL_M, PAD, SHAPE_S, TAG_H,
    TOUCH,
};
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
}

/// A vault on a stick.
pub struct VaultModel<'s, A> {
    /// The head line.
    pub head: ChipModel<'s, A>,
    /// "Sealed" and what it was sealed with.
    pub sealed: Shown<'s>,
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
    /// What a press to remove sends.
    pub remove: Option<A>,
    /// The box for what is kept on paper.
    pub paper: ZoneModel<'s, A>,
    /// The sticks kept at the place.
    pub sticks: Vec<StickModel<'s, A>>,
    /// The add stick, if any.
    pub add_stick: Option<(Shown<'s>, A)>,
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
    /// The stick, if any.
    pub stick: Option<ZoneModel<'s, A>>,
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

/// A chip's width for its line, its row's height, and the height with its forms.
fn chip_size<A: Pressed>(m: &ChipModel<'_, A>, ui: &Ui<'_, A>, w: f32) -> (f32, f32, f32) {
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
    let total = if m.forms.is_empty() {
        h
    } else {
        h + GAP_SMALL + TAG_H
    };
    (inner, h, total)
}

/// A chip as a row at (x, y), `w` wide. Returns its height.
fn chip<A: Pressed>(m: &ChipModel<'_, A>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
    let (bg, ink) = tone(m.tone);
    let side = TOUCH;
    let (inner, h, _) = chip_size(m, ui, w);
    ui.fill(x, y, w, h, SHAPE_S, bg);
    if let Some(p) = &m.press {
        ui.press(
            Shape::new(x, y, w - (w - inner - PAD), h, SHAPE_S),
            ink.into(),
            p.clone(),
        );
    }
    // A one-line slot beside the chip's buttons: fitted down toward Standard before it is cut
    // (`docs/TEXT-SIZE.md` §3).
    ui.showing(&m.name, |ui| {
        let at = (x + PAD, y + PAD / 2.0, ui.line_as(LABEL_L), inner);
        ui.text_fit_as(at, LABEL_L, ink, m.name.as_str());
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
        ui.icon(
            right,
            y + (h - side) / 2.0,
            side,
            Icon::Remove,
            ICON_SMALL,
            ink,
        );
        ui.press(
            Shape::new(right, y, side, h, SHAPE_S),
            ink.into(),
            p.clone(),
        );
    }
    if let Some(p) = &m.menu {
        right -= side;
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
    }
    chip_size(m, ui, w).2
}

/// What a chip of the list carries under it: the ask of a vault that holds something, with its
/// Take off, and the checkbox that keeps a copy of the plan. Returns the height.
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

/// A zone: its label, its chips, and a box that takes a drop. Returns its height.
fn zone<A: Pressed>(m: &ZoneModel<'_, A>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
    let head = ui.line_as(LABEL_M);
    let mut h = head + GAP_SMALL;
    for c in &m.chips {
        h += chip_size(c, ui, w - GAP_SMALL * 2.0).2 + GAP_SMALL;
    }
    if m.chips.is_empty() {
        h += TOUCH / 2.0;
    }
    // The box's press first: of the hits under a point the last drawn wins, so a chip's own
    // presses, drawn after it, are the ones a press on a chip reaches.
    if let Some(p) = &m.drop {
        ui.press(
            Shape::new(x, y, w, h, SHAPE_S),
            Role::Primary.into(),
            p.clone(),
        );
    }
    let mut cy = y + head + GAP_SMALL;
    for c in &m.chips {
        cy += chip(c, ui, (x + GAP_SMALL, cy, w - GAP_SMALL * 2.0)) + GAP_SMALL;
    }
    ui.stroke(x, y, w, h, SHAPE_S, Role::OutlineVariant);
    ui.showing(&m.label, |ui| {
        ui.text_as(
            x + GAP_SMALL * 2.0,
            y + GAP_SMALL / 2.0,
            LABEL_M,
            Role::OnSurfaceVariant,
            m.label.as_str(),
        );
    });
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
            cy,
            TOUCH,
            Icon::Remove,
            ICON_SMALL,
            Role::OnSurfaceVariant,
        );
        ui.press(
            Shape::new(x + w - TOUCH, cy, TOUCH, TOUCH, SHAPE_S),
            Role::OnSurface.into(),
            p.clone(),
        );
    }
    cy += TOUCH;
    if let Some((ask, label, press)) = &m.asks {
        cy += line(ui, (x, cy, w), Role::Warning, ask) + GAP_SMALL;
        cy += text_button(ui, (x, cy), label, press);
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
            cy,
            TOUCH,
            Icon::Remove,
            ICON_SMALL,
            Role::OnSurfaceVariant,
        );
        ui.press(
            Shape::new(x + w - TOUCH, cy, TOUCH, TOUCH, SHAPE_S),
            Role::OnSurface.into(),
            p.clone(),
        );
    }
    // The x is a touch target tall: what is under the head starts below it.
    cy += if m.remove.is_some() {
        TOUCH
    } else {
        ui.line_as(LABEL_M) + GAP_SMALL
    };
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

/// The height the open sheet takes, measured as [`sheet`] lays it out.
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
            let e = extras(c, ui, (x, cy, w));
            if e > 0.0 {
                cy += e + GAP_SMALL;
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::hit_at;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, pixel};
    use faraday_atoms::{MotionStore, Theme};

    fn chip_of(off: bool) -> ChipModel<'static, P> {
        ChipModel {
            name: Shown::plain("Seed 1"),
            line: Shown::plain(""),
            tone: ChipTone::Plain,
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
            warnings: Vec::new(),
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

    /// Invariant: An open sheet shows its buttons: the card is drawn under what it holds.
    /// Regression: The card was filled after the title, rows and buttons, so a menu or a question showed as an empty card.
    /// Owner: kit
    #[test]
    fn an_open_sheet_shows_what_it_holds() {
        let mut c = canvas(160);
        let mut store = MotionStore::new();
        let pointer = at_rest(None);
        let mut m = empty();
        m.sheet = Some(SheetModel {
            title: Shown::plain("Place 2 sees the balance"),
            line: Shown::plain("It can see what the wallet holds."),
            rows: Vec::new(),
            buttons: vec![
                ButtonRow {
                    label: Shown::plain("Keep it"),
                    look: Look::Secondary,
                    press: P(1),
                },
                ButtonRow {
                    label: Shown::plain("Take it off"),
                    look: Look::Tonal,
                    press: P(2),
                },
            ],
            close: P(1),
        });
        let mut ui = Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
        draw(&m, &mut ui, (16.0, 16.0, 448.0));
        let hits = ui.finish().hits;
        let card = pixel(&c, 440, 24);
        let tonal = hits.iter().find(|h| h.press == P(2)).expect("drawn").rect;
        // The tonal button's fill, beside its label, is not the card's.
        let at = pixel(&c, (tonal.x + 6) as usize, (tonal.y + tonal.h / 2) as usize);
        assert_ne!(at, card);
    }
}
