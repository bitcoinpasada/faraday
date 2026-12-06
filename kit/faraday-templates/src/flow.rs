//! The step-flow template (04 §5, §12.4): the heading and title, the card, Your choices, what
//! stands under it, the foot (the refusal and the busy line) and the asking dialog. Back, named
//! after the step before, and Cancel are the top app bar's: the template records them
//! (`Ui::flow_way`) and the screen template's bar carries them (`docs/FLOW-CONTAINER.md` §2). The
//! small panel's page per step and its pin bar are `compact`.
//!
//! Left: Your choices as the top bar's button and sheet on the small panel, and the fade through
//! itself (the runtime's: the template only names the place, `Ui::anchor`). The asking dialog
//! over the page room is the screen frame's to take over.

use faraday_atoms::hits::Shape;
use faraday_atoms::region::Region;
use faraday_atoms::{Anchor, FlowWay, Offered, Pressed, Shown, Ui};
use faraday_molecules::buttons::{ButtonsModel, draw_items};
use faraday_molecules::row::{self, RowModel};
use faraday_molecules::status::{self, BusyModel};
use faraday_organisms::content::{self, Content};
use faraday_organisms::sheet::{self, DialogModel};
use faraday_tokens::dims::{
    BODY_S, CHOICES_INSET, CHOICES_ROW, COLUMN_MAX, FLOW_END_PAD, GAP, GRID, LABEL_L, MARGIN_WIDE,
    PAD, PAGE_TOP_BAR, SHAPE_L, SHAPE_S, TAG_H, TITLE_M,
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
}

/// The chip at the head of the card: where the flow goes next.
pub struct Chip<'s, A> {
    /// The text shown.
    pub label: Shown<'s>,
    /// What a press on it does; none for a chip that only says.
    pub offered: Option<Offered<A>>,
}

/// A step's pick as the pane holds it in place of Your choices: the question, then groups of
/// rows each under a heading.
pub struct Pick<'s, A> {
    /// The question the step asks, shown above the groups.
    pub question: Shown<'s>,
    /// The choices, each group of rows under its heading.
    pub groups: Vec<(Shown<'s>, Vec<RowModel<'s, A>>)>,
}

/// The last step's take-away as the pane holds it in place of Your choices: a heading over
/// content (rows, and the button that writes them).
pub struct Take<'s, A> {
    /// The head line.
    pub head: Shown<'s>,
    /// The body text.
    pub body: Content<'s, A>,
}

/// What stands in the pane in place of Your choices.
enum Instead<'s, A> {
    Pick(Pick<'s, A>),
    Take(Take<'s, A>),
}

/// The words the template draws itself: the template names no strings crate, so the fill gives
/// them.
pub struct FlowWords<'s> {
    /// The heading of Your choices.
    pub your_choices: Shown<'s>,
    /// Cancel's label, on the top app bar.
    pub cancel: Shown<'s>,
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
    width: Width,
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
    forward: Option<ButtonsModel<'s, A>>,
    instead: Option<Instead<'s, A>>,
}

impl<'s, A> FlowModel<'s, A> {
    /// Whether the lead row stands in Your choices: it never stands alone, so a flow with no
    /// row yet shows no pane for it.
    fn has_lead(&self) -> bool {
        self.lead.is_some() && !self.choices.is_empty() && self.instead.is_none()
    }

    /// The fields every flow has: the heading, the step's title and card, Back, the card's width,
    /// the anchor of the fade through and the words the template draws. The rest is named by the `with_*` methods.
    pub fn new(
        heading: Shown<'s>,
        title: Shown<'s>,
        card: Content<'s, A>,
        back: Offered<A>,
        width: Width,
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
            width,
            step,
            words,
            lead: None,
            heads: Vec::new(),
            pane: 0,
            chip: None,
            note: None,
            forward: None,
            instead: None,
        }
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
        self.forward = Some(forward);
        self
    }

    /// The open step's pick, which takes the pane's place where the pair stands.
    pub fn with_pick(mut self, pick: Pick<'s, A>) -> Self {
        self.instead = Some(Instead::Pick(pick));
        self
    }

    /// The last step's take-away, which takes the pane's place where the pair stands.
    pub fn with_take(mut self, take: Take<'s, A>) -> Self {
        self.instead = Some(Instead::Take(take));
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

/// The anchor the card's scroll is kept by: one for each step, so a step just opened starts at
/// its top (the fade through is `FlowModel::step` itself).
fn card_scroll(step: Anchor) -> Anchor {
    Anchor {
        scope: "flow card",
        n: step.n,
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
fn way<A: Pressed>(m: &FlowModel<'_, A>) -> FlowWay<A> {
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
/// end (unless `pinned` in the small panel's bar), what is under the card where no pane holds
/// that, and the foot. Returns the height.
pub(crate) fn column<A: Pressed>(
    m: &FlowModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    (pinned, under): (bool, bool),
) -> f32 {
    let mut cy = y;
    cy += chip_and_note(m, ui, (x, cy, w), under);
    cy += heading(m, ui, (x, cy, w));
    cy += content::draw(&m.card, ui, (x, cy, w)) + GAP;
    if let (false, Some(forward)) = (pinned, &m.forward) {
        cy += draw_items(&forward.items, &forward.rule, !ui.compact, ui, (x, cy, w)) + GAP;
    }
    if let (true, Some(under)) = (under, &m.under) {
        cy += content::draw(under, ui, (x, cy, w)) + GAP;
    }
    cy += foot(m, ui, (x, cy, w));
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

/// One row of Your choices: the step's title over its answer, a press over the row.
fn choice_row<A: Pressed>(
    row: &ChoiceRow<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    says: bool,
) -> f32 {
    ui.offered(&row.offered, |ui, press, dimmed| {
        // A row that only says (the lead without a press) is not a refused one.
        let dimmed = dimmed && !(says && matches!(row.offered, Offered::No));
        if let Some(action) = press {
            ui.press(
                Shape::new(x - GAP, y, w + 2.0 * GAP, CHOICES_ROW, 0.0),
                Role::OnSurface.paint(),
                action,
            );
        }
        let lh = ui.line_as(BODY_S);
        let top = y + (CHOICES_ROW - 2.0 * lh) / 2.0;
        if row.current {
            ui.fill(
                x - GAP,
                y,
                w + 2.0 * GAP,
                CHOICES_ROW,
                SHAPE_S,
                Role::SecondaryContainer,
            );
        }
        let (label, value) = match (row.current, dimmed) {
            (true, _) => (Role::OnSecondaryContainer, Role::OnSecondaryContainer),
            (false, true) => (Role::OnSurfaceVariant, Role::OnSurfaceVariant),
            (false, false) => (Role::OnSurfaceVariant, Role::OnSurface),
        };
        let answer_role = if row.mono { BODY_S.mono() } else { BODY_S };
        ui.showing(&row.title, |ui| {
            let t = ui.fit_as(BODY_S, row.title.as_str(), w);
            ui.text_as(x, top, BODY_S, label, &t);
        });
        ui.showing(&row.answer, |ui| {
            let a = ui.fit_as(answer_role, row.answer.as_str(), w);
            ui.text_as(x, top + lh, answer_role, value, &a);
        });
    });
    CHOICES_ROW
}

/// The pane: Your choices (the lead row, the heads, then a row for each step) or, where the flow has one,
/// the open step's pick or the take-away in their place (`instead`); then, where `with_under`,
/// what the flow keeps under them. Returns the height.
fn choices<A: Pressed>(
    m: &FlowModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    (with_under, instead): (bool, bool),
) -> f32 {
    let mut cy = y;
    let label = |ui: &mut Ui<'_, A>, y: f32, s: &Shown<'_>| {
        ui.showing(s, |ui| {
            ui.text_as(x, y, LABEL_L, Role::OnSurfaceVariant, s.as_str());
        });
        ui.line_as(LABEL_L) + GRID
    };
    match (&m.instead, instead) {
        (Some(Instead::Pick(pick)), true) => {
            cy += label(ui, cy, &pick.question);
            for (head, rows) in &pick.groups {
                cy += label(ui, cy, head);
                for r in rows {
                    cy += row::draw(r, ui, (x, cy, w));
                }
            }
        }
        (Some(Instead::Take(take)), true) => {
            cy += label(ui, cy, &take.head);
            cy += content::draw(&take.body, ui, (x, cy, w));
        }
        _ if !m.choices.is_empty() => {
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
        }
        _ => {}
    }
    if let (true, Some(under)) = (with_under, &m.under) {
        cy += GAP + content::draw(under, ui, (x, cy + GAP, w));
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
    ui.flow_way(way(m));
    let room = page_room(ui);
    if ui.compact {
        compact::page(m, ui, room);
    } else {
        wide(m, ui, room);
    }
    asking(m, ui, room);
}

/// The wide layout: the card at its place and Your choices in a pane beside it.
fn wide<A: Pressed>(m: &FlowModel<'_, A>, ui: &mut Ui<'_, A>, (cw, h): (f32, f32)) {
    let full = m.width == Width::Full;
    let wants_pane = !m.choices.is_empty() || m.instead.is_some() || m.under.is_some();
    let pair = if full || !wants_pane {
        None
    } else {
        panes::pair(cw)
    };
    let (x, w) = match (&pair, m.width) {
        (Some(p), _) => (p.card_x, p.card_w),
        (None, Width::Column) => {
            let w = (cw - 2.0 * MARGIN_WIDE).min(COLUMN_MAX);
            ((cw - w) / 2.0, w)
        }
        (None, Width::Wide) => (MARGIN_WIDE, (cw - 2.0 * MARGIN_WIDE).min(COLUMN_MAX * 2.0)),
        (None, Width::Full) => (MARGIN_WIDE, cw - 2.0 * MARGIN_WIDE),
    };
    let under = pair.is_none();
    // The flow's one card, raised at level 3 (F331): round both panes of the pair, round the
    // one column otherwise. Its content starts half a padding lower than a flat page's.
    let content_top = PAGE_TOP_BAR + PAD / 2.0;
    let (_, clip_end) = panes::limits(true, false, content_top, h);
    // What scrolls stands in the card's flat part, a corner's radius inside its foot, so a moved
    // frame moves nothing of the card's shape.
    let view_end = clip_end - SHAPE_L;
    let alone = pair.is_none() && !m.choices.is_empty();
    let column_need = ui.measured(|ui| {
        let mut used = column(m, ui, (x, 0.0, w), (false, under));
        // The room holds no pair: Your choices stand under the card.
        if alone {
            used += GAP + choices(m, ui, (x, used + GAP, w), (false, false));
        }
        used
    });
    let pane_need = pair.map_or(0.0, |p| {
        let (px, pw) = (p.pane_x + CHOICES_INSET, p.pane_w - 2.0 * CHOICES_INSET);
        ui.measured(|ui| choices(m, ui, (px, 0.0, pw), (true, true)))
    });
    // The card ends level, where the longer side ends, at most a padding above the window's foot.
    let longer = panes::level(column_need, pane_need, clip_end - PAD - content_top);
    let (left, right) = pair.map_or((x, x + w), |p| (p.pane_x, x + w));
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
    let from = pair.map_or(x - PAD, |p| x - p.gap / 2.0);
    let clip = ui.rect(
        from,
        content_top,
        x + w + PAD - from,
        view_end - content_top,
    );
    let open = ui.region_open(on_card(Region::new(card_scroll(m.step), clip)));
    let mut used = column(m, ui, (x, content_top, w), (false, under));
    if alone {
        used += GAP + choices(m, ui, (x, content_top + used + GAP, w), (false, false));
    }
    ui.region_close(open, content_top + used + FLOW_END_PAD - clip_end);
    if let Some(p) = pair {
        let (px, pw) = (p.pane_x + CHOICES_INSET, p.pane_w - 2.0 * CHOICES_INSET);
        let id = Anchor {
            scope: "flow choices",
            n: m.pane,
        };
        let divider = p.pane_x + p.pane_w + p.gap / 2.0;
        let clip = ui.rect(
            p.pane_x - PAD,
            content_top,
            divider - p.pane_x + PAD,
            view_end - content_top,
        );
        let open = ui.region_open(on_card(Region::new(id, clip)));
        let used = choices(m, ui, (px, content_top, pw), (true, true));
        ui.region_close(open, content_top + used + CHOICES_INSET - clip_end);
        panes::divider(ui, (divider, content_top - PAD, content_top + longer + PAD));
    }
}

mod compact;

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "V12: the tests stand in for the presentation kernel's fill"
)]
mod tests {
    use super::*;
    use faraday_atoms::button::{ButtonModel, Style};
    use faraday_atoms::ui::testing::{P, at_rest, canvas, canvas_sized, frame};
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
            Width::Column,
            STEP,
            FlowWords {
                your_choices: Shown::plain("Your choices"),
                cancel: Shown::plain("Cancel"),
            },
        )
        .with_choices(vec![ChoiceRow {
            title: Shown::plain("Kind"),
            answer: Shown::plain("Single"),
            offered: Offered::Yes(P(2)),
            current: false,
            mono: false,
        }])
        .with_cancel(Offered::Yes(P(4)))
        .with_forward(ButtonsModel::row(vec![button("Next", Style::Filled, 1)]))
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

    /// Invariant: On the wide layout where the room holds no pair Your choices stand under the card, each row taking its press.
    /// Regression: Your choices dropped from a window too narrow for the pane, so no step could be reopened.
    /// Owner: kit
    #[test]
    fn a_room_too_narrow_for_the_pair_puts_your_choices_under_the_card() {
        let mut c = canvas(160);
        let m = flow(2);
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = false;
            draw(&m, ui);
        });
        let at = |n: u8| {
            out.hits
                .iter()
                .find(|h| h.press == P(n))
                .expect("a control")
                .rect
                .y
        };
        assert!(at(2) > at(1));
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
            Width::Column,
            STEP,
            FlowWords {
                your_choices: Shown::plain("Your choices"),
                cancel: Shown::plain("Cancel"),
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

    /// A wide frame 1000 by 700 (the pair fits): its pixels and each hit's press and box.
    fn wide_frame(m: &FlowModel<'static, P>, high: bool) -> Seen {
        let mut c = canvas_sized(160, (1000, 700));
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
        let i = ((y * 1000 + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    }

    /// Invariant: Where the room holds the pair the card is raised: its edge is drawn at High contrast alone, so a pixel on its top edge equals the card's fill in the standard theme and differs from it at High contrast.
    /// Regression: The raised card outlined in every theme, or its outline lost at High contrast.
    /// Owner: kit
    #[test]
    fn the_raised_card_is_outlined_at_high_contrast_alone() {
        let m = flow(2);
        let place = panes::pair(1000.0).expect("the pair fits");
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
        let place = panes::pair(1000.0).expect("the pair fits");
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

    /// Invariant: Where the pair stands a take-away takes the pane's place: its press is taken and Your choices' rows are not drawn; the lead row stands first in Your choices where there is no take-away.
    /// Regression: The pane draws Your choices over a take-away, or drops the lead row.
    /// Owner: kit
    #[test]
    fn a_take_away_or_the_lead_row_stands_in_the_pane() {
        let row = |press| ChoiceRow {
            title: Shown::plain("Wallet"),
            answer: Shown::plain("A wallet"),
            offered: Offered::Yes(P(press)),
            current: false,
            mono: false,
        };
        let (_, led) = wide_frame(&flow(2).with_lead(row(5)), false);
        let y = |hits: &[(P, i32, i32, i32, i32)], n: u8| {
            hits.iter().find(|h| h.0 == P(n)).map(|h| h.2)
        };
        assert!(y(&led, 5) < y(&led, 2));
        let take = Take {
            head: Shown::plain("Take away"),
            body: Content(vec![Block::Buttons(vec![button(
                "Write",
                Style::Filled,
                7,
            )])]),
        };
        let (_, taken) = wide_frame(&flow(2).with_lead(row(5)).with_take(take), false);
        assert!(y(&taken, 7).is_some());
        assert!(y(&taken, 2).is_none() && y(&taken, 5).is_none());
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
        });
        let out = frame(&mut c, &at_rest(None), |ui| {
            ui.compact = true;
            draw(&m, ui);
        });
        assert!(out.hits.iter().any(|h| h.press == P(6)));
        // A wide window with no room for the pair: Your choices stands under the card, so the
        // chip stays above it and the lead is not drawn there.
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
        };
        let seen = |m: &FlowModel<'static, P>| {
            let mut c = canvas_sized(160, (1000, 700));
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
            let mut c = canvas_sized(160, (1000, 700));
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
}
