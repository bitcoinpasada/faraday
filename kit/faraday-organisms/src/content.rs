//! The content organism: how a page draws controls (04 §12.3).

use faraday_atoms::button::{self, ButtonModel, Look};
use faraday_atoms::field::FieldModel;
use faraday_atoms::hold::HoldModel;
use faraday_atoms::stepper::StepperModel;
use faraday_atoms::switch::SwitchModel;
use faraday_atoms::{Offered, Pressed, Shown, Ui};
use faraday_molecules::action_row::ActionRowModel;
use faraday_molecules::address::AddressModel;
use faraday_molecules::appearance::{AppearanceModel, SegmentedRowModel};
use faraday_molecules::buttons::draw_items;
use faraday_molecules::caution::CautionModel;
use faraday_molecules::flow_text::FlowText;
use faraday_molecules::masked::{RevealModel, fact};
use faraday_molecules::options::{ChoiceModel, info_button};
use faraday_molecules::pads::PadModel;
use faraday_molecules::pass::PassModel;
use faraday_molecules::qr::QrModel;
use faraday_molecules::row::RowModel;
use faraday_molecules::status::ProgressLineModel;
use faraday_molecules::tabs::{self, Tab, TabKind, TabsModel};
use faraday_molecules::time_zone::TimeZoneModel;
use faraday_molecules::words::WordGridModel;
use faraday_molecules::{flow_text, row, status};
use faraday_tokens::dims::{
    BODY_M, BODY_S, CODEX32_TAB, FIELD_GAP, FIELD_PAD, GAP, GAP_SMALL, ICON_BUTTON, LIST_PAD,
    PROGRESS_H, ROW_CHEVRON_ROOM, TOUCH, VISIT_NAME_MIN, VISIT_ROW_BUTTON_H,
};
use faraday_tokens::palette::Role;
use faraday_tokens::type_roles::sheet_head;

use crate::board::BoardModel;
use crate::chart::{ChartModel, WalletCardModel};
use crate::dice_sheet::DiceSheetModel;
use crate::lead::LeadModel;
use crate::qr_grid::QrGridModel;
use crate::string_boxes::StringBoxesModel;
use crate::table::TableModel;
use crate::target::TargetModel;
use crate::viewfinder::ViewfinderModel;
use crate::ways_in::WaysInModel;
use crate::worksheet::WorksheetModel;

/// A column of blocks, drawn in order in the width given.
pub struct Content<'s, A>(pub Vec<Block<'s, A>>);

/// A rich tooltip on a block: Material's info icon button at the block's end, whose press shows
/// the text (`docs/DESIGN.md` §4.12, Tooltip).
pub struct InfoTip<'s, A> {
    /// What the tooltip says.
    pub text: Shown<'s>,
    /// What a press on the button sends.
    pub press: A,
}

/// A list item with a ⋮ at its end: [`Block::MoreRows`].
pub struct MoreRow<'s, A> {
    /// The item itself, drawn short of its button and the ⋮.
    pub row: RowModel<'s, A>,
    /// The item's one button, for the one step it obviously asks next, before the ⋮; none: it has
    /// none. Not drawn where it would leave the headline less than [`VISIT_NAME_MIN`]: there a
    /// press on the row does it, unless the row has a press of its own, such as a tick.
    pub button: Option<ButtonModel<'s, A>>,
    /// The ⋮'s press and its tooltip; none: the item has no menu, and its room stays empty so
    /// the tags of the list stand in one line.
    pub more: Option<(A, Shown<'s>)>,
}

/// A list item with one button at its end and no menu: [`Block::ButtonList`].
pub struct ButtonRow<'s, A> {
    /// The item itself, with its own press (it opens or selects the item), drawn short of its
    /// button.
    pub row: RowModel<'s, A>,
    /// The item's one button, for the one step it obviously offers without opening it; none: it
    /// has none (the row's trailing text may say why, such as "Loaded"). Not drawn where it would
    /// leave the headline less than [`VISIT_NAME_MIN`]: there the row's own press stands alone.
    pub button: Option<ButtonModel<'s, A>>,
}

impl<A: PartialEq> MoreRow<'_, A> {
    /// Whether a press on the row does what neither its button nor its ⋮ does.
    fn has_own_press(&self) -> bool {
        match &self.row.offered {
            Offered::Yes(p) | Offered::Refused(p, _) => {
                self.more.as_ref().is_none_or(|(menu, _)| menu != p)
            }
            Offered::No => false,
        }
    }
}

/// A list's empty state (`docs/DESIGN.md` §4.14): the line that says what is not there and the
/// buttons that start the list. A list block holds one and cannot be built without (04 K21).
pub struct EmptyModel<'s, A> {
    /// What is not there, in one line of the page's own words.
    pub line: Shown<'s>,
    /// The ways that start the list, each as the page offers it; none where the page's own
    /// controls beside the list are the ways.
    pub ways: Vec<ButtonModel<'s, A>>,
}

/// One block of a column.
pub enum Block<'s, A> {
    /// A heading line.
    Heading(Shown<'s>),
    /// A headline: a dialog's head in Material's headline (headline small, title large on a
    /// small panel), for a feature that says "headline" without naming a type role.
    Headline(Shown<'s>),
    /// Bold and plain runs.
    Para(FlowText<'s>),
    /// A line in the error tone: what is lost.
    Lost(CautionModel<'s>),
    /// A refused value's reason: one line in the error role under the block it follows, the
    /// field that holds the value (04 §12.6.2). A refused press's reason is not a block: it
    /// stands at the foot of its layer.
    Refused(Shown<'s>),
    /// A line in the good tone: a strength reached (the dice entry's strength at 77 bits).
    Good(CautionModel<'s>),
    /// A labelled fact.
    Fact {
        /// The text shown.
        label: Shown<'s>,
        /// The fact's value.
        value: Shown<'s>,
        /// Whether mono.
        mono: bool,
    },
    /// A labelled fact whose value is said in the warning tone: a date that is due (Coins last
    /// moved past its margin, `docs/BACKUP-FLOW.md` §18.4).
    Warned {
        /// The text shown.
        label: Shown<'s>,
        /// The fact's value.
        value: Shown<'s>,
    },
    /// A summary row that opens what it sums up: its label above, its value in the mono face and
    /// wrapped, never cut, a chevron at its end; the whole row takes the press and is a touch
    /// target tall at least (`docs/DESIGN.md` §4.5, the descriptor's row).
    Summary {
        /// What the value is, in the muted tone.
        label: Shown<'s>,
        /// The summary itself.
        value: Shown<'s>,
        /// What a press on the row does.
        offered: Offered<A>,
    },
    /// A two-line list item with a text button at its end: a state and the one way to change it
    /// (the Randomness row, `docs/DESIGN.md` §4.1).
    Action(ActionRowModel<'s, A>),
    /// Home's lead on the one-column Homes: one row, the job's icon and line, a chevron, the whole
    /// row the press (`docs/HOME.md` §2). The menu page places it.
    Lead(LeadModel<'s, A>),
    /// List items: icon, headline, line, tags, chevron, press.
    Rows(Vec<RowModel<'s, A>>),
    /// A list of items that draws its [`EmptyModel`] while it has none: no list is built without
    /// its empty state (04 K21). A fixed set of rows stays [`Block::Rows`].
    List {
        /// The items.
        rows: Vec<RowModel<'s, A>>,
        /// What shows while `rows` is empty.
        empty: EmptyModel<'s, A>,
    },
    /// The empty state of a list that is not a column of rows (tiles, a table, a card, files in
    /// a group): drawn alone, where the list has nothing.
    Empty(EmptyModel<'s, A>),
    /// List items each with a ⋮ at its end where it has a menu (F54): the item's own press (a
    /// tick), and the ⋮'s, which opens the item's menu, named by its tooltip.
    MoreRows(Vec<MoreRow<'s, A>>),
    /// A list whose items each take their own press and may end with one button of their own
    /// (Material 3's list item with a trailing button), and its empty state.
    ButtonList {
        /// The items.
        rows: Vec<ButtonRow<'s, A>>,
        /// What shows while `rows` is empty.
        empty: EmptyModel<'s, A>,
    },
    /// List items each with, where it has a count, Material's determinate linear indicator under
    /// it, inset as the item's text is, its track filled by the share (0 to 1): a TOTP code's
    /// time left (`docs/DESIGN.md` §4.14, Progress).
    Counted(Vec<(RowModel<'s, A>, Option<f32>)>),
    /// A table as wide as its columns, at the column's start: headings over rows of cells, an
    /// amount or an index at its column's end, an address or a text at its start; a row may
    /// take a press (`docs/LAYOUT.md` §17).
    Table(TableModel<'s, A>),
    /// One or several of a list; segmented.
    Choose(ChoiceModel<'s, A>),
    /// Settings' Theme, Mode and Contrast rows.
    Appearance(AppearanceModel<'s, A>),
    /// One row of segmented choices, one of two to five, with an optional label: Settings' rows
    /// (Text size, Motion, Scale, an idle time), Create's path choice and the QR sheet's choices;
    /// dimmed where the model says.
    Segmented(SegmentedRowModel<'s, A>),
    /// A count between − and +, each an outlined icon button drawn as it is offered
    /// (`docs/DESIGN.md` §4.2).
    Stepper(StepperModel<'s, A>),
    /// An option on or off: its label at the row's start and Material's switch at its end, the
    /// row a touch target tall (`docs/DESIGN.md` §4.2).
    Switch(SwitchModel<'s, A>),
    /// The time zone as a row that opens the list, or as steppers.
    Zone(TimeZoneModel<'s, A>),
    /// Label, the typed line, its caret, an action in the field.
    Field(FieldModel<'s, A>),
    /// A field that holds an address: its text in groups of four, wrapped onto the lines it
    /// needs, the box growing with them. The caret, a selection and a press count the characters
    /// typed (`docs/WORKSPACE.md` §18).
    AddressField(FieldModel<'s, A>),
    /// The passphrase field part's drawing, from its read view.
    Pass(PassModel<'s, A>),
    /// A secret the device holds or made, masked until the reveal part opens it: the Masked
    /// secret row or the Show and Hide button (`docs/DESIGN.md` §4.10). Only `faraday-present`'s
    /// `reveal::block` builds one.
    Reveal(RevealModel<'s, A>),
    /// A grid of words.
    Words(WordGridModel<'s, A>),
    /// Dice, cards, coin.
    Pad(PadModel<A>),
    /// A QR code.
    Code(QrModel<'s>),
    /// An address whole and wrapped; its press, where the row opens its code.
    Address(AddressModel<'s>, Offered<A>),
    /// Each with its `Style` and `Offered`.
    Buttons(Vec<ButtonModel<'s, A>>),
    /// A row of buttons laid by its `rule` words rather than the labels drawn, so a button whose
    /// words change keeps its row and its box (the boot import's Import).
    ButtonsBy(faraday_molecules::buttons::ButtonsModel<'s, A>),
    /// Buttons each as wide as its label, wrapping onto a new row where the next does not fit: a
    /// page's head of several actions.
    Wrapped(Vec<ButtonModel<'s, A>>),
    /// A press-and-hold control.
    Hold(HoldModel<'s, A>),
    /// A line of work that is not a job, with the share of it done (a stick being wiped). A job's
    /// busy line is the step-flow fill's or the product frame's, never a block (04 V27).
    Progress(ProgressLineModel<'s>),
    /// A caution line.
    Caution(CautionModel<'s>),
    /// A bespoke organism: worksheet, chart, board, ways-in.
    Part(Organism<'s, A>),
    /// A block with an info button at its end and a rich tooltip on the button.
    Info(Box<Block<'s, A>>, InfoTip<'s, A>),
    /// A row of secondary tabs that parts what one card shows (`docs/DESIGN.md` §4.2, Tab row):
    /// each item's press shows it, a check before each one once shown.
    Tabs(TabsModel<'s, A>),
    /// Context panels: each stands in the page in the order given, except on the small panel,
    /// where one stands at a time under a tile row that swaps it (`docs/CODEX32.md` §6.4.7).
    Panels(PanelsModel<'s, A>),
    /// Content that stands in a column at the right of the page where the template stands one
    /// (the pane beside wide work, `Ui::pane_beside`), and here in the page where it does not.
    Beside(Box<Content<'s, A>>),
}

/// Context panels: each panel's tile and content, in the tiles' order.
pub struct PanelsModel<'s, A> {
    /// Each panel: its tile (its name, whether it is the one shown, its press) and its content.
    pub panels: Vec<(Tab<'s, A>, Content<'s, A>)>,
    /// The order the panels stand in where all stand in the page, by their place in `panels`.
    pub stacked: Vec<usize>,
}

impl<'s, A> Content<'s, A> {
    /// Whether it holds a field typed into (a plain field, an address field or a passphrase), so
    /// that the on-screen keyboard rises for it and what holds it stands above the keyboard.
    pub fn takes_typing(&self) -> bool {
        self.0.iter().any(|b| match b {
            Block::Field(_) | Block::AddressField(_) | Block::Pass(_) => true,
            Block::Beside(c) => c.takes_typing(),
            _ => false,
        })
    }

    /// The content of the first `Block::Beside` in it, looking into context panels too: what
    /// the template stands in a column at the right where it stands one.
    pub fn beside(&self) -> Option<&Content<'s, A>> {
        self.0.iter().find_map(|b| match b {
            Block::Beside(c) => Some(&**c),
            Block::Panels(p) => p.panels.iter().find_map(|(_, c)| c.beside()),
            _ => None,
        })
    }
}

impl<'s, A> Block<'s, A> {
    /// A labelled fact, its value in the proportional face.
    pub fn fact(label: Shown<'s>, value: Shown<'s>) -> Self {
        Block::Fact {
            label,
            value,
            mono: false,
        }
    }

    /// A labelled fact whose value is set in the mono face (a path, an address, a key).
    pub fn fact_mono(label: Shown<'s>, value: Shown<'s>) -> Self {
        Block::Fact {
            label,
            value,
            mono: true,
        }
    }
}

/// The bespoke organisms a `Block::Part` holds, one variant per model: every organism a step's
/// card draws, since a card is content alone (09 §3.3).
pub enum Organism<'s, A> {
    /// A worksheet of rows to fill in.
    Worksheet(WorksheetModel<'s, A>),
    /// A codex32 translation worksheet: the strings it is made from, translated, and their sum.
    Translation(crate::translation::TranslationModel<'s, A>),
    /// A sheet for entering dice rolls.
    DiceSheet(DiceSheetModel<'s, A>),
    /// Boxes of string characters.
    StringBoxes(StringBoxesModel<'s, A>),
    /// A chart of a wallet, its keys and its backup.
    Chart(ChartModel<'s, A>),
    /// A card for one wallet.
    WalletCard(WalletCardModel<'s, A>),
    /// A board of cards.
    Board(BoardModel<'s, A>),
    /// The ways in to a key.
    WaysIn(WaysInModel<'s, A>),
    /// A grid of QR codes.
    QrGrid(QrGridModel<'s, A>),
    /// The camera's picture, the full width and `VIEWFINDER_RATIO` of it tall, or enlarged to the
    /// room under a full-screen dialog's title.
    Viewfinder(ViewfinderModel<'s, A>),
    /// A code another device scans off this screen, centred, as wide as [`crate::sheet::dialog_code`]
    /// found room for.
    ScanCode(&'s faraday_codec::qr::QrMatrix, f32),
    /// A held device's target, at its place in the room its count assumed (F202).
    Target(TargetModel<'s, A>),
    /// The count of a key's entries, the last one and the bar.
    DiceCount(crate::dice_work::DiceCountModel<'s>),
    /// The strip of the word being made from dice or flips.
    DiceStrip(crate::dice_work::DiceStripModel<'s, A>),
    /// Words so far: each word's entries over their bits, its number and the word.
    DiceRows(crate::dice_work::DiceRowsModel<'s, A>),
    /// A BIP-39 list, one word marked.
    WordList(crate::word_list::WordListModel<'s>),
    /// The signatures of a transaction being signed: the count, its pips and what is left.
    Signatures(crate::signatures::SignaturesModel<'s>),
}

/// A summary row (`Block::Summary`): the fact's label and mono value, the value's lines leaving
/// the chevron its room; where the row takes a press it is a touch target tall at least, its text
/// in its middle, the press over the whole row. A rule closes it, as under a fact.
fn summary<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    (label, value, offered): (&Shown<'_>, &Shown<'_>, &Offered<A>),
) -> f32 {
    ui.showing(label, |ui| {
        ui.showing(value, |ui| {
            ui.offered(offered, |ui, press, _| {
                let head = ui.line_as(BODY_S);
                let laid = ui.wrapped_as(BODY_M.mono(), value.as_str(), w - ROW_CHEVRON_ROOM);
                let natural = head + GAP_SMALL + laid.h;
                let pad = ((TOUCH - natural) / 2.0).max(0.0);
                let band = natural + 2.0 * pad;
                if let Some(a) = press {
                    ui.press_box(x, y, w, band, a);
                    ui.row_chevron(x + w, y, band, Role::OnSurfaceVariant);
                }
                ui.text_as(x, y + pad, BODY_S, Role::OnSurfaceVariant, label.as_str());
                ui.draw_wrapped((x, y + pad + head + GAP_SMALL), Role::OnSurface, &laid);
                ui.rule(x, y + band + GAP_SMALL, w, Role::OutlineVariant);
                band + GAP_SMALL
            })
        })
    })
}

/// A list's empty state: its line in the muted body tone, the ways under it as buttons.
fn empty_state<A: Pressed>(
    m: &EmptyModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let line = ui.showing(&m.line, |ui| {
        ui.wrap_as((x, y, w), BODY_M, Role::OnSurfaceVariant, m.line.as_str())
    });
    if m.ways.is_empty() {
        return line;
    }
    line + GAP + draw_items(&m.ways, &[], false, ui, (x, y + line + GAP, w))
}

/// A list's empty state standing alone in a pane: centred vertically in the band `(x, y, w, h)`,
/// in its column `x`, `w` (DESIGN §4.14).
pub fn draw_empty_centred<A: Pressed>(
    m: &EmptyModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w, h): (f32, f32, f32, f32),
) {
    let need = ui.measured(|ui| empty_state(m, ui, (0.0, 0.0, w)));
    empty_state(m, ui, (x, y + ((h - need) / 2.0).max(0.0), w));
}

/// Draws one block from (x, y), `w` wide. Returns the height it took.
fn block<A: Pressed>(b: &Block<'_, A>, ui: &mut Ui<'_, A>, at: (f32, f32, f32)) -> f32 {
    let (x, y, w) = at;
    match b {
        Block::Heading(s) => ui.showing(s, |ui| {
            let h = ui.wrap_as((x, y, w), BODY_S, Role::OnSurfaceVariant, s.as_str());
            h.max(ui.advance_as(BODY_S, 22.0))
        }),
        Block::Headline(s) => ui.showing(s, |ui| {
            let role = sheet_head(ui.compact);
            let h = ui.wrap_as((x, y, w), role, Role::OnSurface, s.as_str());
            h + GAP
        }),
        Block::Para(m) => flow_text::draw(m, ui, at),
        Block::Fact { label, value, mono } => fact(ui, at, (label, value, *mono)),
        Block::Warned { label, value } => {
            faraday_molecules::masked::fact_warned(ui, at, (label, value))
        }
        Block::Summary {
            label,
            value,
            offered,
        } => summary(ui, at, (label, value, offered)),
        Block::Action(m) => faraday_molecules::action_row::draw(m, ui, at),
        Block::Lead(m) => crate::lead::draw(m, ui, at),
        Block::Rows(rows) => {
            let mut cy = y;
            for r in rows {
                cy += row::draw(r, ui, (x, cy, w));
            }
            cy - y
        }
        Block::List { rows, empty } if rows.is_empty() => empty_state(empty, ui, at),
        Block::List { rows, .. } => {
            let mut cy = y;
            for r in rows {
                cy += row::draw(r, ui, (x, cy, w));
            }
            cy - y
        }
        Block::Empty(empty) => empty_state(empty, ui, at),
        Block::MoreRows(rows) => {
            let mut cy = y;
            for r in rows {
                let own = r.has_own_press();
                let h = with_button(&r.row, r.button.as_ref(), own, ui, (x, cy, w - TOUCH));
                if let Some((press, tip)) = &r.more {
                    crate::nav::more_at(ui, (x + w, cy + h / 2.0), press.clone(), tip.clone());
                }
                cy += h;
            }
            cy - y
        }
        Block::ButtonList { rows, empty } if rows.is_empty() => empty_state(empty, ui, at),
        Block::ButtonList { rows, .. } => {
            let mut cy = y;
            for r in rows {
                cy += with_button(&r.row, r.button.as_ref(), true, ui, (x, cy, w));
            }
            cy - y
        }
        Block::Table(m) => crate::table::draw(m, ui, at),
        Block::Counted(rows) => {
            let mut cy = y;
            for (r, done) in rows {
                cy += row::draw(r, ui, (x, cy, w));
                if let Some(d) = done {
                    ui.progress((x + LIST_PAD, cy, w - 2.0 * LIST_PAD), Some(*d), None);
                    cy += PROGRESS_H + GAP_SMALL;
                }
            }
            cy - y
        }
        Block::Caution(m) => faraday_molecules::caution::draw(m, ui, at),
        Block::Lost(m) => faraday_molecules::caution::draw_error(m, ui, at),
        Block::Good(m) => faraday_molecules::caution::draw_ok(m, ui, at),
        Block::Refused(s) => ui.showing(s, |ui| {
            ui.wrap_as((x, y, w), BODY_S, Role::Error, s.as_str())
        }),
        Block::Buttons(items) => draw_items(items, &[], false, ui, at),
        Block::ButtonsBy(m) => draw_items(&m.items, &m.rule, m.end, ui, at),
        Block::Wrapped(items) => faraday_molecules::buttons::draw_wrapped(items, ui, at),
        Block::Progress(m) => status::draw_progress_line(m, ui, at),
        Block::Hold(m) => faraday_atoms::hold::draw(m, ui, at),
        Block::Field(m) => faraday_atoms::field::draw(m, ui, at),
        Block::AddressField(m) => ui.address_field(m, at),
        Block::Stepper(m) => faraday_atoms::stepper::draw(m, ui, at),
        Block::Switch(m) => faraday_atoms::switch::draw(m, ui, at),
        // The blocks below draw in the molecules and organisms that are not yet ported.
        Block::Choose(m) => faraday_molecules::options::draw(m, ui, at),
        Block::Appearance(m) => faraday_molecules::appearance::draw(m, ui, at),
        Block::Segmented(m) => faraday_molecules::appearance::draw_segmented_row(m, ui, at),
        Block::Zone(m) => faraday_molecules::time_zone::draw(m, ui, at),
        Block::Pass(m) => faraday_molecules::pass::draw(m, ui, at),
        Block::Reveal(m) => faraday_molecules::masked::draw(m, ui, at),
        Block::Words(m) => faraday_molecules::words::draw(m, ui, at),
        Block::Pad(m) => faraday_molecules::pads::draw(m, ui, at),
        Block::Code(m) => faraday_molecules::qr::draw(m, ui, at),
        Block::Address(m, offered) => faraday_molecules::address::draw(m, ui, at, offered),
        Block::Part(o) => part(o, ui, at),
        Block::Info(inner, tip) => info(inner, tip, ui, at),
        Block::Tabs(m) => tabs::draw(m, ui, (x, y, w, CODEX32_TAB)),
        Block::Panels(m) => panels(m, ui, at),
        // Where the template stands a column at the right, it draws this there.
        Block::Beside(_) if ui.pane_beside().is_some() => 0.0,
        Block::Beside(c) => draw(c, ui, at),
    }
}

/// Context panels: on the small panel the tile row and the panel shown under it; elsewhere every
/// panel in its order. Returns the height.
fn panels<A: Pressed>(m: &PanelsModel<'_, A>, ui: &mut Ui<'_, A>, at: (f32, f32, f32)) -> f32 {
    let (x, y, w) = at;
    if ui.small_panel() {
        let row = TabsModel {
            kind: TabKind::Secondary,
            items: m
                .panels
                .iter()
                .map(|(t, _)| Tab {
                    label: t.label.clone(),
                    on: t.on,
                    done: t.done,
                    offered: t.offered.clone(),
                })
                .collect(),
        };
        let mut cy = y + tabs::draw(&row, ui, (x, y, w, CODEX32_TAB)) + GAP;
        if let Some((_, c)) = m.panels.iter().find(|(t, _)| t.on) {
            cy += draw(c, ui, (x, cy, w));
        }
        return cy - y;
    }
    let mut cy = y;
    for (n, &i) in m.stacked.iter().enumerate() {
        let Some((_, c)) = m.panels.get(i) else {
            continue;
        };
        if n > 0 {
            cy += GAP;
        }
        cy += draw(c, ui, (x, cy, w));
    }
    cy - y
}

/// A block with its info button: the block `w` less the button's room wide, the button at the
/// right end, centred on the block's height, a touch target tall at least. Returns the height.
fn info<A: Pressed>(
    inner: &Block<'_, A>,
    tip: &InfoTip<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let side = ui.touch.max(ICON_BUTTON);
    let h = block(inner, ui, (x, y, w - side)).max(side);
    let end = x + w - side + (side - ICON_BUTTON) / 2.0;
    let (bx, by, s) = info_button(ui, (end, y + h / 2.0), &tip.press);
    ui.tip_rich((bx, by, s, s), &tip.press, tip.text.as_str());
    h
}

/// A bespoke organism: its own draw, which is not yet ported.
fn part<A: Pressed>(o: &Organism<'_, A>, ui: &mut Ui<'_, A>, at: (f32, f32, f32)) -> f32 {
    match o {
        Organism::Worksheet(m) => crate::worksheet::draw(m, ui, at),
        Organism::Translation(m) => crate::translation::draw(m, ui, at),
        Organism::Chart(m) => crate::chart::draw(m, ui, at),
        Organism::WalletCard(m) => crate::chart::draw_card(m, ui, at),
        Organism::DiceSheet(m) => crate::dice_sheet::draw(m, ui, at),
        Organism::StringBoxes(m) => crate::string_boxes::draw(m, ui, at),
        Organism::Board(m) => crate::board::draw(m, ui, at),
        Organism::WaysIn(m) => crate::ways_in::draw(m, ui, at),
        Organism::QrGrid(m) => crate::qr_grid::draw(m, ui, at),
        Organism::Viewfinder(m) => {
            let (x, y, w, h) = crate::viewfinder::boxed(m, ui, at);
            crate::viewfinder::draw(m, ui, (x, y, w, h));
            h
        }
        Organism::ScanCode(code, side) => {
            let (x, y, w) = at;
            faraday_molecules::qr::code(ui, code, (x + (w - side) / 2.0, y), *side);
            *side
        }
        Organism::Target(m) => crate::target::draw(m, ui, at),
        Organism::DiceCount(m) => crate::dice_work::draw_count(m, ui, at),
        Organism::DiceStrip(m) => crate::dice_work::draw_strip(m, ui, at),
        Organism::DiceRows(m) => crate::dice_work::draw_rows(m, ui, at),
        Organism::WordList(m) => crate::word_list::draw(m, ui, at),
        Organism::Signatures(m) => crate::signatures::draw(m, ui, at),
    }
}

/// Draws the content from (x, y), `w` wide: its blocks in order, a gap between them (a list's
/// rows, which carry their own padding, apart). A refusal under a field stands as the field's
/// own error line does: `FIELD_GAP` under it and `FIELD_PAD` in. Returns the height it took.
pub fn draw<A: Pressed>(m: &Content<'_, A>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
    let mut cy = y;
    let mut after_field = false;
    for (i, b) in m.0.iter().enumerate() {
        let under = after_field && matches!(b, Block::Refused(_));
        if i > 0 {
            cy += if under { FIELD_GAP } else { GAP };
        }
        let at = if under {
            (x + FIELD_PAD, cy, w - 2.0 * FIELD_PAD)
        } else {
            (x, cy, w)
        };
        cy += block(b, ui, at);
        after_field = matches!(b, Block::Field(_) | Block::AddressField(_) | Block::Pass(_));
    }
    cy - y
}

/// The height [`draw`] takes `w` wide, with nothing drawn.
pub fn height<A: Pressed>(m: &Content<'_, A>, ui: &mut Ui<'_, A>, w: f32) -> f32 {
    ui.measured(|ui| draw(m, ui, (0.0, 0.0, w)))
}

/// A list item `full` wide from (x, y) with its one button at its end where the headline keeps
/// [`VISIT_NAME_MIN`] beside it; where it does not, the button is not drawn and a press on the row
/// does what the button does, unless the row has a press of its own (`own`). Returns its height.
fn with_button<A: Pressed>(
    r: &RowModel<'_, A>,
    b: Option<&ButtonModel<'_, A>>,
    own: bool,
    ui: &mut Ui<'_, A>,
    (x, y, full): (f32, f32, f32),
) -> f32 {
    let button = b.and_then(|b| {
        let wide = ui.button_width(b.label.as_str(), Look::from(b.style));
        let left = full - wide - GAP_SMALL;
        (row::head_room(r, ui, left) >= VISIT_NAME_MIN).then_some((b, left))
    });
    let offered = match b {
        Some(b) if button.is_none() && !own => &b.offered,
        _ => &r.offered,
    };
    let wide = button.map_or(full, |(_, left)| left);
    let h = row::draw_sending(r, offered, ui, (x, y, wide));
    if let Some((b, left)) = button {
        let top = y + (h - VISIT_ROW_BUTTON_H) / 2.0;
        button::draw(b, ui, (x + left, top, None, VISIT_ROW_BUTTON_H));
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas, error_in, frame, page};
    use faraday_draw::canvas::InkKind;
    use faraday_molecules::caution::Size;

    /// Invariant: An address block draws its address whole under its label and a caution block draws in the warning tone, each taking the height it drew so the next block starts below it.
    /// Regression: A block draws nothing and reports no height, as the address block did while it was a placeholder.
    /// Owner: kit
    #[test]
    fn the_address_and_caution_blocks_draw_and_take_their_height() {
        let c = Content(vec![
            Block::Address(
                AddressModel {
                    label: Shown::plain("Receive"),
                    address: Shown::plain("bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq"),
                    mark: None,
                },
                Offered::<P>::No,
            ),
            Block::Caution(CautionModel {
                text: Shown::plain("Not checked"),
                size: Size::Body,
            }),
        ]);
        let mut cv = canvas(160);
        frame(&mut cv, &at_rest(None), |ui| {
            let both = draw(&c, ui, (0.0, 0.0, 300.0));
            let one = draw(&Content(vec![]), ui, (0.0, 0.0, 300.0));
            assert!(both > 40.0 && one == 0.0, "{both}");
        });
    }

    /// Invariant: A button list's item takes its own press and, beside it, its button's; on a column too narrow for the button beside the headline the button is not drawn and a press on the item does what the item does, never what the button does.
    /// Regression: A vault's list rows had no Load of their own, or a narrow list's row press loaded the record instead of opening it.
    /// Owner: kit
    #[test]
    fn a_button_lists_item_takes_its_own_press_and_its_buttons() {
        let pressed = |w: f32| {
            let c = Content(vec![Block::ButtonList {
                rows: vec![ButtonRow {
                    row: RowModel::pick(
                        Shown::plain("Savings wallet"),
                        Shown::plain("2 of 3"),
                        Offered::Yes(P(1)),
                    ),
                    button: Some(ButtonModel::new(
                        Shown::plain("Load"),
                        faraday_atoms::button::Style::Tonal,
                        Offered::Yes(P(2)),
                    )),
                }],
                empty: EmptyModel {
                    line: Shown::plain("Nothing in yet"),
                    ways: Vec::new(),
                },
            }]);
            let mut cv = canvas(160);
            let mut store = faraday_atoms::MotionStore::new();
            let pointer = at_rest(None);
            let mut ui: Ui<'_, P> = Ui::new(
                &mut cv,
                faraday_atoms::Theme::default(),
                1.0,
                &mut store,
                &pointer,
                true,
            );
            draw(&c, &mut ui, (0.0, 0.0, w));
            let mut sent: Vec<u8> = ui.finish().hits.iter().map(|h| h.press.0).collect();
            sent.sort_unstable();
            sent
        };
        assert_eq!(pressed(400.0), vec![1, 2], "the item and its button");
        assert_eq!(pressed(120.0), vec![1], "the item alone");
    }

    /// Invariant: A list block with no rows draws its empty state, the line and its ways as pressable buttons; with rows it draws the rows and neither the line nor the ways.
    /// Regression: A list with nothing in it drew nothing, leaving a blank page and no way to start the list.
    /// Owner: kit
    #[test]
    fn a_list_with_no_rows_draws_its_line_and_pressable_ways() {
        let list = |rows: Vec<RowModel<'static, P>>| {
            Content(vec![Block::List {
                rows,
                empty: EmptyModel {
                    line: Shown::plain("Nothing in yet"),
                    ways: vec![ButtonModel {
                        label: Shown::plain("Add one"),
                        style: faraday_atoms::button::Style::Filled,
                        offered: Offered::Yes(P(7)),
                        chosen: false,
                        icon: None,
                    }],
                },
            }])
        };
        let row = RowModel {
            headline: Shown::plain("First"),
            supporting: Shown::plain(""),
            trailing: None,
            offered: Offered::Yes(P(1)),
            chosen: false,
            whole: false,
            chevron: false,
        };
        let drawn = |c: Content<'static, P>| {
            let mut cv = canvas(160);
            let mut store = faraday_atoms::MotionStore::new();
            let pointer = at_rest(None);
            let mut ui: Ui<'_, P> = Ui::new(
                &mut cv,
                faraday_atoms::Theme::default(),
                1.0,
                &mut store,
                &pointer,
                true,
            );
            draw(&c, &mut ui, (16.0, 16.0, 300.0));
            let hits = ui.finish().hits;
            let texts: Vec<String> = cv
                .ink()
                .iter()
                .filter_map(|i| match &i.kind {
                    InkKind::Text { text, .. } => Some(text.as_str().to_owned()),
                    _ => None,
                })
                .collect();
            (hits.len(), texts)
        };
        let (hits, texts) = drawn(list(Vec::new()));
        assert_eq!(hits, 1, "the way is pressable");
        assert!(texts.iter().any(|t| t == "Nothing in yet"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "Add one"), "{texts:?}");
        let (hits, texts) = drawn(list(vec![row]));
        assert_eq!(hits, 1, "only the row is pressable");
        assert!(
            texts
                .iter()
                .all(|t| t != "Nothing in yet" && t != "Add one"),
            "{texts:?}"
        );
    }

    /// Invariant: A summary row that opens takes one press over its whole row, a touch target tall at least, and draws its value whole over as many lines as the width needs; one that opens nothing takes no press.
    /// Regression: The row is only as tall as its text, its press covers the label alone, or a descriptor's summary of many keys is cut to a line or two as a list item's supporting text is.
    /// Owner: kit
    #[test]
    fn a_summary_row_opens_from_its_whole_row_and_shows_its_value_whole() {
        const SUM: &str = "3 of 5 · native SegWit multisig · 73c5da0a, d90c6a4f, b4e3f7c1, \
                           0f056943, 9a2b7c11 · #m4v7y0zq";
        let drawn = |value: &'static str, offered: Offered<P>| {
            let mut c = canvas(160);
            let mut store = faraday_atoms::MotionStore::new();
            let pointer = at_rest(None);
            let mut ui: Ui<'_, P> = Ui::new(
                &mut c,
                faraday_atoms::Theme::default(),
                1.0,
                &mut store,
                &pointer,
                true,
            );
            let m = Content(vec![Block::Summary {
                label: Shown::plain("Descriptor"),
                value: Shown::plain(value),
                offered,
            }]);
            let h = draw(&m, &mut ui, (16.0, 16.0, 200.0));
            let (touch, hits) = (ui.touch, ui.finish().hits);
            let lines: Vec<String> = c
                .ink()
                .iter()
                .filter_map(|i| match &i.kind {
                    InkKind::Text { text, .. } if text != "Descriptor" => {
                        Some(text.as_str().to_owned())
                    }
                    _ => None,
                })
                .collect();
            (h, touch, hits, lines)
        };
        let (h, touch, hits, lines) = drawn(SUM, Offered::Yes(P(1)));
        assert_eq!(hits.len(), 1);
        let r = hits[0].rect;
        assert!(r.h as f32 >= touch, "{r:?} under {touch}");
        assert!(h + 1.0 >= r.h as f32 && r.y <= 16, "{h} {r:?}");
        assert!(lines.len() > 2, "{lines:?}");
        assert_eq!(lines.join(" "), SUM);
        // A summary of one line is still a touch target tall.
        let (_, _, short, _) = drawn("Single key · Taproot", Offered::Yes(P(1)));
        assert!(
            short.len() == 1 && short[0].rect.h as f32 >= touch,
            "{} hits",
            short.len()
        );
        let (_, _, none, _) = drawn(SUM, Offered::No);
        assert!(none.is_empty());
    }

    fn field(error: Option<&'static str>, offered: Offered<P>) -> Block<'static, P> {
        Block::Field(FieldModel {
            keys: faraday_atoms::KeyFn::root(faraday_atoms::Typing::Private),
            label: Some(Shown::plain("Word")),
            text: Shown::plain("abandn"),
            focused: false,
            error: error.map(Shown::plain),
            offered,
            edit: None,
        })
    }

    /// The text `why` drawn by `c` alone on a fresh canvas: its box, and whether it is drawn in
    /// the error colour, once each.
    fn line_of(c: &Content<'_, P>, why: &str) -> Vec<(faraday_draw::geom::Rect, bool)> {
        let error = error_in(faraday_atoms::Theme::default());
        let mut cv = canvas(160);
        frame(&mut cv, &at_rest(None), |ui| {
            ui.clear(page());
            draw(c, ui, (0.0, 0.0, 300.0));
        });
        cv.ink()
            .iter()
            .filter_map(|i| match &i.kind {
                InkKind::Text { text, color, .. } if text == why => Some((i.rect, *color == error)),
                _ => None,
            })
            .collect()
    }

    /// Invariant: A refused value's reason is drawn once, in the error role, where the field's own error line stands: right under the field it refuses and in line with its text; a field that takes no press says it there too.
    /// Regression: The refusal is drawn as a heading in the text colour, a block's gap away from its field, or at the column's edge; or a field drawn without a press drops its error, as Child seeds' index field did.
    /// Owner: kit
    #[test]
    fn a_refusal_stands_under_its_field_in_the_error_role() {
        let why = "Not a word on the list";
        let on = Offered::Yes(P(1));
        let block = line_of(
            &Content(vec![
                field(None, on.clone()),
                Block::Refused(Shown::plain(why)),
            ]),
            why,
        );
        let own = line_of(&Content(vec![field(Some(why), on)]), why);
        let off = line_of(&Content(vec![field(Some(why), Offered::No)]), why);
        assert_eq!(block.len(), 1, "{block:?}");
        assert_eq!(block, own);
        assert_eq!(off, own);
        assert!(block[0].1, "not in the error role");
    }

    /// Invariant: A block with an info tip draws the block narrower by the button's room and an info button at its end, and marks the button as the anchor of a rich tooltip saying the tip's text; the button's press is the tip's.
    /// Regression: The tip is marked plain, the anchor is lost, or the block still takes the whole width and runs under the button.
    /// Owner: kit
    #[test]
    fn an_info_block_anchors_a_rich_tooltip_on_its_button_at_the_blocks_end() {
        let c = Content(vec![Block::Info(
            Box::new(Block::Fact {
                label: Shown::plain("Path"),
                value: Shown::plain("m/48'/0'/0'/2'"),
                mono: true,
            }),
            InfoTip {
                text: Shown::plain("BIP-48 is for multisig"),
                press: P(5),
            },
        )]);
        let mut cv = canvas(160);
        let mut h = 0.0;
        let out = frame(&mut cv, &at_rest(None), |ui| {
            h = draw(&c, ui, (0.0, 0.0, 300.0));
        });
        assert_eq!(out.tips.len(), 1);
        let t = &out.tips[0];
        assert_eq!(
            (t.press, t.text.as_str(), t.kind),
            (P(5), "BIP-48 is for multisig", faraday_atoms::TipKind::Rich)
        );
        // The button is a touch target at the end of a 300 unit column.
        assert!(t.rect.x > 4 * t.rect.w, "{:?}", t.rect);
        assert!(h > 0.0, "{h}");
    }

    /// Invariant: A counted row draws Material's determinate bar under it, its track filled by the share given, and a row with no count draws none.
    /// Regression: The share is not what fills the bar, or a row with no count still draws a bar and takes its room.
    /// Owner: kit
    #[test]
    fn a_counted_row_fills_its_bar_by_the_share_and_an_uncounted_one_has_none() {
        let row = || RowModel {
            headline: Shown::plain("123 456"),
            supporting: Shown::plain("Bank"),
            trailing: None,
            offered: Offered::<P>::No,
            chosen: false,
            whole: false,
            chevron: false,
        };
        let shares = |rows: Vec<(RowModel<'_, P>, Option<f32>)>| {
            let mut cv = canvas(160);
            let mut h = 0.0;
            let out = frame(&mut cv, &at_rest(None), |ui| {
                h = draw(&Content(vec![Block::Counted(rows)]), ui, (0.0, 0.0, 300.0));
            });
            let bars: Vec<Option<f32>> = out
                .ink
                .expect("the record is on")
                .0
                .iter()
                .filter_map(|i| match i.kind {
                    faraday_draw::canvas::InkKind::Progress(d) => Some(d),
                    _ => None,
                })
                .collect();
            (bars, h)
        };
        let (bars, with) = shares(vec![(row(), Some(0.4))]);
        assert_eq!(bars, [Some(0.4)]);
        let (bars, without) = shares(vec![(row(), None)]);
        assert!(bars.is_empty());
        assert!(with > without, "the bar takes room under the row");
    }
}
