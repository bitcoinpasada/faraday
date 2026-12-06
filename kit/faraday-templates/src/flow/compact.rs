//! The small panel's step flow (`docs/SMALL-PANEL.md` on `main`): one page for the open step,
//! scrolled in the room above the pin bar, and the pin bar: the flow's forward action stands at the panel's foot instead of at the card's end, so the forward
//! action never scrolls away. The bar's height is known from the model, so the page is laid out
//! for it in the same frame (04 §12.4).

use faraday_atoms::button::{ButtonModel, Style};
use faraday_atoms::region::Region;
use faraday_atoms::{Anchor, Close, Offered, Pressed, Shown, Ui};
use faraday_molecules::buttons::{ButtonsModel, draw_items};
use faraday_molecules::row::RowModel;
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{self, SheetModel};
use faraday_tokens::dims::{COLUMN_MAX, FLOW_END_PAD, FLOW_PIN_H, GAP, MARGIN_COMPACT};
use faraday_tokens::palette::Role;

use super::{FlowModel, card_scroll, column};

/// The pin bar at the foot of a page `cw` by `h`: a hairline over a container, the buttons
/// sharing the width.
fn pin_bar<A: Pressed>(forward: &ButtonsModel<'_, A>, ui: &mut Ui<'_, A>, (cw, h): (f32, f32)) {
    let y = h - FLOW_PIN_H;
    ui.fill(0.0, y, cw, FLOW_PIN_H, 0.0, Role::SurfaceContainerLow);
    ui.fill(0.0, y, cw, 1.0, 0.0, Role::OutlineVariant);
    draw_items(
        &forward.items,
        &forward.rule,
        false,
        ui,
        (MARGIN_COMPACT, y + 10.0, cw - 2.0 * MARGIN_COMPACT),
    );
}

/// The page of the open step in the room `cw` by `h`.
pub(crate) fn page<A: Pressed>(m: &FlowModel<'_, A>, ui: &mut Ui<'_, A>, (cw, h): (f32, f32)) {
    let pin = m.forward.as_ref();
    let view_h = h - pin.map_or(0.0, |_| FLOW_PIN_H);
    let (x, w) = (MARGIN_COMPACT, (cw - 2.0 * MARGIN_COMPACT).min(COLUMN_MAX));
    let clip = ui.rect(0.0, 0.0, cw, view_h);
    ui.anchor(m.step);
    ui.set_step(m.step);
    let open = ui.region_open(Region::new(card_scroll(m.step), clip));
    let used = column(m, ui, (x, GAP, w), (pin.is_some(), true, true));
    ui.region_close(open, GAP + used + FLOW_END_PAD - view_h);
    if let Some(forward) = pin {
        pin_bar(forward, ui, (cw, h));
    }
}

/// Your choices as a sheet over the page, where the bar's button opened it: a row for each step
/// with its answer, the rows under a step's own after it, and the sheet's close at its foot. A
/// press on a row opens its step; the close, Back and Escape shut the sheet, and what is under it
/// takes no press.
pub(crate) fn choices_sheet<A: Pressed>(
    m: &FlowModel<'_, A>,
    ui: &mut Ui<'_, A>,
    (cw, h): (f32, f32),
) {
    let Some(open) = m.sheet.as_ref().filter(|s| s.open) else {
        return;
    };
    let mut rows = Vec::new();
    for head in &m.heads {
        rows.push(say(head.clone(), Shown::plain(""), Offered::No, false));
    }
    for r in &m.choices {
        rows.push(say(
            r.title.clone(),
            r.answer.clone(),
            r.offered.clone(),
            r.current,
        ));
        for sub in &r.subs {
            let mark = sub.mark.clone().unwrap_or_else(|| sub.name.clone());
            rows.push(say(
                sub.fingerprint.clone(),
                mark,
                sub.offered.clone(),
                false,
            ));
        }
    }
    let close = ButtonModel {
        label: m.words.close.clone(),
        style: Style::Text,
        offered: Offered::Yes(open.hide.clone()),
        chosen: false,
        icon: None,
    };
    let model = SheetModel {
        head: None,
        body: Content(vec![
            Block::Headline(m.words.your_choices.clone()),
            Block::Rows(rows),
        ]),
        foot: ButtonsModel::row(vec![close]),
        beside: Some(open.hide.clone()),
        close: Close::Press(open.hide.clone()),
        scroll: Anchor {
            scope: "flow choices sheet",
            n: m.pane,
        },
    };
    let id = Anchor {
        scope: "flow choices sheet",
        n: m.step.n,
    };
    ui.clear_hits();
    ui.backdrop(id);
    ui.add_sheet(id);
    ui.layer += 1;
    sheet::draw(&model, ui, (cw, h));
}

/// A row of the sheet: the headline over its supporting line.
fn say<'s, A>(
    headline: Shown<'s>,
    supporting: Shown<'s>,
    offered: Offered<A>,
    chosen: bool,
) -> RowModel<'s, A> {
    RowModel {
        headline,
        supporting,
        trailing: None,
        offered,
        chosen,
        whole: false,
        chevron: false,
    }
}
