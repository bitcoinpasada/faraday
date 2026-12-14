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
        if !self.apart {
            faraday_organisms_online::strip::draw(&self.bar, ui);
        }
        if let Some(open) = &self.sheet {
            let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
            ui.within(self.lift, |ui| sheet::draw(open, ui, (w, h)));
        }
    }
}

impl<R: Pressed> Hosted<'_, R> {
    /// The bar along the foot of the window that holds the app's frame of another size at
    /// `frame` (`x`, `y`, width and height in pixels): the host's, drawn in the window's pixels.
    pub fn draw_round(&self, ui: &mut Ui<'_, R>, frame: (i32, i32, i32, i32)) {
        faraday_organisms_online::strip::draw_round(&self.bar, ui, frame);
    }
}
