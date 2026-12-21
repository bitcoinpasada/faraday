//! The step-flow template (04 §5, §12.4): the heading and title, the card, Your choices, what
//! stands under it, the foot (the refusal and the busy line) and the asking dialog. Back, named
//! after the step before, and Cancel are the top app bar's: the template records them
//! (`Ui::flow_way`) and the screen template's bar carries them (`docs/FLOW-CONTAINER.md` §2). The
//! small panel's page per step and its pin bar are `compact`.
//!
//! Left: Your choices as the top bar's button and sheet on the small panel, and the fade through
//! itself (the runtime's: the template only names the place, `Ui::anchor`). The asking dialog
//! over the page room is the screen frame's to take over.

use faraday_atoms::button::{ButtonModel, Style};
use faraday_atoms::hits::Shape;
use faraday_atoms::hold::HoldModel;
use faraday_atoms::region::Region;
use faraday_atoms::{Anchor, FlowWay, Icon, Offered, Pressed, Shown, Ui};
use faraday_molecules::address;
use faraday_molecules::buttons::{ButtonsModel, draw_items};
use faraday_molecules::row::RowModel;
use faraday_molecules::status::{self, BusyModel};
use faraday_organisms::content::{self, Block, Content};
use faraday_organisms::session_pane::{self, PickGroup};
use faraday_organisms::sheet::{self, DialogModel};
use faraday_organisms::ways_in::{self, WaysInModel};
use faraday_tokens::dims::{
    BODY_S, CHOICES_FOOT_ROWS, CHOICES_HAIRLINE, CHOICES_INSET, CHOICES_ROW, COLUMN_MAX,
    FLOW_DIVIDER_CLEAR, FLOW_END_PAD, GAP, GAP_SMALL, GRID, LABEL_L, MARGIN_WIDE, PAD,
    PAGE_TOP_BAR, SHAPE_L, SHAPE_S, TAG_H, TITLE_M,
};
use faraday_tokens::palette::Role;

use crate::panes;
use crate::screen::page_room;

/// How wide a step's card is (LAYOUT §14): the kernel's `Width` (03 §9.1), mapped by the
/// presentation kernel, since the kit may not name the kernel (04 §5).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Width {
    /// The column's width.
    Column,
    /// A wide card.
    Wide,
    /// The full width.
    Full,
}

/// Whether the flow holds wide content (LAYOUT §14): the kernel's `Reach`, with the open step's
/// width inside `Wide`. `Column` draws every step in the reading column; `Wide` stands the card
/// at the navigation's edge on every step, so a change of step moves nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reach {
    /// Every step stands in the reading column.
    Column,
    /// The card is wide; the open step's width.
    Wide(Width),
}

/// One row of Your choices (04 §5).
pub struct ChoiceRow<'s, A> {
    /// The step's title.
    pub title: Shown<'s>,
    /// The step's answer worded by `ShowFlow::choice`, or "Not chosen yet".
    pub answer: Shown<'s>,
    /// A press opens the step.
    pub offered: Offered<A>,
    /// The row stands for the step now open: drawn in the secondary container.
    pub current: bool,
    /// The answer is data: set in the mono face.
    pub mono: bool,
    /// The answer is an address: drawn whole in the narrow form (DESIGN §4.5), the row growing in
    /// height and never cut.
    pub address: bool,
    /// The answer wraps where it does not fit, the row growing in height, instead of being cut.
    pub wrap: bool,
    /// Rows under this one, each a key of the step (Sign a transaction's signers).
    pub subs: Vec<SubRow<'s, A>>,
}

/// A row under a step's own row in Your choices: a key by its fingerprint, then its name, then
/// its mark; or, where it holds an address, its name over the address.
pub struct SubRow<'s, A> {
    /// The key's fingerprint, whole, in the mono face.
    pub fingerprint: Shown<'s>,
    /// The key's name, in the body face: what is cut to fit. Left out where it could read as the
    /// mark. Over an address, what the address is ("Change 1/0").
    pub name: Shown<'s>,
    /// The mark ("Signs here", "Signed"), whole, in the primary role.
    pub mark: Option<Shown<'s>>,
    /// An address, drawn whole in the narrow form under the name, the row growing in height and
    /// never cut (a verified change output under Sign a transaction's Transaction); the
    /// fingerprint and the mark are not drawn beside one.
    pub address: Option<Shown<'s>>,
    /// A press opens the step the row is under, and none while that step is the open one.
    pub offered: Offered<A>,
}

/// One of Practice's aids a step hands the frame (`docs/MODES.md` §6.3): the template carries it
/// and never draws it; the frame stands it in Faraday Demo's host strip.
#[derive(Clone)]
pub struct Aid<'s, A> {
    /// What it says ("Use a sample", "Use faraday").
    pub label: Shown<'s>,
    /// What it says where the strip is narrow ("Sample").
    pub short: Shown<'s>,
    /// Its press, and whether it is offered now.
    pub offered: Offered<A>,
    /// The step's main press (codex32's Next, Roll): the last aid to give up its place.
    pub main: bool,
}

/// The chip at the head of the card: where the flow goes next.
pub struct Chip<'s, A> {
    /// The text shown.
    pub label: Shown<'s>,
    /// What a press on it does; none for a chip that only says.
    pub offered: Option<Offered<A>>,
}

/// A step's pick, filled by the presentation kernel's fill alone (`disallowed-methods`, 04 V32):
/// the question, the session pane organism's groups of pick rows, and the ways in under their
/// heading, drawn by the ways-in organism. The template draws it in the pane in place of Your
/// choices where the pair stands, and in the step's card, before its blocks, where it does not.
pub struct Pick<'s, A> {
    question: Shown<'s>,
    groups: Vec<PickGroup<'s, A>>,
    ways: Option<(Shown<'s>, WaysInModel<'s, A>)>,
}

impl<'s, A> Pick<'s, A> {
    /// The pick: its question, its groups in the pane's order and its ways in.
    #[must_use]
    pub fn new(
        question: Shown<'s>,
        groups: Vec<PickGroup<'s, A>>,
        ways: Option<(Shown<'s>, WaysInModel<'s, A>)>,
    ) -> Self {
        Pick {
            question,
            groups,
            ways,
        }
    }

    /// Whether nothing stands under the question: no group and no ways in.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty() && self.ways.is_none()
    }

    /// The groups of pick rows, in the pane's order.
    #[must_use]
    pub fn groups(&self) -> &[PickGroup<'s, A>] {
        &self.groups
    }

    /// The question the pick asks over its rows.
    #[must_use]
    pub fn question(&self) -> &Shown<'s> {
        &self.question
    }
}

/// Draws a pick from `y`: its question, its groups and its ways in. Returns the height.
fn pick<A: Pressed>(p: &Pick<'_, A>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
    let mut cy = y;
    let label = |ui: &mut Ui<'_, A>, cy: &mut f32, s: &Shown<'_>| {
        ui.showing(s, |ui| {
            ui.text_as(x, *cy, LABEL_L, Role::OnSurfaceVariant, s.as_str());
        });
        *cy += ui.line_as(LABEL_L) + GRID;
    };
    if !p.question.as_str().is_empty() {
        label(ui, &mut cy, &p.question);
    }
    cy += session_pane::draw_pick(ui, (x, cy, w), &p.groups);
    if let Some((head, ways)) = &p.ways {
        label(ui, &mut cy, head);
        cy += ways_in::draw(ways, ui, (x, cy, w));
    }
    cy - y
}

/// How a file of the take-away stands: the tag its row carries.
pub enum TakeState<'s> {
    /// The file waits in the Outbox; the tag says what it waits for, or nothing.
    Waiting(Shown<'s>),
    /// The file was written and read back.
    Written(Shown<'s>),
    /// The file was not written: the reason.
    Refused(Shown<'s>),
}

/// One file of the take-away: the flow declares it, the template draws its row.
pub struct TakeFile<'s> {
    /// The file's name.
    pub name: Shown<'s>,
    /// Its kind and size, in one line.
    pub line: Shown<'s>,
    /// What became of it, or what it waits for.
    pub state: TakeState<'s>,
}

/// One code of the take-away: a row whose press shows the code.
pub struct TakeCode<'s, A> {
    /// What the code is.
    pub name: Shown<'s>,
    /// The line under the name.
    pub line: Shown<'s>,
    /// The tag on the row's right: "Show as QR".
    pub tag: Shown<'s>,
    /// The press that shows the code.
    pub offered: Offered<A>,
}

/// One next step of the take-away: a tool Faraday has, opened on the result (the same flow
/// again). The flow declares it; the template draws its row.
pub struct TakeNext<'s, A> {
    /// What the step is called.
    pub label: Shown<'s>,
    /// The icon before the label.
    pub icon: Icon,
    /// The press that takes the step.
    pub press: A,
}

/// Where the Write to stick button stands.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WriteState {
    /// A stick is in and a file waits: the filled button.
    Ready,
    /// Nothing to write, or no stick is in: the button stands dimmed.
    Off,
    /// The write is under way: the button stands dimmed, saying so.
    Writing,
    /// Every file went and was read back: the tonal, spent button.
    Written,
}

/// The take-away's one button, its words and where it stands.
pub struct TakeWrite<'s, A> {
    /// The label for the state.
    pub label: Shown<'s>,
    /// Where it stands.
    pub state: WriteState,
    /// The press, taken only in `Ready`.
    pub press: A,
}

/// The last step's take-away as the pane holds it in place of Your choices (and the card holds
/// it where no pane stands): a heading over the files, the codes and the one button that writes
/// the files. The flow declares; the template places and draws.
pub struct Take<'s, A> {
    /// The head line.
    pub head: Shown<'s>,
    /// The files, a row each.
    pub files: Vec<TakeFile<'s>>,
    /// The codes, a row each.
    pub codes: Vec<TakeCode<'s, A>>,
    /// The button that writes the files; none for a take-away of codes alone.
    pub write: Option<TakeWrite<'s, A>>,
    /// The next steps that follow from the result, a row each under the button; none where the
    /// flow has none.
    pub next: Vec<TakeNext<'s, A>>,
}

impl<'s, A> Take<'s, A> {
    /// The take-away's rows and button as the content organism draws them, under its head.
    fn placed(self) -> (Shown<'s>, Content<'s, A>) {
        let head = self.head.clone();
        let mut rows: Vec<RowModel<'s, A>> = Vec::new();
        for f in self.files {
            let (tag, paint) = match f.state {
                TakeState::Waiting(t) => (t, Role::OnSurfaceVariant.paint()),
                TakeState::Written(t) => (t, Role::Ok.paint()),
                TakeState::Refused(t) => (t, Role::Error.paint()),
            };
            rows.push(RowModel {
                headline: f.name,
                supporting: f.line,
                trailing: Some(tag)
                    .filter(|t| !t.as_str().is_empty())
                    .map(|t| (t, paint)),
                offered: Offered::No,
                chosen: false,
                whole: false,
                chevron: false,
            });
        }
        for c in self.codes {
            rows.push(RowModel {
                headline: c.name,
                supporting: c.line,
                trailing: Some((c.tag, Role::OnSurfaceVariant.paint())),
                offered: c.offered,
                chosen: false,
                whole: false,
                chevron: false,
            });
        }
        let mut blocks = vec![Block::Rows(rows)];
        if let Some(w) = self.write {
            let (style, offered) = match w.state {
                WriteState::Ready => (Style::Filled, Offered::Yes(w.press)),
                WriteState::Off | WriteState::Writing => (Style::Filled, Offered::No),
                WriteState::Written => (Style::Tonal, Offered::No),
            };
            blocks.push(Block::Buttons(vec![ButtonModel {
                label: w.label,
                style,
                offered,
                chosen: false,
                icon: None,
            }]));
        }
        for n in self.next {
            blocks.push(Block::Buttons(vec![ButtonModel {
                label: n.label,
                style: Style::Tonal,
                offered: Offered::Yes(n.press),
                chosen: false,
                icon: Some(n.icon),
            }]));
        }
        (head, Content(blocks))
    }
}

/// The words the template draws itself: the template names no strings crate, so the fill gives
/// them.
pub struct FlowWords<'s> {
    /// The heading of Your choices.
    pub your_choices: Shown<'s>,
    /// Cancel's label, on the top app bar.
    pub cancel: Shown<'s>,
    /// The close of the sheet of Your choices.
    pub close: Shown<'s>,
}

/// Your choices as the bar's button and a sheet, where the layout has one column: whether the
/// sheet is open and what the button and the sheet's close press.
pub struct ChoicesSheet<A> {
    /// The sheet is open.
    pub open: bool,
    /// What the bar's button presses.
    pub show: A,
    /// What the sheet's close, Back and Escape press.
    pub hide: A,
}

/// The forward action: a button, or a hold where the act is one.
enum Forward<'s, A> {
    Buttons(ButtonsModel<'s, A>),
    Hold(HoldModel<'s, A>),
}

impl<A: Pressed> Forward<'_, A> {
    /// Draws the action at (x, y) in `w`: at the end of the row on the wide layout (`end`), the
    /// pin bar's whole row otherwise. Returns its height.
    fn draw(&self, end: bool, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
        match self {
            Forward::Buttons(b) => draw_items(&b.items, &b.rule, end, ui, (x, y, w)),
            Forward::Hold(h) => {
                let label = h.label.as_str();
                let width = ui.hold_button_width(w, label);
                let left = if end {
                    x + w - width
                } else {
                    x + (w - width) / 2.0
                };
                faraday_atoms::hold::draw(h, ui, (left, y, w));
                ui.hold_button_height(w, label)
            }
        }
    }
}

/// What the step-flow template draws, filled once for every flow (04 §5, rule V12). Its fields
/// are private and it is built only by `new` and the `with_*` methods, which
/// `disallowed-methods` lets only the presentation kernel's fill call.
pub struct FlowModel<'s, A> {
    heading: Shown<'s>,
    title: Shown<'s>,
    card: Content<'s, A>,
    choices: Vec<ChoiceRow<'s, A>>,
    under: Option<Content<'s, A>>,
    back: Offered<A>,
    before: Option<(Shown<'s>, Shown<'s>)>,
    again: Option<A>,
    cancel: Option<Offered<A>>,
    asking: Option<Box<DialogModel<'s, A>>>,
    refused: Option<Shown<'s>>,
    busy: Option<BusyModel<'s>>,
    reach: Reach,
    /// The anchor of the fade through.
    step: Anchor,
    words: FlowWords<'s>,
    lead: Option<ChoiceRow<'s, A>>,
    heads: Vec<Shown<'s>>,
    /// Which pane the scroll is kept for: the flow's, new at each Back that steps back, so one
    /// scroll runs through the forward steps and a fresh one starts at its top.
    pane: u32,
    chip: Option<Chip<'s, A>>,
    note: Option<Shown<'s>>,
    forward: Option<Forward<'s, A>>,
    pick: Option<Pick<'s, A>>,
    take: Option<(Shown<'s>, Content<'s, A>)>,
    foot: Option<Content<'s, A>>,
    sheet: Option<ChoicesSheet<A>>,
    /// Practice's aids the step hands the frame, and its lines: carried, never drawn here.
    aids: (Vec<Aid<'s, A>>, Vec<Shown<'s>>),
}

impl<'s, A> FlowModel<'s, A> {
    /// Whether the lead row stands in Your choices: it never stands alone, so a flow with no
    /// row yet shows no pane for it.
    fn has_lead(&self) -> bool {
        self.lead.is_some() && !self.choices.is_empty()
    }

    /// The fields every flow has: the heading, the step's title and card, Back, the flow's reach,
    /// the anchor of the fade through and the words the template draws. The rest is named by the `with_*` methods.
    pub fn new(
        heading: Shown<'s>,
        title: Shown<'s>,
        card: Content<'s, A>,
        back: Offered<A>,
        reach: Reach,
        step: Anchor,
        words: FlowWords<'s>,
    ) -> Self {
        Self {
            heading,
            title,
            card,
            choices: Vec::new(),
            under: None,
            back,
            before: None,
            again: None,
            cancel: None,
            asking: None,
            refused: None,
            busy: None,
            reach,
            step,
            words,
            lead: None,
            heads: Vec::new(),
            pane: 0,
            chip: None,
            note: None,
            forward: None,
            pick: None,
            take: None,
            foot: None,
            sheet: None,
            aids: (Vec::new(), Vec::new()),
        }
    }

    /// Another feature's part of the step on show, filled by the composite that hosts it: `blocks`
    /// stand in the step's card after the last block `after` says, at its end where none does.
    pub fn fill_card(&mut self, after: impl Fn(&Block<'s, A>) -> bool, blocks: Vec<Block<'s, A>>) {
        let card = &mut self.card.0;
        let at = card.iter().rposition(after).map_or(card.len(), |i| i + 1);
        card.splice(at..at, blocks);
    }

    /// Practice's aids of the step on show and its lines, for the frame to stand in the host
    /// strip; the template draws none of them.
    pub fn with_aids(mut self, buttons: Vec<Aid<'s, A>>, lines: Vec<Shown<'s>>) -> Self {
        self.aids = (buttons, lines);
        self
    }

    /// The aids handed with [`FlowModel::with_aids`], for the frame.
    pub fn aids(&self) -> (&[Aid<'s, A>], &[Shown<'s>]) {
        (&self.aids.0, &self.aids.1)
    }

    /// Your choices: one row for each step answered or still to answer.
    pub fn with_choices(mut self, choices: Vec<ChoiceRow<'s, A>>) -> Self {
        self.choices = choices;
        self
    }

    /// The wallet or key the flow is on: the first row of Your choices.
    pub fn with_lead(mut self, lead: ChoiceRow<'s, A>) -> Self {
        self.lead = Some(lead);
        self
    }

    /// The steps before step 1, each read by its title alone: Your choices lists them first,
    /// after the lead, with no answer and no press.
    pub fn with_heads(mut self, heads: Vec<Shown<'s>>) -> Self {
        self.heads = heads;
        self
    }

    /// Which pane the scroll is kept for (the runner's count of Backs that stepped back).
    pub fn with_pane(mut self, pane: u32) -> Self {
        self.pane = pane;
        self
    }

    /// The chip at the head of the card.
    pub fn with_chip(mut self, chip: Chip<'s, A>) -> Self {
        self.chip = Some(chip);
        self
    }

    /// The line under the chip, with a primary bar at its left.
    pub fn with_note(mut self, note: Shown<'s>) -> Self {
        self.note = Some(note);
        self
    }

    /// The forward action: at the card's end on the wide layout, pinned at the small panel's
    /// foot in the pin bar.
    pub fn with_forward(mut self, forward: ButtonsModel<'s, A>) -> Self {
        self.forward = Some(Forward::Buttons(forward));
        self
    }

    /// The forward action where the act is a hold (DESIGN §2 principle 7): the same place as
    /// [`FlowModel::with_forward`]'s button, drawn as the hold control, so its press is sent only
    /// when the hold completes (V31).
    pub fn with_forward_hold(mut self, hold: HoldModel<'s, A>) -> Self {
        self.forward = Some(Forward::Hold(hold));
        self
    }

    /// The open step's pick: it stands inside Your choices, under the rows made, where the pair
    /// stands, and in the step's card, before its blocks, where it does not (F351).
    pub fn with_pick(mut self, pick: Pick<'s, A>) -> Self {
        self.pick = Some(pick);
        self
    }

    /// The last step's take-away: it stands inside Your choices, under the rows, where the pair
    /// stands, and after the step's card where it does not (F351).
    pub fn with_take(mut self, take: Take<'s, A>) -> Self {
        self.take = Some(take.placed());
        self
    }

    /// What stands pinned at the foot of Your choices' pane, under a hairline and outside what
    /// scrolls; in the scroll after what is under the rows where under three rows would fit above
    /// it, and after the card's content where no pane stands.
    pub fn with_foot(mut self, foot: Content<'s, A>) -> Self {
        self.foot = Some(foot);
        self
    }

    /// Your choices as the bar's button and a sheet on a one-column window.
    pub fn with_choices_sheet(mut self, sheet: ChoicesSheet<A>) -> Self {
        self.sheet = Some(sheet);
        self
    }

    /// The content under the card.
    pub fn with_under(mut self, under: Content<'s, A>) -> Self {
        self.under = Some(under);
        self
    }

    /// The step before the open one, by name and as "Back to" it, which the bar's way back
    /// reads; none on the first step, whose Back leaves the flow.
    pub fn with_before(mut self, name: Shown<'s>, phrase: Shown<'s>) -> Self {
        self.before = Some((name, phrase));
        self
    }

    /// What the mouse's forward button presses: the step Back left, opened again.
    pub fn with_again(mut self, again: A) -> Self {
        self.again = Some(again);
        self
    }

    /// The Cancel the flow offers.
    pub fn with_cancel(mut self, cancel: Offered<A>) -> Self {
        self.cancel = Some(cancel);
        self
    }

    /// The dialog the flow is asking.
    pub fn with_asking(mut self, asking: Box<DialogModel<'s, A>>) -> Self {
        self.asking = Some(asking);
        self
    }

    /// The refusal the flow shows.
    pub fn with_refused(mut self, refused: Shown<'s>) -> Self {
        self.refused = Some(refused);
        self
    }

    /// The Cancel sheet the model carries, for a test of the fill to read.
    pub fn asking_sheet(&self) -> Option<&DialogModel<'s, A>> {
        self.asking.as_deref()
    }

    /// The rows of Your choices the model carries, for a test of the fill to read.
    pub fn choice_rows(&self) -> &[ChoiceRow<'s, A>] {
        &self.choices
    }

    /// Whether the model carries a foot, for a test of the fill to read.
    pub fn has_foot(&self) -> bool {
        self.foot.is_some()
    }

    /// Whether the forward action is drawn as a hold, for a test of the fill to read.
    pub fn forward_is_hold(&self) -> bool {
        matches!(self.forward, Some(Forward::Hold(_)))
    }

    /// The sheet of Your choices the model carries, for a test of the fill to read.
    pub fn sheet(&self) -> Option<&ChoicesSheet<A>> {
        self.sheet.as_ref()
    }

    /// The busy line the model carries, for a test of the fill to read.
    pub fn busy_line(&self) -> Option<&BusyModel<'s>> {
        self.busy.as_ref()
    }

    /// The busy line the flow shows while it works.
    pub fn with_busy(mut self, busy: BusyModel<'s>) -> Self {
        self.busy = Some(busy);
        self
    }
}

/// The anchor the card's scroll is kept by: one for each step in each pane, so a step just opened
/// starts at its top, and so does one the flow went back to (a Back that steps back, Change the
/// plan: the kernel's new pane) rather than at the scroll it was left at (the fade through is
/// `FlowModel::step` itself).
fn card_scroll(step: Anchor, pane: u32) -> Anchor {
    Anchor {
        scope: "flow card",
        n: step.n.wrapping_add(pane.wrapping_mul(256)),
    }
}

/// The step count at the right of the title line, and the title wrapped in what it leaves.
/// Returns the height, the gap under it counted.
fn heading<A: Pressed>(
    m: &FlowModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let lh = ui.line_as(TITLE_M);
    let count = m.heading.as_str();
    let count_w = ui.showing(&m.heading, |ui| ui.measure_as(BODY_S, count));
    let th = ui.showing(&m.title, |ui| {
        ui.wrap_as(
            (x, y, w - count_w - GAP - 2.0),
            TITLE_M,
            Role::OnSurface,
            m.title.as_str(),
        )
    });
    ui.showing(&m.heading, |ui| {
        ui.text_right_as((x + w, y, lh), BODY_S, Role::OnSurfaceVariant, count);
    });
    th + GAP + 2.0
}

/// The flow's ways from its open step, for the top app bar: Back named after the step before
/// (a refused one still presses, and the runtime says why at this foot), or on the first step
/// Back that leaves the flow where the flow takes it, else the page's own way back stays; Cancel
/// while the flow offers it; the mouse's forward button's step Back left.
fn way<A: Pressed>(m: &FlowModel<'_, A>, one_column: bool, labelled: bool) -> FlowWay<A> {
    let press = |offered: &Offered<A>| match offered {
        Offered::Yes(a) | Offered::Refused(a, _) => Some(a.clone()),
        Offered::No => None,
    };
    let back = match (&m.back, &m.before) {
        (Offered::Yes(a), _) | (Offered::Refused(a, _), Some(_)) => Some(a.clone()),
        _ => None,
    };
    FlowWay {
        before: m
            .before
            .as_ref()
            .map(|(name, phrase)| (name.kept(), phrase.kept())),
        back,
        cancel: m
            .cancel
            .as_ref()
            .and_then(press)
            .map(|a| (m.words.cancel.kept(), a)),
        again: m.again.clone(),
        // Where no pane holds Your choices (one column), its button stands on the bar while the
        // sheet is shut; the open sheet takes Back and Escape itself.
        choices: m
            .sheet
            .as_ref()
            .filter(|s| {
                (one_column || m.reach == Reach::Wide(Width::Full))
                    && !s.open
                    && !m.choices.is_empty()
            })
            .map(|s| (m.words.your_choices.kept(), s.show.clone(), labelled)),
    }
}

/// The busy line as it is drawn: the moving bar holds still under Reduce motion, whatever phase
/// the model carries.
fn busy_line<A: Pressed>(busy: &BusyModel<'_>, ui: &mut Ui<'_, A>, at: (f32, f32, f32)) -> f32 {
    if ui.reduce_motion() {
        return status::draw_busy(&busy.still(), ui, at);
    }
    status::draw_busy(busy, ui, at)
}

/// The foot of a step: the refusal's line (the runner's refusal of Forward, else the refused
/// press the runtime kept for the page, 04 §12.6.2) and the busy line while the flow works.
/// Returns the height.
fn foot<A: Pressed>(m: &FlowModel<'_, A>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
    let mut cy = y;
    // A reason kept for a press on another step is not this step's (04 §12.6.2).
    ui.refusal_shows(ui.layer, m.step);
    let kept = ui.take_refusal(ui.layer);
    if let Some(refused) = m.refused.as_ref().or(kept.as_ref()) {
        cy += status::draw_refused(refused, ui, (x, cy, w)) + GAP;
    }
    if let Some(busy) = &m.busy {
        cy += busy_line(busy, ui, (x, cy, w)) + GAP;
    }
    cy - y
}

/// The chip at the head of the card and the line under it. Where the pair stands (`under` false)
/// and the lead row names the wallet in Your choices, the chip is not drawn. Returns the height.
fn chip_and_note<A: Pressed>(
    m: &FlowModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    under: bool,
) -> f32 {
    let mut cy = y;
    if let Some(chip) = m.chip.as_ref().filter(|_| !(m.has_lead() && !under)) {
        let press = match &chip.offered {
            Some(Offered::Yes(a) | Offered::Refused(a, _)) => Some(a.clone()),
            _ => None,
        };
        ui.showing(&chip.label, |ui| {
            let label = ui.fit_as(BODY_S, chip.label.as_str(), w - 34.0);
            ui.chip_press(
                x,
                cy,
                label.as_str(),
                (
                    Role::OnSecondaryContainer.paint(),
                    Role::SecondaryContainer.paint(),
                ),
                press,
            );
        });
        cy += if ui.compact { 36.0 } else { TAG_H + PAD };
    }
    if let Some(note) = &m.note {
        let (inset, gap) = if ui.compact {
            (12.0, 14.0)
        } else {
            (14.0, 20.0)
        };
        let nh = ui.showing(note, |ui| {
            ui.wrap_as(
                (x + inset, cy, w - inset),
                BODY_S,
                Role::OnSurfaceVariant,
                note.as_str(),
            )
        });
        ui.fill(x, cy, 3.0, nh, 1.5, Role::Primary);
        cy += nh + gap;
    }
    cy - y
}

/// The step: its chip and note, heading and title, the card, the forward action at the card's
/// end (unless `pinned` in the small panel's bar), what is under the card and the flow's foot
/// where no pane holds them (`under`), and the refusal and busy lines unless the pane's pinned
/// foot has them (`notes` false). Returns the height.
pub(crate) fn column<A: Pressed>(
    m: &FlowModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    (pinned, under, notes): (bool, bool, bool),
) -> f32 {
    let mut cy = y;
    cy += chip_and_note(m, ui, (x, cy, w), under);
    cy += heading(m, ui, (x, cy, w));
    // Where no pane stands, the step's pick stands in its card, before the card's own blocks.
    if let (true, Some(p)) = (under, &m.pick) {
        cy += pick(p, ui, (x, cy, w)) + GAP;
    }
    cy += content::draw(&m.card, ui, (x, cy, w)) + GAP;
    if let (false, Some(forward)) = (pinned, &m.forward) {
        cy += forward.draw(!ui.compact, ui, (x, cy, w)) + GAP;
    }
    if let (true, Some((head, body))) = (under, &m.take) {
        ui.showing(head, |ui| {
            ui.text_as(x, cy, LABEL_L, Role::OnSurfaceVariant, head.as_str());
        });
        cy += ui.line_as(LABEL_L) + GRID;
        cy += content::draw(body, ui, (x, cy, w)) + GAP;
    }
    if let (true, Some(under)) = (under, &m.under) {
        cy += content::draw(under, ui, (x, cy, w)) + GAP;
    }
    if let (true, Some(own)) = (under, &m.foot) {
        cy += content::draw(own, ui, (x, cy, w)) + GAP;
    }
    if notes {
        cy += foot(m, ui, (x, cy, w));
    }
    cy - y
}

/// A step before step 1: its title alone, no answer and no press.
fn head_row<A: Pressed>(title: &Shown<'_>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
    let lh = ui.line_as(BODY_S);
    ui.showing(title, |ui| {
        let t = ui.fit_as(BODY_S, title.as_str(), w);
        ui.text_as(
            x,
            y + (CHOICES_ROW - lh) / 2.0,
            BODY_S,
            Role::OnSurfaceVariant,
            &t,
        );
    });
    CHOICES_ROW
}

/// One row of Your choices: the step's title over its answer, a press over the row. An address
/// answer is drawn whole in the narrow form and grows the row; the rows under it follow. Returns
/// the height of the row and what is under it.
fn choice_row<A: Pressed>(
    row: &ChoiceRow<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    says: bool,
) -> f32 {
    let lh = ui.line_as(BODY_S);
    let pad = ((CHOICES_ROW - 2.0 * lh) / 2.0).max(GAP_SMALL);
    let answer_role = if row.mono { BODY_S.mono() } else { BODY_S };
    // A title too long for the row wraps onto more lines, never cut (`main` e6636ed97); the row
    // grows by them.
    let title_h = ui
        .showing(&row.title, |ui| {
            ui.wrap_height_as(BODY_S, row.title.as_str(), w)
        })
        .max(lh);
    let more = title_h - lh;
    let height = more
        + if row.address {
            let wide = ui.showing(&row.answer, |ui| {
                address::narrow_height(row.answer.as_str(), ui, w)
            });
            CHOICES_ROW.max(2.0 * pad + lh + wide)
        } else if row.wrap {
            let tall = ui.showing(&row.answer, |ui| {
                ui.wrap_height_as(answer_role, row.answer.as_str(), w)
            });
            CHOICES_ROW.max(2.0 * pad + lh + tall)
        } else {
            CHOICES_ROW
        };
    ui.offered(&row.offered, |ui, press, dimmed| {
        // A row that only says (the lead without a press) is not a refused one.
        let dimmed = dimmed && !(says && matches!(row.offered, Offered::No));
        if let Some(action) = press {
            ui.press(
                Shape::new(x - GAP, y, w + 2.0 * GAP, height, 0.0),
                Role::OnSurface.paint(),
                action,
            );
        }
        let top = if row.address || row.wrap {
            y + pad
        } else {
            y + (CHOICES_ROW - 2.0 * lh) / 2.0
        };
        if row.current {
            ui.fill(
                x - GAP,
                y,
                w + 2.0 * GAP,
                height,
                SHAPE_S,
                Role::SecondaryContainer,
            );
        }
        let (label, value) = match (row.current, dimmed) {
            (true, _) => (Role::OnSecondaryContainer, Role::OnSecondaryContainer),
            (false, true) => (Role::OnSurfaceVariant, Role::OnSurfaceVariant),
            (false, false) => (Role::OnSurfaceVariant, Role::OnSurface),
        };
        ui.showing(&row.title, |ui| {
            ui.wrap_as((x, top, w), BODY_S, label, row.title.as_str());
        });
        let top = top + more;
        if row.address {
            let quiet = if row.current { value } else { label };
            ui.showing(&row.answer, |ui| {
                address::draw_narrow(row.answer.as_str(), ui, (x, top + lh, w), (value, quiet));
            });
            return;
        }
        if row.wrap {
            ui.showing(&row.answer, |ui| {
                ui.wrap_as((x, top + lh, w), answer_role, value, row.answer.as_str());
            });
            return;
        }
        ui.showing(&row.answer, |ui| {
            let a = ui.fit_as(answer_role, row.answer.as_str(), w);
            ui.text_as(x, top + lh, answer_role, value, &a);
        });
    });
    let mut used = height;
    for sub in &row.subs {
        used += sub_row(sub, ui, (x, y + used, w));
    }
    used
}

/// A key under a step's row: its fingerprint in the mono face, whole; its name in the body face,
/// which is what is cut to fit; its mark whole at the row's end in the primary role. A name that
/// could read as the mark is left out. A row that holds an address is `address_sub`'s.
fn sub_row<A: Pressed>(sub: &SubRow<'_, A>, ui: &mut Ui<'_, A>, (x, y, w): (f32, f32, f32)) -> f32 {
    if let Some(address) = &sub.address {
        return address_sub(sub, address, ui, (x, y, w));
    }
    ui.offered(&sub.offered, |ui, press, dimmed| {
        if let Some(action) = press {
            ui.press(
                Shape::new(x - GAP, y, w + 2.0 * GAP, CHOICES_ROW, 0.0),
                Role::OnSurface.paint(),
                action,
            );
        }
        let ink = if dimmed {
            Role::OnSurfaceVariant
        } else {
            Role::OnSurface
        };
        let at = x + GAP;
        let band = (at, y, CHOICES_ROW);
        let fp_w = ui.showing(&sub.fingerprint, |ui| {
            ui.text_mid_as(band, BODY_S.mono(), ink, sub.fingerprint.as_str())
        });
        let mark_w = sub.mark.as_ref().map_or(0.0, |mark| {
            ui.showing(mark, |ui| {
                let mw = ui.measure_as(BODY_S, mark.as_str());
                ui.text_right_as(
                    (x + w, y, CHOICES_ROW),
                    BODY_S,
                    Role::Primary,
                    mark.as_str(),
                );
                mw + GAP
            })
        });
        let reads_as_mark = sub
            .mark
            .as_ref()
            .is_some_and(|mark| mark.as_str().eq_ignore_ascii_case(sub.name.as_str()));
        if !reads_as_mark && !sub.name.as_str().is_empty() {
            let room = w - GAP - fp_w - GAP - mark_w;
            ui.showing(&sub.name, |ui| {
                let name = ui.fit_as(BODY_S, sub.name.as_str(), room);
                ui.text_mid_as((at + fp_w + GAP, y, CHOICES_ROW), BODY_S, ink, &name);
            });
        }
    });
    CHOICES_ROW
}

/// An address under a step's row: what it is in the body face, cut to fit, and under it the
/// address whole in the narrow form (DESIGN §4.5), the row growing in height and never cut, as an
/// address answer of a step's own row is drawn. Returns the height.
fn address_sub<A: Pressed>(
    sub: &SubRow<'_, A>,
    address: &Shown<'_>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let lh = ui.line_as(BODY_S);
    let pad = ((CHOICES_ROW - 2.0 * lh) / 2.0).max(GAP_SMALL);
    let at = x + GAP;
    let room = w - GAP;
    let wide = ui.showing(address, |ui| {
        address::narrow_height(address.as_str(), ui, room)
    });
    let height = CHOICES_ROW.max(2.0 * pad + lh + wide);
    ui.offered(&sub.offered, |ui, press, dimmed| {
        if let Some(action) = press {
            ui.press(
                Shape::new(x - GAP, y, w + 2.0 * GAP, height, 0.0),
                Role::OnSurface.paint(),
                action,
            );
        }
        let full = if dimmed {
            Role::OnSurfaceVariant
        } else {
            Role::OnSurface
        };
        ui.showing(&sub.name, |ui| {
            let label = ui.fit_as(BODY_S, sub.name.as_str(), room);
            ui.text_as(at, y + pad, BODY_S, Role::OnSurfaceVariant, &label);
        });
        ui.showing(address, |ui| {
            address::draw_narrow(
                address.as_str(),
                ui,
                (at, y + pad + lh, room),
                (full, Role::OnSurfaceVariant),
            );
        });
    });
    height
}

/// The pane: Your choices (the lead row, the heads, then a row for each step), and inside it,
/// under the rows made, the open step's pick and the last step's take-away (F351); then, where
/// `with_under`, what the flow keeps under them, and the foot where it is not pinned (`pinned`
/// false). Returns the height.
fn choices<A: Pressed>(
    m: &FlowModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    (with_under, pinned): (bool, bool),
) -> f32 {
    let mut cy = y;
    let label = |ui: &mut Ui<'_, A>, y: f32, s: &Shown<'_>| {
        ui.showing(s, |ui| {
            ui.text_as(x, y, LABEL_L, Role::OnSurfaceVariant, s.as_str());
        });
        ui.line_as(LABEL_L) + GRID
    };
    if !m.choices.is_empty() || m.pick.is_some() || m.take.is_some() {
        cy += label(ui, cy, &m.words.your_choices);
        // The lead stands where the pair does; under the card the chip names the wallet.
        if let (true, Some(lead)) = (with_under, &m.lead) {
            cy += choice_row(lead, ui, (x, cy, w), true);
        }
        for head in &m.heads {
            cy += head_row(head, ui, (x, cy, w));
        }
        for row in &m.choices {
            cy += choice_row(row, ui, (x, cy, w), false);
        }
        // A question with no row and no way in under it is not asked in the pane: the card holds
        // what answers it.
        if let Some(p) = m.pick.as_ref().filter(|p| !p.is_empty()) {
            cy += GAP;
            cy += pick(p, ui, (x, cy, w));
        }
        if let Some((head, body)) = &m.take {
            cy += GAP;
            cy += label(ui, cy, head);
            cy += content::draw(body, ui, (x, cy, w));
        }
    }
    if let (true, Some(under)) = (with_under, &m.under) {
        cy += GAP + content::draw(under, ui, (x, cy + GAP, w));
    }
    if let (true, false, Some(own)) = (with_under, pinned, &m.foot) {
        cy += GAP + content::draw(own, ui, (x, cy + GAP, w));
    }
    cy - y
}

/// What the pane keeps pinned at its foot: the refusal and busy lines of the step, then the flow's
/// foot. Returns the height.
fn pinned_foot<A: Pressed>(
    m: &FlowModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let mut cy = y;
    cy += foot(m, ui, (x, cy, w));
    if let Some(own) = &m.foot {
        cy += content::draw(own, ui, (x, cy, w)) + GAP;
    }
    cy - y
}

/// The cancel dialog over the page: only its presses are taken.
fn asking<A: Pressed>(m: &FlowModel<'_, A>, ui: &mut Ui<'_, A>, (cw, h): (f32, f32)) {
    let Some(dialog) = &m.asking else { return };
    let id = Anchor {
        scope: "flow asking",
        n: m.step.n,
    };
    ui.clear_hits();
    ui.backdrop(id);
    ui.add_sheet(id);
    ui.layer += 1;
    sheet::dialog(dialog, ui, (0.0, cw, h));
}

/// Draws the step-flow template in the room the screen template left it: on the small panel the
/// page of the step (`compact`), else the card with Your choices beside it where the room holds
/// both, under it where it does not; over them the asking dialog. Its Back and Cancel are recorded
/// for the top app bar.
pub fn draw<A: Pressed>(m: &FlowModel<'_, A>, ui: &mut Ui<'_, A>) {
    // A pane stands only on the wide layout; every other window has one column, and Your
    // choices is the bar's button and the sheet. The bar labels the button but on the small panel.
    ui.flow_way(way(m, ui.compact || !ui.wide_layout(), !ui.small_panel()));
    let room = page_room(ui);
    if ui.compact {
        compact::page(m, ui, room);
    } else {
        wide(m, ui, room);
    }
    choices_sheet::draw(m, ui, room);
    asking(m, ui, room);
}

/// The wide layout: the card at its place and Your choices in a pane beside it. A `Wide` flow
/// stands the card at the navigation's edge with the pane at its right on every step; a `Full`
/// step has no pane, and Your choices is the sheet.
fn wide<A: Pressed>(m: &FlowModel<'_, A>, ui: &mut Ui<'_, A>, (cw, h): (f32, f32)) {
    let (is_wide, full) = match m.reach {
        Reach::Column => (false, false),
        Reach::Wide(w) => (true, w == Width::Full),
    };
    let wants_pane = !m.choices.is_empty()
        || m.pick.is_some()
        || m.take.is_some()
        || m.under.is_some()
        || m.foot.is_some();
    // A pane stands only where the layout is wide: the pair where the room holds it, else the
    // pane at the card's right; a Wide flow's card stands at the navigation's edge.
    // Beside Guide's pane the pair stands as the pane container places it: Your choices stays
    // and the card ends left of Guide's room.
    let guide = ui.guide_stands() && panes::holds_guide(cw, ui.session_pane_xl());
    let pair = if full || !wants_pane || !ui.wide_layout() {
        None
    } else if is_wide {
        Some(panes::at_edge(cw, guide))
    } else {
        // The joined card (F350 point 7): Your choices stands where the session pane stands, at
        // its width, and the step in the menu pane's place; a pane never narrows in a flow, so
        // where the two do not fit the pane stands at the card's right.
        Some(
            panes::fixed(cw, ui.session_pane_xl(), guide)
                .unwrap_or_else(|| panes::pane_at_right(cw, guide)),
        )
    };
    // The pair glides as Guide's pane comes or goes, or the window changes (the container keys
    // and times it).
    let pair = pair.map(|p| panes::glided_pair(ui, p));
    let (x, w) = match (&pair, m.reach) {
        (Some(p), Reach::Wide(Width::Column)) => (p.card_x, p.card_w.min(COLUMN_MAX)),
        // The step's column is the menu content's, centred in the menu pane; a step stands
        // where the menu's content stood.
        (Some(p), Reach::Column) if p.pane_left() => {
            let (offset, w) = panes::column(p.card_w);
            (p.card_x + offset.max(FLOW_DIVIDER_CLEAR - p.gap / 2.0), w)
        }
        (Some(p), _) => (p.card_x, p.card_w),
        (None, Reach::Column) => {
            let w = (cw - 2.0 * MARGIN_WIDE).min(COLUMN_MAX);
            ((cw - w) / 2.0, w)
        }
        (None, Reach::Wide(Width::Column)) => {
            (MARGIN_WIDE, (cw - 2.0 * MARGIN_WIDE).min(COLUMN_MAX))
        }
        (None, Reach::Wide(_)) => (MARGIN_WIDE, cw - 2.0 * MARGIN_WIDE),
    };
    // The pane stands at the card's right where the flow is wide.
    let at_right = pair.is_some_and(|p| !p.pane_left());
    let under = pair.is_none();
    // The flow's one card, raised at level 3 (F331): round both panes of the pair, round the
    // one column otherwise. Its content starts half a padding lower than a flat page's.
    let content_top = PAGE_TOP_BAR + PAD / 2.0;
    let (_, clip_end) = panes::limits(true, false, content_top, h);
    // What scrolls stands in the card's flat part, a corner's radius inside its foot, so a moved
    // frame moves nothing of the card's shape.
    let view_end = clip_end - SHAPE_L;
    // The pinned foot: the height it takes under the pane's hairline, and whether the room above
    // it holds three rows at least; where not, the foot is drawn in the scroll.
    let foot_h = pair.filter(|_| m.foot.is_some()).map_or(0.0, |p| {
        let pw = p.pane_w - 2.0 * CHOICES_INSET;
        GAP + ui.measured(|ui| pinned_foot(m, ui, (0.0, 0.0, pw)))
    });
    let pinned =
        foot_h > 0.0 && clip_end - PAD - content_top - foot_h >= CHOICES_FOOT_ROWS * CHOICES_ROW;
    // A full-width step's content fills the room, and its list (the backup board's) stands in a
    // pane at its right.
    let beside = (full && is_wide).then(|| panes::pane_beside_work(w));
    ui.set_pane_beside(beside);
    let column_need = ui.measured(|ui| column(m, ui, (x, 0.0, w), (false, under, !pinned)));
    ui.set_pane_beside(None);
    let pane_need = pair.map_or(0.0, |p| {
        let (px, pw) = (p.pane_x + CHOICES_INSET, p.pane_w - 2.0 * CHOICES_INSET);
        let rows = ui.measured(|ui| choices(m, ui, (px, 0.0, pw), (true, pinned)));
        rows + if pinned { foot_h } else { 0.0 }
    });
    // The card ends level, where the longer side ends, at most a padding above the window's foot.
    let longer = panes::level(column_need, pane_need, clip_end - PAD - content_top);
    let (left, right) = match (pair, is_wide) {
        (Some(p), true) => (p.card_x, p.pane_x + p.pane_w),
        (None, true) => (MARGIN_WIDE, cw - MARGIN_WIDE),
        (Some(p), false) if p.pane_left() => (p.pane_x, p.card_x + p.card_w),
        (Some(p), false) => (p.card_x, p.pane_x + p.pane_w),
        (None, false) => (x, x + w),
    };
    panes::pair_card(ui, (left, right), (content_top, content_top + longer));
    // The step's place is the card's: a change of step fades through there alone (04 §8.3).
    let card_at = ui.rect(left, content_top, right - left, longer);
    ui.c.push_clip(card_at);
    ui.anchor(m.step);
    ui.c.pop_clip();
    ui.set_step(m.step);
    let on_card = |region: Region| {
        region
            .on(Role::SurfaceContainerLow)
            .fades_into(Role::SurfaceContainerLow)
    };
    // The step's side runs from the divider (a padding outside the column where there is none)
    // to the card's right edge.
    let from = pair.map_or(x - PAD, |p| {
        if at_right {
            x - PAD
        } else {
            p.card_x - p.gap / 2.0
        }
    });
    let to = pair.map_or(right + PAD, |p| {
        if at_right {
            p.pane_x - p.gap / 2.0
        } else {
            p.card_x + p.card_w + PAD
        }
    });
    let clip = ui.rect(from, content_top, to - from, view_end - content_top);
    let open = ui.region_open(on_card(Region::new(card_scroll(m.step, m.pane), clip)));
    ui.set_pane_beside(beside);
    let used = column(m, ui, (x, content_top, w), (false, under, !pinned));
    ui.set_pane_beside(None);
    ui.region_close(open, content_top + used + FLOW_END_PAD - clip_end);
    if let Some(p) = pair {
        let (px, pw) = (p.pane_x + CHOICES_INSET, p.pane_w - 2.0 * CHOICES_INSET);
        let id = Anchor {
            scope: "flow choices",
            n: m.pane,
        };
        let divider = if at_right {
            p.pane_x - p.gap / 2.0
        } else {
            p.pane_x + p.pane_w + p.gap / 2.0
        };
        // With the foot pinned, what scrolls ends above it, at the card's own end.
        let bottom = (content_top + longer).min(view_end);
        let (scroll_end, past) = if pinned {
            (bottom - foot_h, bottom - foot_h)
        } else {
            (view_end, clip_end)
        };
        let (pane_from, pane_to) = if at_right {
            (divider, p.pane_x + p.pane_w + PAD)
        } else {
            (p.pane_x - PAD, divider)
        };
        let clip = ui.rect(
            pane_from,
            content_top,
            pane_to - pane_from,
            scroll_end - content_top,
        );
        ui.session_pane_at(
            (
                pane_from,
                content_top,
                pane_to - pane_from,
                scroll_end - content_top,
            ),
            true,
        );
        let open = ui.region_open(on_card(Region::new(id, clip)));
        let used = choices(m, ui, (px, content_top, pw), (true, pinned));
        ui.region_close(open, content_top + used + CHOICES_INSET - past);
        if pinned {
            ui.fill(
                px,
                scroll_end,
                pw,
                CHOICES_HAIRLINE,
                0.0,
                Role::OutlineVariant,
            );
            pinned_foot(m, ui, (px, scroll_end + GAP, pw));
        }
        panes::divider(ui, (divider, content_top - PAD, content_top + longer + PAD));
    }
}

mod choices_sheet;
mod compact;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "V12: the tests stand in for the presentation kernel's fill"
)]
mod tests {
    use super::*;
    use faraday_atoms::button::{ButtonModel, Style};
    use faraday_atoms::ui::testing::{Canvas, P, at_rest, canvas, canvas_sized, frame, ink_texts};
    use faraday_molecules::buttons::ButtonsModel;
    use faraday_organisms::content::Block;
    use faraday_organisms::sheet::{Head, SheetModel};

    const STEP: Anchor = Anchor {
        scope: "test step",
        n: 3,
    };

    fn button(label: &'static str, style: Style, press: u8) -> ButtonModel<'static, P> {
        ButtonModel {
            label: Shown::plain(label),
            style,
            offered: Offered::Yes(P(press)),
            chosen: false,
            icon: None,
        }
    }

    /// A flow of a card of `lines` headings and a forward button (press 1), one row of Your choices
    /// (press 2), Back (3) and Cancel (4).
    fn flow(lines: usize) -> FlowModel<'static, P> {
        let blocks: Vec<Block<'static, P>> = (0..lines)
            .map(|_| Block::Heading(Shown::plain("A line of what the step says")))
            .collect();
        FlowModel::new(
            Shown::plain("Step 2 of 4"),
            Shown::plain("Choose"),
            Content(blocks),
            Offered::Yes(P(3)),
            Reach::Column,
            STEP,
            FlowWords {
                your_choices: Shown::plain("Your choices"),
                cancel: Shown::plain("Cancel"),
                close: Shown::plain("Close"),
            },
        )
        .with_choices(vec![ChoiceRow {
            title: Shown::plain("Kind"),
            answer: Shown::plain("Single"),
            offered: Offered::Yes(P(2)),
            current: false,
            mono: false,
            address: false,
            wrap: false,
            subs: Vec::new(),
        }])
        .with_cancel(Offered::Yes(P(4)))
        .with_forward(ButtonsModel::row(vec![button("Next", Style::Filled, 1)]))
    }

    /// Invariant: An answer of Your choices that the flow asks to wrap is drawn whole, its end on a line of its own where the row is too narrow; one not asked is cut to the row.
    /// Regression: Check a signer's answer, a file's name then that it changed or left Files, cut at the row's end, so the warning was not drawn (main a7fef6f08).
    /// Owner: kit
    #[test]
    fn an_answer_asked_to_wrap_is_drawn_whole() {
        const SAYS: &str = "changed or no longer in Files";
        let answer = "a-transaction-signed-by-the-coordinator-with-a-long-name.psbt · changed or no longer in Files";
        let drawn = |wrap: bool| {
            let mut c = canvas_sized(160, (1300, 700));
            let mut m = flow(2);
            m.choices[0].answer = Shown::plain(answer);
            m.choices[0].wrap = wrap;
            let _ = frame(&mut c, &at_rest(None), |ui| draw(&m, ui));
            ink_texts(&c).join(" ")
        };
        assert!(drawn(true).contains(SAYS), "{}", drawn(true));
        assert!(
            !drawn(false).contains(SAYS),
            "the row is wide enough to hold it whole"
        );
    }

    /// Invariant: A step's title too long for its row of Your choices is drawn whole on more lines, and the row's press still opens the step.
    /// Regression: A long step title, Spend's Collect partial signatures at a large text size, was cut at the row's end (main e6636ed97).
    /// Owner: kit
    #[test]
    fn a_long_step_title_is_drawn_whole() {
        const TITLE: &str = "Collect the partial signatures of every cosigner of the wallet";
        let mut c = canvas_sized(160, (1300, 700));
        let mut m = flow(2);
        m.choices[0].title = Shown::plain(TITLE);
        let out = frame(&mut c, &at_rest(None), |ui| draw(&m, ui));
        assert!(
            ink_texts(&c).join(" ").contains(TITLE),
            "{:?}",
            ink_texts(&c)
        );
        assert!(
            out.hits.iter().any(|h| h.press == P(2)),
            "the row opens its step"
        );
    }

    /// Invariant: On the small panel the forward action stands in the pin bar at the panel's foot however long the card is, and the card scrolls above it.
    /// Regression: The forward action drawn at the card's end, scrolled out of reach on a long step.
    /// Owner: kit
    #[test]
    fn the_small_panels_forward_action_stands_at_the_foot() {
        let mut c = canvas(160);
        let m = flow(40);
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = true;
            draw(&m, ui);
        });
        let next = out.hits.iter().find(|h| h.press == P(1)).expect("Next");
        assert!(next.rect.y > 480 - 64, "Next at {}", next.rect.y);
    }

    /// Invariant: A step whose onward act is a hold draws its forward action as the hold control, on the wide layout and in the small panel's pin bar alike, so its press is a hold the runtime sends only when the hold completes; a step whose act is not a hold draws a plain button.
    /// Regression: The forward action drawn as a button for a held act, so a tap or Enter signed or deleted.
    /// Owner: kit
    #[test]
    fn a_held_forward_is_drawn_as_a_hold() {
        use faraday_atoms::hold::{HoldModel, HoldTone};
        let held = || {
            flow(2).with_forward_hold(HoldModel {
                label: Shown::plain("Sign"),
                tone: HoldTone::Primary,
                id: Anchor {
                    scope: "test",
                    n: 0,
                },
                offered: Offered::Yes(P(1)),
            })
        };
        for compact in [false, true] {
            let mut c = canvas(160);
            let out = frame(&mut c, &at_rest(None), |ui| {
                ui.compact = compact;
                draw(&held(), ui);
            });
            assert!(out.holds.contains(&P(1)), "compact {compact}");
            assert!(out.hits.iter().any(|h| h.press == P(1)));
            let mut c = canvas(160);
            let out = frame(&mut c, &at_rest(None), |ui| {
                ui.compact = compact;
                draw(&flow(2), ui);
            });
            assert!(out.holds.is_empty(), "compact {compact}");
        }
    }

    /// Invariant: With the cancel dialog open only the dialog's presses are taken; the card, Your choices, Back and Cancel under it take none.
    /// Regression: A press goes through the dialog to the step under it.
    /// Owner: kit
    #[test]
    fn a_press_under_the_asking_dialog_is_not_taken() {
        let mut c = canvas(160);
        let m = flow(40).with_asking(Box::new(DialogModel {
            sheet: SheetModel {
                head: Some(Head {
                    icon: faraday_atoms::Glyph::Stick,
                    tone: faraday_atoms::ui::testing::page(),
                    title: Shown::plain("Cancel this?"),
                }),
                body: Content(vec![Block::Heading(Shown::plain(
                    "What is entered is lost",
                ))]),
                foot: ButtonsModel::row(vec![button("Keep going", Style::Text, 9)]),
                beside: None,
                close: faraday_atoms::Close::Press(P(9)),
                scroll: Anchor {
                    scope: "test dialog",
                    n: 1,
                },
            },
            want: 360.0,
        }));
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = true;
            draw(&m, ui);
        });
        let presses: Vec<P> = out.hits.iter().map(|h| h.press).collect();
        assert!(presses.contains(&P(9)));
        for under in [1, 2, 3, 4] {
            assert!(
                !presses.contains(&P(under)),
                "P({under}) taken under the dialog"
            );
        }
    }

    /// Invariant: While Reduce motion is on the busy bar holds still, whatever phase the model carries; without it the bar moves with the phase.
    /// Regression: The busy bar keeps crossing its track for a person who asked for no motion.
    /// Owner: kit
    #[test]
    fn the_busy_bar_holds_still_under_reduce_motion() {
        let drawn = |phase: f32, reduce: bool| {
            let mut c = canvas(160);
            let m = flow(2)
                .with_busy(BusyModel::new(Shown::plain("Working"), None).with_phase(Some(phase)));
            frame(&mut c, &at_rest(None), |ui| {
                ui.compact = true;
                ui.set_reduce_motion(reduce);
                draw(&m, ui);
            });
            c.pixels().rgba.to_vec()
        };
        assert_eq!(drawn(0.2, true), drawn(0.8, true));
        assert_ne!(drawn(0.2, false), drawn(0.8, false));
    }

    /// Invariant: On a medium window, which is not the wide layout, no pane and no Your choices rows stand under the card: the flow's way carries Your choices as a labelled bar button.
    /// Regression: Your choices drawn under the card (or a pane beside it) on a window that is one column, or the button left to the icon there.
    /// Owner: kit
    #[test]
    fn a_medium_window_has_one_column_and_the_labelled_button() {
        let mut c = canvas_sized(160, (700, 800));
        let m = sheeted(false);
        let mut way = None;
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = false;
            draw(&m, ui);
            way = ui.take_flow_way();
        });
        assert!(
            !out.hits.iter().any(|h| h.press == P(2)),
            "no Your choices row on the page"
        );
        let (name, press, labelled) = way
            .expect("the flow's way")
            .choices
            .expect("the bar's button");
        assert_eq!(
            (name.as_str(), press, labelled),
            ("Your choices", P(20), true)
        );
    }

    /// Invariant: A step's Back and Cancel are not drawn on its card: the flow records them for the top app bar, Back named after the step before, with the mouse's forward button's press; a step that takes no Back records none.
    /// Regression: Back and Cancel drawn at the card's foot as well as on the bar, or the bar's way back still leaving the page from a later step.
    /// Owner: kit
    #[test]
    fn a_steps_back_and_cancel_are_the_bars() {
        let mut c = canvas(160);
        let m = flow(2)
            .with_before(Shown::plain("Kind"), Shown::plain("Back to Kind"))
            .with_again(P(5));
        let mut way = None;
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = false;
            draw(&m, ui);
            way = ui.take_flow_way();
        });
        for gone in [3, 4] {
            assert!(
                !out.hits.iter().any(|h| h.press == P(gone)),
                "P({gone}) on the card"
            );
        }
        let way = way.expect("the flow's way");
        let (name, phrase) = way.before.expect("the step before");
        assert_eq!((name.as_str(), phrase.as_str()), ("Kind", "Back to Kind"));
        assert_eq!(way.back, Some(P(3)));
        assert_eq!(
            way.cancel.map(|(label, p)| (label.as_str().to_string(), p)),
            Some(("Cancel".to_string(), P(4)))
        );
        assert_eq!(way.again, Some(P(5)));
        let first = FlowModel::new(
            Shown::plain(""),
            Shown::plain("Choose"),
            Content(Vec::new()),
            Offered::No,
            Reach::Column,
            STEP,
            FlowWords {
                your_choices: Shown::plain("Your choices"),
                cancel: Shown::plain("Cancel"),
                close: Shown::plain("Close"),
            },
        );
        let mut way = None;
        frame(&mut c, &at_rest(None), |ui| {
            draw(&first, ui);
            way = ui.take_flow_way();
        });
        let way = way.expect("the flow's way");
        assert!(way.back.is_none() && way.before.is_none() && way.cancel.is_none());
    }

    type Seen = (Vec<u8>, Vec<(P, i32, i32, i32, i32)>);
    type Box4 = (P, i32, i32, i32, i32);

    /// A wide frame 1300 by 700 (the pair fits): its pixels and each hit's press and box.
    fn wide_frame(m: &FlowModel<'static, P>, high: bool) -> Seen {
        let mut c = canvas_sized(160, (1300, 700));
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = false;
            ui.clear(Role::Surface);
            if high {
                ui.theme = faraday_atoms::Theme::all()
                    .find(|t| t.is_high_contrast())
                    .expect("a high contrast theme");
            }
            draw(m, ui);
        });
        let hits = out
            .hits
            .iter()
            .map(|h| (h.press, h.rect.x, h.rect.y, h.rect.w, h.rect.h))
            .collect();
        (c.pixels().rgba.to_vec(), hits)
    }

    fn page(ui: &mut Ui<'_, P>) {
        ui.clear(Role::Surface);
    }

    fn pixel_at(rgba: &[u8], (x, y): (i32, i32)) -> [u8; 4] {
        let i = ((y * 1300 + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    }

    /// Invariant: Where the room holds the pair the card is raised: its edge is drawn at High contrast alone, so a pixel on its top edge equals the card's fill in the standard theme and differs from it at High contrast.
    /// Regression: The raised card outlined in every theme, or its outline lost at High contrast.
    /// Owner: kit
    #[test]
    fn the_raised_card_is_outlined_at_high_contrast_alone() {
        let m = flow(2);
        let place = panes::fixed(1300.0, false, false).expect("the pair fits");
        let x = (place.card_x + 100.0) as i32;
        let edge = 8; // the card's top: a padding above its content
        let (std, _) = wide_frame(&m, false);
        let (hc, _) = wide_frame(&m, true);
        let on_edge = |px: &[u8]| {
            (edge - 1..=edge + 1)
                .map(|y| pixel_at(px, (x, y)))
                .collect::<Vec<_>>()
        };
        let inside = |px: &[u8]| pixel_at(px, (x, edge + 6));
        assert!(on_edge(&std).iter().skip(2).all(|p| *p == inside(&std)));
        assert!(on_edge(&hc).iter().any(|p| *p != inside(&hc)));
    }

    /// Invariant: The pair is one raised card: a pixel just above its top edge is darker than the page, and the divider between the panes runs from the card's content top to where the taller side ends, not to the window's foot.
    /// Regression: The card drawn flat, or only round the step column, or the divider drawn from the top bar to the window's foot.
    /// Owner: kit
    #[test]
    fn the_pair_is_one_card_with_a_shadow_and_a_short_divider() {
        let m = flow(2);
        let place = panes::fixed(1300.0, false, false).expect("the pair fits");
        let (px, _) = wide_frame(&m, false);
        // Just above the card's top, where its shadow falls, against the page far above it.
        assert_ne!(pixel_at(&px, (600, 7)), pixel_at(&px, (600, 0)));
        let at = (place.pane_x + place.pane_w + place.gap / 2.0) as i32;
        let line = pixel_at(&px, (at, 100));
        assert_ne!(line, pixel_at(&px, (at, 690)));
        assert_ne!(line, pixel_at(&px, (at, 8)));
    }

    /// Invariant: The row of the open step is drawn in the secondary container, a row of another step is not.
    /// Regression: Your choices marks no row as the step now open.
    /// Owner: kit
    #[test]
    fn the_current_choice_row_is_tinted() {
        let tint = |current: bool| {
            let mut m = flow(2);
            m.choices[0].current = current;
            let (px, hits) = wide_frame(&m, false);
            let row = hits.iter().find(|h| h.0 == P(2)).expect("a row");
            pixel_at(&px, (row.1 + row.3 - 2, row.2 + 3))
        };
        assert_ne!(tint(true), tint(false));
    }

    /// Invariant: Where the pair stands a take-away stands inside Your choices, under its rows: its press is taken and the rows stay; the lead row stands first in Your choices.
    /// Regression: The take-away taking the place of Your choices, or the lead row dropped.
    /// Owner: kit
    #[test]
    fn a_take_away_or_the_lead_row_stands_in_the_pane() {
        let row = |press| ChoiceRow {
            title: Shown::plain("Wallet"),
            answer: Shown::plain("A wallet"),
            offered: Offered::Yes(P(press)),
            current: false,
            mono: false,
            address: false,
            wrap: false,
            subs: Vec::new(),
        };
        let (_, led) = wide_frame(&flow(2).with_lead(row(5)), false);
        let y = |hits: &[(P, i32, i32, i32, i32)], n: u8| {
            hits.iter().find(|h| h.0 == P(n)).map(|h| h.2)
        };
        assert!(y(&led, 5) < y(&led, 2));
        // The take-away stands inside Your choices, under the rows, which stay.
        let (_, taken) = wide_frame(
            &flow(2)
                .with_lead(row(5))
                .with_take(take_away(WriteState::Ready)),
            false,
        );
        assert!(y(&taken, 7).is_some());
        assert!(y(&taken, 2).is_some() && y(&taken, 5).is_some());
        assert!(y(&taken, 2) < y(&taken, 7));
    }

    /// A step whose card holds one button (press 6) and whose pick lists one key (press 9).
    fn picking() -> FlowModel<'static, P> {
        use faraday_organisms::session_pane::{PickKind, PickRow};
        let row = PickRow::new(
            Icon::Keys,
            Shown::plain("1a2b3c4d"),
            Shown::plain("No wallet uses it"),
            PickKind::Pick { chosen: false },
            Offered::Yes(P(9)),
        );
        let card = Content(vec![Block::Buttons(vec![button(
            "Another way",
            Style::Tonal,
            6,
        )])]);
        let m = flow(0);
        FlowModel::new(m.heading, m.title, card, m.back, m.reach, m.step, m.words)
            .with_choices(m.choices)
            .with_pick(Pick::new(
                Shown::plain("Which key?"),
                vec![PickGroup::new(Shown::plain("Keys"), vec![row])],
                None,
            ))
    }

    /// Invariant: A step's pick stands inside Your choices, under the rows made, where the pair stands, and in the step's card, before the card's own blocks, where no pane stands (the small panel); its rows take their press in both.
    /// Regression: A pick lost where no pane stands, drawn after the card's own controls, or taking the place of Your choices.
    /// Owner: kit
    #[test]
    fn a_pick_stands_in_the_pane_or_before_the_cards_blocks() {
        let (_, wide) = wide_frame(&picking(), false);
        let at = |hits: &[(P, i32, i32, i32, i32)], n: u8| {
            hits.iter().find(|h| h.0 == P(n)).map(|h| (h.1, h.2))
        };
        let (row, card) = (at(&wide, 9), at(&wide, 6));
        assert!(row.is_some() && card.is_some());
        // Your choices stays, and the pick stands under its rows.
        assert!(at(&wide, 2).is_some());
        assert!(at(&wide, 2).map(|r| r.1) < row.map(|r| r.1));
        // Beside the card: the row's left edge is not the card's.
        assert_ne!(row.map(|r| r.0), card.map(|c| c.0));
        let mut c = canvas(160);
        let m = picking();
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = true;
            draw(&m, ui);
        });
        let y = |n: u8| out.hits.iter().find(|h| h.press == P(n)).map(|h| h.rect.y);
        assert!(y(9).is_some() && y(6).is_some());
        assert!(y(9) < y(6));
    }

    fn take_away(state: WriteState) -> Take<'static, P> {
        Take {
            head: Shown::plain("Take away"),
            files: vec![TakeFile {
                name: Shown::plain("signed.txt"),
                line: Shown::plain("Text, 2 KB"),
                state: TakeState::Waiting(Shown::plain("Waiting for a stick")),
            }],
            codes: vec![TakeCode {
                name: Shown::plain("Signed message"),
                line: Shown::plain("Code"),
                tag: Shown::plain("Show as QR"),
                offered: Offered::Yes(P(8)),
            }],
            write: Some(TakeWrite {
                label: Shown::plain("Write to stick"),
                state,
                press: P(7),
            }),
            next: vec![TakeNext {
                label: Shown::plain("Make another"),
                icon: Icon::Add,
                press: P(9),
            }],
        }
    }

    /// Invariant: The take-away's Write takes a press only where a stick is in and a file waits (Ready); dimmed (Off, Writing) or spent (Written) it takes none, while the code row's and a next step's presses are taken in every state; on the small panel, where no pane stands, the take-away is placed under the card.
    /// Regression: Write pressable with no stick or after it wrote, or the take-away dropped where no pane stands.
    /// Owner: kit
    #[test]
    fn the_take_away_button_takes_a_press_by_its_state_and_stands_under_the_card_on_the_small_panel()
     {
        for state in [WriteState::Off, WriteState::Writing, WriteState::Written] {
            let (_, hits) = wide_frame(&flow(2).with_take(take_away(state)), false);
            assert!(hits.iter().all(|h| h.0 != P(7)));
            assert!(hits.iter().any(|h| h.0 == P(8)));
            // A next step takes its press in every state of Write.
            assert!(hits.iter().any(|h| h.0 == P(9)));
        }
        let mut c = canvas(160);
        let m = flow(2).with_take(take_away(WriteState::Ready));
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = true;
            draw(&m, ui);
        });
        assert!(out.hits.iter().any(|h| h.press == P(7)));
        assert!(out.hits.iter().any(|h| h.press == P(8)));
        assert!(out.hits.iter().any(|h| h.press == P(9)));
    }

    /// Invariant: The chip at the head of the card takes its press and stands above the title's card; the note draws without taking one.
    /// Regression: The chip left out of the card, or drawn under it.
    /// Owner: kit
    #[test]
    fn the_chip_stands_above_the_card() {
        let m = flow(2)
            .with_chip(Chip {
                label: Shown::plain("Next: Receive"),
                offered: Some(Offered::Yes(P(6))),
            })
            .with_note(Shown::plain("Part of a backup"));
        let (_, hits) = wide_frame(&m, false);
        let y = |n: u8| hits.iter().find(|h| h.0 == P(n)).expect("a control").2;
        assert!(y(6) < y(1));
    }

    /// Invariant: Where the pair stands and the flow gives a lead row, the lead is Your choices' first row and the chip is not drawn; where the lead is not given, or no pair stands (the small panel), the chip is drawn.
    /// Regression: The wallet shown twice at once, as the chip over the card and as the lead row, or the chip lost where no pane names the wallet.
    /// Owner: kit
    #[test]
    fn the_lead_row_takes_the_chips_place_where_the_pair_stands() {
        let chip = || Chip {
            label: Shown::plain("Savings"),
            offered: Some(Offered::Yes(P(6))),
        };
        let lead = ChoiceRow {
            title: Shown::plain("Wallet"),
            answer: Shown::plain("Savings"),
            offered: Offered::Yes(P(5)),
            current: false,
            mono: false,
            address: false,
            wrap: false,
            subs: Vec::new(),
        };
        let y = |hits: &[(P, i32, i32, i32, i32)], n: u8| {
            hits.iter().find(|h| h.0 == P(n)).map(|h| h.2)
        };
        let (_, with_lead) = wide_frame(&flow(2).with_chip(chip()).with_lead(lead), false);
        assert!(y(&with_lead, 5).is_some() && y(&with_lead, 5) < y(&with_lead, 2));
        assert!(y(&with_lead, 6).is_none());
        let (_, no_lead) = wide_frame(&flow(2).with_chip(chip()), false);
        assert!(y(&no_lead, 6).is_some());
        let mut c = canvas(160);
        let m = flow(2).with_chip(chip()).with_lead(ChoiceRow {
            title: Shown::plain("Wallet"),
            answer: Shown::plain("Savings"),
            offered: Offered::Yes(P(5)),
            current: false,
            mono: false,
            address: false,
            wrap: false,
            subs: Vec::new(),
        });
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = true;
            draw(&m, ui);
        });
        assert!(out.hits.iter().any(|h| h.press == P(6)));
        // A window that is one column: Your choices is the bar's, so the
        // chip stays above the card and the lead is not drawn there.
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = false;
            draw(&m, ui);
        });
        assert!(out.hits.iter().any(|h| h.press == P(6)));
        assert!(!out.hits.iter().any(|h| h.press == P(5)));
    }

    /// Invariant: A lead row alone, with no step row yet, draws no pane and no Your choices; the steps before step 1 stand in Your choices by their title alone, after the lead and before the first step's row.
    /// Regression: Your choices drawn for a flow that has nothing in it but the wallet, or the heads drawn as pressable rows or after the steps.
    /// Owner: kit
    #[test]
    fn the_heads_stand_by_title_and_a_lead_never_stands_alone() {
        let lead = || ChoiceRow {
            title: Shown::plain("Wallet"),
            answer: Shown::plain("Savings"),
            offered: Offered::Yes(P(5)),
            current: false,
            mono: false,
            address: false,
            wrap: false,
            subs: Vec::new(),
        };
        let seen = |m: &FlowModel<'static, P>| {
            let mut c = canvas_sized(160, (1300, 700));
            let out = frame(&mut c, &at_rest(None), |ui| {
                ui.compact = false;
                page(ui);
                draw(m, ui);
            });
            (
                out.hits.iter().any(|h| h.press == P(5)),
                faraday_atoms::ui::testing::ink_text_at(&c, "Setup").map(|t| t.1),
                faraday_atoms::ui::testing::ink_text_at(&c, "Kind").map(|t| t.1),
                faraday_atoms::ui::testing::ink_text_at(&c, "Your choices"),
            )
        };
        let mut alone = flow(2).with_lead(lead());
        alone.choices.clear();
        let (led, _, _, heading) = seen(&alone);
        assert!(!led && heading.is_none());
        let m = flow(2)
            .with_lead(lead())
            .with_heads(vec![Shown::plain("Setup")]);
        let (led, head, kind, heading) = seen(&m);
        assert!(led && heading.is_some());
        let (head, kind) = (
            head.expect("the head is drawn"),
            kind.expect("the step row"),
        );
        assert!(head < kind);
        let (_, hits) = wide_frame(&m, false);
        assert_eq!(hits.iter().filter(|h| h.0 == P(2)).count(), 1);
    }

    /// Invariant: The pane's scroll is one offset for the flow: kept when the open step changes forward, at the top for a new pane (the runner's after a Back that steps back or when a flow ends, so a flow opened again).
    /// Regression: The pane's region keyed by the step, so it jumps to the top at every step, or kept past a Back so a shorter pane shows scrolled past its rows.
    /// Owner: kit
    #[test]
    fn the_panes_scroll_is_kept_across_a_step() {
        use faraday_atoms::{ComponentId, MotionStore};
        let rows = |n: u32, pane: u32| {
            let mut m = flow(2)
                .with_choices(
                    (0..40u8)
                        .map(|i| ChoiceRow {
                            title: Shown::plain("Row"),
                            answer: Shown::plain("A"),
                            offered: Offered::Yes(P(10 + i)),
                            current: false,
                            mono: false,
                            address: false,
                            wrap: false,
                            subs: Vec::new(),
                        })
                        .collect(),
                )
                .with_pane(pane);
            m.step = Anchor {
                scope: "test step",
                n,
            };
            m
        };
        let first_row = |m: &FlowModel<'static, P>, store: &mut MotionStore| {
            let mut c = canvas_sized(160, (1300, 700));
            let out =
                faraday_atoms::ui::testing::frame_in(&mut c, &at_rest(None), (store, 1), |ui| {
                    ui.compact = false;
                    page(ui);
                    draw(m, ui);
                });
            out.hits
                .iter()
                .find(|h| h.press == P(14))
                .map(|h| h.rect.y)
                .expect("the fifth row")
        };
        let mut store = MotionStore::new();
        let m = rows(3, 0);
        let top = first_row(&m, &mut store);
        let page_id = Anchor { scope: "", n: 0 };
        let pane = |pane: u32| {
            ComponentId(
                page_id,
                Anchor {
                    scope: "flow choices",
                    n: pane,
                },
            )
        };
        store.scroll_region(pane(0), 200.0, 5000.0, 1);
        let scrolled = first_row(&m, &mut store);
        assert!(scrolled < top, "{scrolled} against {top}");
        assert_eq!(first_row(&rows(4, 0), &mut store), scrolled);
        assert_eq!(first_row(&rows(3, 1), &mut store), top);
    }

    /// A frame `w` by `h` pixels with the model drawn at the size class asked for: its pixels,
    /// each hit's press and box, what Back and Escape close, and the canvas for its ink.
    fn drawn_at(
        m: &FlowModel<'static, P>,
        compact: bool,
        (w, h): (u16, u16),
    ) -> (Canvas, Vec<Box4>, Option<P>) {
        let mut c = canvas_sized(160, (w, h));
        let mut close = None;
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = compact;
            page(ui);
            draw(m, ui);
        });
        if let Some(faraday_atoms::Close::Press(p)) = out.close {
            close = Some(p);
        }
        let hits = out
            .hits
            .iter()
            .map(|h| (h.press, h.rect.x, h.rect.y, h.rect.w, h.rect.h))
            .collect();
        (c, hits, close)
    }

    /// Invariant: An answer that is data is drawn in the mono face and one that is not in the body face.
    /// Regression: The mono mark of a row never reaches its drawing, so a transaction id or a fingerprint is set in the body face.
    /// Owner: kit
    #[test]
    fn a_data_answer_is_drawn_in_the_mono_face() {
        let look = |mono: bool| {
            let mut m = flow(2);
            m.choices[0].mono = mono;
            let (c, _, _) = drawn_at(&m, false, (1300, 700));
            faraday_atoms::ui::testing::ink_look_at(&c, "Single").expect("the answer is drawn")
        };
        assert!(look(true).0.contains("Mono"), "{:?}", look(true));
        assert!(!look(false).0.contains("Mono"), "{:?}", look(false));
    }

    /// Invariant: A key under a step's row is drawn by its fingerprint in the mono face, then its name, then its mark whole at the row's end in the primary colour; it presses the step while another is open and takes no press while its own is; a name that reads as the mark is left out.
    /// Regression: The keys under Signers drawn in the body face, the mark cut with the name, or pressable while their step is the open one.
    /// Owner: kit
    #[test]
    fn a_key_under_a_row_shows_its_fingerprint_name_and_mark() {
        let key = |name: &'static str, offered: Offered<P>| SubRow {
            fingerprint: Shown::plain("0a1b2c3d"),
            name: Shown::plain(name),
            mark: Some(Shown::plain("Signs here")),
            address: None,
            offered,
        };
        let seen = |name: &'static str, offered: Offered<P>| {
            let mut m = flow(2);
            m.choices[0].subs = vec![key(name, offered)];
            let (c, hits, _) = drawn_at(&m, false, (1300, 700));
            (c, hits)
        };
        let (c, hits) = seen("Spending", Offered::Yes(P(8)));
        let at = |text: &str| faraday_atoms::ui::testing::ink_text_at(&c, text);
        let (fp, name, mark) = (
            at("0a1b2c3d").expect("the fingerprint"),
            at("Spending").expect("the name"),
            at("Signs here").expect("the mark"),
        );
        assert!(fp.0 < name.0 && name.0 < mark.0, "{fp:?} {name:?} {mark:?}");
        let look = faraday_atoms::ui::testing::ink_look_at(&c, "0a1b2c3d").expect("drawn");
        assert!(look.0.contains("Mono"), "{look:?}");
        let parent = hits.iter().find(|h| h.0 == P(2)).expect("the step row");
        let sub = hits.iter().find(|h| h.0 == P(8)).expect("the key row");
        assert!(sub.2 > parent.2, "the key stands under its step's row");
        let (_, shut) = seen("Spending", Offered::No);
        assert!(
            !shut.iter().any(|h| h.0 == P(8)),
            "no press while it is open"
        );
        let (c, _) = seen("signs here", Offered::No);
        assert!(faraday_atoms::ui::testing::ink_text_at(&c, "signs here").is_none());
    }

    /// Invariant: An address answer is drawn whole, in groups of four, each group on its own and none cut, and its row is taller than a one-line answer's.
    /// Regression: The address cut to fit Your choices' pane, or drawn on one line in a row of the fixed height.
    /// Owner: kit
    #[test]
    fn an_address_row_grows_to_hold_the_whole_address() {
        const ADDRESS: &str = "bc1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3qccfmv3";
        let tall = |address: bool| {
            let mut m = flow(2);
            m.choices[0].answer = Shown::plain(if address { ADDRESS } else { "Single" });
            m.choices[0].address = address;
            let (c, hits, _) = drawn_at(&m, false, (1300, 700));
            let row = hits.iter().find(|h| h.0 == P(2)).expect("the row");
            (c, row.4)
        };
        let (c, high) = tall(true);
        let (_, one_line) = tall(false);
        assert!(high > one_line, "{high} against {one_line}");
        let grouped = faraday_atoms::grouped(ADDRESS);
        for group in grouped.as_str().split(' ') {
            assert!(
                faraday_atoms::ui::testing::ink_text_at(&c, group).is_some(),
                "{group} is drawn whole"
            );
        }
    }

    /// A model with Your choices of forty rows (the first press 10) and a foot of one button
    /// (press 7), drawn on a pair that fits.
    fn footed() -> FlowModel<'static, P> {
        let mut m = flow(2).with_foot(Content(vec![Block::Buttons(vec![button(
            "Write",
            Style::Filled,
            7,
        )])]));
        m.choices = (0..40u8)
            .map(|i| ChoiceRow {
                title: Shown::plain("Row"),
                answer: Shown::plain("A"),
                offered: Offered::Yes(P(10 + i)),
                current: false,
                mono: false,
                address: false,
                wrap: false,
                subs: Vec::new(),
            })
            .collect();
        m
    }

    /// The foot's top and the fifth row's, each where it is drawn, with the pane scrolled by `by`.
    fn foot_and_row(
        m: &FlowModel<'static, P>,
        (w, h): (u16, u16),
        by: f32,
    ) -> (Option<i32>, Option<i32>) {
        use faraday_atoms::{ComponentId, MotionStore};
        let mut store = MotionStore::new();
        let at = |store: &mut MotionStore| {
            let mut c = canvas_sized(160, (w, h));
            let out =
                faraday_atoms::ui::testing::frame_in(&mut c, &at_rest(None), (store, 1), |ui| {
                    ui.compact = false;
                    page(ui);
                    draw(m, ui);
                });
            let y = |n: u8| out.hits.iter().find(|h| h.press == P(n)).map(|h| h.rect.y);
            (y(7), y(14))
        };
        let _ = at(&mut store);
        let page_id = Anchor { scope: "", n: 0 };
        let pane = ComponentId(
            page_id,
            Anchor {
                scope: "flow choices",
                n: m.pane,
            },
        );
        store.scroll_region(pane, by, 5000.0, 1);
        at(&mut store)
    }

    /// Invariant: Where the pair stands and three rows fit above it, the foot is pinned under a hairline outside the scroll: scrolling Your choices moves its rows and not the foot; where under three rows would fit, the foot is in the scroll, after the rows, and appears only as they scroll past.
    /// Regression: The foot scrolled away with the rows on a tall window, or pinned on a low one so that it takes the room the rows need.
    /// Owner: kit
    #[test]
    fn the_foot_is_pinned_outside_the_scroll_and_inside_it_where_the_room_is_short() {
        let m = footed();
        let (foot, row) = foot_and_row(&m, (1300, 700), 0.0);
        let (foot_after, row_after) = foot_and_row(&m, (1300, 700), 200.0);
        let (foot, row) = (foot.expect("the pinned foot"), row.expect("a row"));
        assert!(row_after.expect("a row") < row, "the rows scroll");
        assert_eq!(Some(foot), foot_after, "the pinned foot stays");
        assert!(foot > 400, "at the pane's foot, not after the rows: {foot}");
        // The wide layout is at least 600 dp tall, so a short room is a foot too tall to pin.
        let tall = footed().with_foot(Content(
            (0..10)
                .map(|_| Block::Buttons(vec![button("Write", Style::Filled, 7)]))
                .collect(),
        ));
        let (foot_low, _) = foot_and_row(&tall, (1300, 600), 0.0);
        let (foot_low_end, _) = foot_and_row(&tall, (1300, 600), 1900.0);
        assert!(
            foot_low.is_none(),
            "short of room the foot waits after the rows"
        );
        assert!(
            foot_low_end.is_some(),
            "and comes into view as they scroll past"
        );
    }

    /// Invariant: A refused press's reason shows in the pinned part under the hairline, so it is seen without scrolling; with no pinned foot it stands at the card's end.
    /// Regression: The reason drawn at the card's end, out of sight under a pane scrolled elsewhere, or lost where the foot is pinned.
    /// Owner: kit
    #[test]
    fn a_refused_reason_shows_in_the_pinned_part() {
        let reason_at = |m: &FlowModel<'static, P>| {
            let (c, _, _) = drawn_at(m, false, (1300, 700));
            faraday_atoms::ui::testing::ink_text_at(&c, "Not now").map(|t| t.1)
        };
        let with = footed().with_refused(Shown::plain("Not now"));
        let mut without = footed().with_refused(Shown::plain("Not now"));
        without.foot = None;
        let (pinned, card_end) = (
            reason_at(&with).expect("shown in the pinned part"),
            reason_at(&without).expect("shown at the card's end"),
        );
        assert!(pinned > card_end + 150, "{pinned} against {card_end}");
    }

    /// Invariant: On the small panel a refused press's reason stands in the pin bar over the forward action, so it is in view however long the card is and wherever it is scrolled to; the bar grows by the reason's lines and the card scrolls above it.
    /// Regression: The reason drawn at the card's end in the scroll, out of view on a card taller than the window, so a refused Continue answered nothing a person could see.
    /// Owner: kit
    #[test]
    fn on_the_small_panel_a_refused_reason_stands_in_the_pin_bar() {
        let m = flow(40).with_refused(Shown::plain("Not now"));
        let mut c = canvas(160);
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = true;
            draw(&m, ui);
        });
        let next = out.hits.iter().find(|h| h.press == P(1)).expect("Next");
        let (_, y, _, _) = faraday_atoms::ui::testing::ink_text_at(&c, "Not now")
            .expect("the reason is drawn in view");
        assert!(
            y < next.rect.y && y + 10 > 480 - 64 - 60,
            "the reason {y} stands in the bar over Next at {}",
            next.rect.y
        );
    }

    /// A small panel's model whose Your choices has one row (press 2) and a sheet (open or not).
    fn sheeted(open: bool) -> FlowModel<'static, P> {
        flow(2).with_choices_sheet(ChoicesSheet {
            open,
            show: P(20),
            hide: P(21),
        })
    }

    /// Invariant: On a one-column window the bar's way carries a Your choices button while the sheet is shut, and none on the wide layout; open, the sheet lists the rows, a row and the close press, Back and Escape close it, and the page under it takes no press.
    /// Regression: No way to Your choices on the small panel, the button left on the bar over the open sheet or drawn beside a pane, or a press going through the sheet to the card.
    /// Owner: kit
    #[test]
    fn on_a_one_column_window_the_button_opens_the_sheet_of_your_choices() {
        let way_of = |m: &FlowModel<'static, P>, compact: bool, size: (u16, u16)| {
            let mut c = canvas_sized(160, size);
            let mut way = None;
            frame(&mut c, &at_rest(None), |ui| {
                ui.compact = compact;
                draw(m, ui);
                way = ui.take_flow_way();
            });
            way.expect("the flow's way").choices
        };
        let button =
            way_of(&sheeted(false), true, (480, 400)).expect("the button on the small panel");
        assert_eq!(button.1, P(20));
        assert!(!button.2, "the small panel's bar draws the icon");
        assert_eq!(button.0.as_str(), "Your choices");
        assert!(
            way_of(&sheeted(false), false, (1300, 700)).is_none(),
            "the wide layout has the pane"
        );
        assert!(
            way_of(&sheeted(true), true, (480, 400)).is_none(),
            "none over the open sheet"
        );
        let (c, hits, close) = drawn_at(&sheeted(true), true, (480, 800));
        let presses: Vec<P> = hits.iter().map(|h| h.0).collect();
        assert!(presses.contains(&P(2)), "the row opens its step");
        assert!(presses.contains(&P(21)), "the sheet's close");
        for under in [1, 3, 4] {
            assert!(
                !presses.contains(&P(under)),
                "P({under}) taken under the sheet"
            );
        }
        assert_eq!(close, Some(P(21)), "Back and Escape close it");
        for text in ["Your choices", "Kind", "Single", "Close"] {
            assert!(
                faraday_atoms::ui::testing::ink_text_at(&c, text).is_some(),
                "{text} on the sheet"
            );
        }
        let (_, shut, _) = drawn_at(&sheeted(false), true, (480, 800));
        assert!(!shut.iter().any(|h| h.0 == P(21)));
    }

    /// Invariant: On the wide layout a full-width step draws no Your choices pane: the bar carries the button, its press opens the sheet, and open the sheet's rows and close are the only hits; a wide flow's other steps keep the rows in the pane beside the card.
    /// Regression: A full-width step drawn with the pane beside it, or with no button and no sheet to reach Your choices.
    /// Owner: kit
    #[test]
    fn a_full_width_step_reaches_your_choices_by_the_button_and_sheet() {
        let way_of = |m: &FlowModel<'static, P>| {
            let mut c = canvas_sized(160, (1300, 700));
            let mut way = None;
            frame(&mut c, &at_rest(None), |ui| {
                draw(m, ui);
                way = ui.take_flow_way();
            });
            way.expect("the flow's way").choices
        };
        let reach = |m: FlowModel<'static, P>, r: Reach| FlowModel { reach: r, ..m };
        let full = |open| reach(sheeted(open), Reach::Wide(Width::Full));
        let (_, shut, _) = drawn_at(&full(false), false, (1300, 700));
        assert!(!shut.iter().any(|h| h.0 == P(2)), "no row beside the card");
        let button = way_of(&full(false)).expect("the button on the bar");
        assert_eq!(button.1, P(20));
        assert!(way_of(&full(true)).is_none(), "none over the open sheet");
        let (_, open, _) = drawn_at(&full(true), false, (1300, 700));
        let presses: Vec<P> = open.iter().map(|h| h.0).collect();
        assert!(presses.contains(&P(2)) && presses.contains(&P(21)));
        for under in [1, 3, 4] {
            assert!(!presses.contains(&P(under)), "P({under}) under the sheet");
        }
        let (_, beside, _) = drawn_at(
            &reach(sheeted(false), Reach::Wide(Width::Column)),
            false,
            (1300, 700),
        );
        assert!(
            beside.iter().any(|h| h.0 == P(2)),
            "the rows beside the card"
        );
        assert!(
            way_of(&reach(sheeted(false), Reach::Wide(Width::Column))).is_none(),
            "no button where the pane holds the rows"
        );
    }
}
