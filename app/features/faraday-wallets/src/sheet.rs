//! The chart's sheet over the Wallets page (`main`'s `Sheet::Chart`): the field a holder's or a
//! vault's name is typed into, or what [`crate::node_sheet`] shows. The words and what each press does; the drawing is the kit's dialog.

use faraday_kernel::{Show, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{self, DialogModel, SheetModel};
use faraday_organisms::{
    ButtonModel, ButtonsModel, Close, FieldModel, KeyFn, Offered, Shown, Style, Ui,
};
use faraday_port::values::Anchor;
use faraday_text::Text;

use crate::chart::Field;
use crate::{Press, State};

/// Where the sheet's scroll stands.
pub(crate) const SHEET_SCROLL: Anchor = Anchor {
    scope: "wallets.Chart",
    n: 5,
};

/// The chart's sheet while a name is typed in it.
pub struct Sheet<'s>(DialogModel<'s, Press>);

/// A dialog over the page, no page: it hands no aids of its own.
impl faraday_present::aids::NoPage for Sheet<'_> {}

impl Sheet<'_> {
    /// Draws the sheet as a dialog over the page.
    pub fn draw(&self, ui: &mut Ui<'_, Press>) {
        let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
        sheet::dialog(&self.0, ui, (0.0, w, h));
    }
}

/// The chart's open sheet: a name's field with what is typed so far, Cancel and Save; a node, a
/// thing it keeps, what follows from a mark or a passphrase's check ([`crate::node_sheet`]). None
/// while none is open.
pub fn chart_sheet<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Option<Sheet<'s>> {
    let s = show.strings();
    let (wallet, field) = state.chart()?;
    let headline = match field {
        Field::Holder(_) => s.glance_sheet_name_holder,
        Field::VaultName(_) => s.wallets_chart_name_vault,
        Field::Key(_)
        | Field::Passphrase { .. }
        | Field::Node(_)
        | Field::Line(..)
        | Field::Marked(..) => {
            let parts = crate::node_sheet::parts(state, view, (wallet, field), s)?;
            return Some(Sheet(DialogModel {
                sheet: SheetModel {
                    head: None,
                    body: Content(parts.body),
                    foot: ButtonsModel::row(parts.foot),
                    beside: None,
                    close: Close::Press(Press::ChartCancel),
                    scroll: SHEET_SCROLL,
                },
                want: 0.0,
            }));
        }
    };
    let typed = state.chart_name().unwrap_or("");
    let button = |label: &'static str, style: Style, press: Press| ButtonModel {
        label: Shown::plain(label),
        style,
        offered: Offered::Yes(press),
        chosen: false,
        icon: None,
    };
    Some(Sheet(DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(vec![
                Block::Headline(Shown::plain(headline)),
                Block::Field(FieldModel {
                    keys: KeyFn::new(
                        faraday_organisms::Typing::Public(faraday_organisms::PublicField::Name),
                        Press::ChartKey,
                    ),
                    edit: None,
                    label: None,
                    text: Shown::made(Text::of(typed)),
                    focused: true,
                    error: None,
                    offered: Offered::Yes(Press::ChartField),
                }),
            ]),
            foot: ButtonsModel::row(vec![
                button(s.wallets_chart_cancel, Style::Text, Press::ChartCancel),
                button(s.wallets_chart_save, Style::Filled, Press::ChartSave),
            ]),
            beside: None,
            close: Close::Press(Press::ChartCancel),
            scroll: SHEET_SCROLL,
        },
        want: 0.0,
    }))
}
