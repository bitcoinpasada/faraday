//! The visit's page (`main`'s `screens/visit.rs`): In Faraday and On the stick side by side on a
//! wide panel, as tabs on a small one, the log under them; the sheet on show is drawn alone, as it
//! takes every press.
//!
//! Left to the Files composite and the frame: the stick pills and Files' badge for a stick not
//! visited (the frame's), the file menus and the open vaults (Files'), Delete files (the delete
//! and zeroing feature's).

use faraday_organisms::Ui;
use faraday_organisms::content;
use faraday_organisms::sheet;
use faraday_templates::menu_page::page_span;
use faraday_templates::panes::list_detail;
use faraday_templates::screen::page_room;

use crate::{Model, Press, StickVisit};

impl faraday_present::Page for StickVisit {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        // A sheet that stands takes every press: the page under it is not drawn, as it would
        // keep its presses in the same layer.
        if let Some(dialog) = &model.sheet {
            let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
            sheet::dialog(dialog, ui, (0.0, w, h));
            return;
        }
        let (cw, _) = page_room(ui);
        let page = &model.page;
        match list_detail(cw).filter(|_| !ui.compact) {
            Some(p) => {
                let a = content::draw(&page.faraday, ui, (p.pane_x, 0.0, p.pane_w));
                let b = content::draw(&page.stick, ui, (p.card_x, 0.0, p.card_w));
                content::draw(
                    &page.log,
                    ui,
                    (p.pane_x, a.max(b), p.card_x + p.card_w - p.pane_x),
                );
            }
            None => {
                let (x, w) = page_span(ui.compact, 0.0, cw);
                let mut y = 0.0;
                if ui.compact {
                    y += content::draw(&page.tabs, ui, (x, y, w));
                }
                let body = if page.tab_stick || !ui.compact {
                    &page.stick
                } else {
                    &page.faraday
                };
                if !ui.compact {
                    y += content::draw(&page.faraday, ui, (x, y, w));
                }
                y += content::draw(body, ui, (x, y, w));
                content::draw(&page.log, ui, (x, y, w));
            }
        }
    }
}
