use faraday_organisms::Ui;
use faraday_port::values::Anchor;
use faraday_templates::menu_page;

use crate::{CodexShares, Model, Press};

/// Where the sheet's body stands in its scroll: a body taller than the window (the small panel,
/// where the worksheet is below the strings) scrolls by the wheel, a finger and Tab. Each begin
/// is a place of its own, so a worksheet begun afresh opens at its top.
fn scroll(round: u32) -> Anchor {
    Anchor {
        scope: "codex_shares.Body",
        n: round,
    }
}

impl faraday_present::Page for CodexShares {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        menu_page::draw_content_tools(&model.blocks, &model.tools, ui, scroll(model.round));
        // The ask stands over an open cell's working too.
        if let Some(dialog) = model.asking.as_deref().or(model.cell.as_ref()) {
            // Nothing under the dialog is within reach; a press beside it closes it.
            ui.clear_hits();
            let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
            faraday_organisms::sheet::dialog(dialog, ui, (0.0, w, h));
        }
    }
}
