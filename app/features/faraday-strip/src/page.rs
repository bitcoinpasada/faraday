use faraday_organisms::{Pressed, Ui, sheet};

use crate::{Hosted, Model, Press, Strip};

impl faraday_present::Page for Strip {
    type Press = Press;

    /// The strip along the foot, and over it the Samples sheet where it is open.
    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        faraday_organisms_online::strip::draw(&model.bar, ui);
        if let Some(open) = &model.sheet {
            let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
            sheet::draw(open, ui, (w, h));
        }
    }
}

impl<R: Pressed> faraday_present::Drawn<R> for Hosted<'_, R> {
    /// The strip along the foot with the aids of what is on show, and over it the Samples sheet
    /// where it is open.
    fn draw(&self, ui: &mut Ui<'_, R>) {
        faraday_organisms_online::strip::draw(&self.bar, ui);
        if let Some(open) = &self.sheet {
            let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
            ui.within(self.lift, |ui| sheet::draw(open, ui, (w, h)));
        }
    }
}
