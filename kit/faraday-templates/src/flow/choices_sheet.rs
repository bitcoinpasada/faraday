//! Your choices as a sheet over the page (04 §5): where no pane holds the rows (the small
//! panel, a full-width step), the bar's button opens it.

use faraday_atoms::button::{ButtonModel, Style};
use faraday_atoms::{Anchor, Close, Offered, Pressed, Shown, Ui};
use faraday_molecules::buttons::ButtonsModel;
use faraday_molecules::row::RowModel;
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{self, SheetModel};

use super::FlowModel;

/// Your choices as a sheet over the page, where the bar's button opened it: a row for each step
/// with its answer, the rows under a step's own after it, and the sheet's close at its foot. A
/// press on a row opens its step; the close, Back and Escape shut the sheet, and what is under it
/// takes no press.
pub(crate) fn draw<A: Pressed>(m: &FlowModel<'_, A>, ui: &mut Ui<'_, A>, (cw, h): (f32, f32)) {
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
            // A row that holds an address reads as a step's address answer does: what it is
            // over the address.
            let (headline, supporting) = match &sub.address {
                Some(address) => (sub.name.clone(), address.clone()),
                None => (
                    sub.fingerprint.clone(),
                    sub.mark.clone().unwrap_or_else(|| sub.name.clone()),
                ),
            };
            rows.push(say(headline, supporting, sub.offered.clone(), false));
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
