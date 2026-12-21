//! The sheet that opens a Krux code over whatever page asked for it (`docs/KEF.md` §6, §7): the
//! Read step's card, in a dialog, in a flow of its own that never leaves that step. It is up while
//! a code is read; what the code held goes to the parent, which knows who asked.

use faraday_kernel::{Show, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonsModel, Close, Shown};
use faraday_port::values::Anchor;
use faraday_present::{FlowPress, PressOf};

use crate::read::Stage;
use crate::{Krux, Press, State};

/// The scroll of what is above the sheet's foot.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "krux.KefRead",
    n: 1,
};

/// Whether the sheet is up: a code is read, or what the last one held is not taken here.
#[must_use]
pub fn up(state: &State) -> bool {
    let flow = state.inner();
    flow.read.is_some() || flow.handed.is_some()
}

/// Whether the last file taken was no Krux code: no sheet comes up, so the page under it says so.
#[must_use]
pub fn no_code(state: &State) -> bool {
    state.inner().not_code
}

/// The sheet, while it is [`up`]. Its X and a press beside it are the card's Cancel: they stop an
/// open under way, and else close the sheet and nothing else.
#[must_use]
pub fn sheet<'s>(
    state: &'s State,
    view: &View<'s>,
    show: &Show<'s>,
) -> Option<DialogModel<'s, PressOf<Krux>>> {
    if !up(state) {
        return None;
    }
    let flow = state.inner();
    let s = show.strings();
    let title = match flow.read.as_ref().map(crate::Read::stage) {
        Some(Stage::Note) => s.kef_note_title,
        Some(Stage::Bytes) => s.kef_bytes_title,
        _ => s.kef_sheet_title,
    };
    let mut blocks = vec![Block::Headline(Shown::plain(title))];
    blocks.extend(flow.sheet_card(view, s));
    let close = || FlowPress::Own(Press::CancelRead);
    Some(DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(blocks),
            foot: ButtonsModel::row(Vec::new()),
            beside: Some(close()),
            close: Close::Press(close()),
            scroll: SCROLL,
        },
        want: 0.0,
    })
}
