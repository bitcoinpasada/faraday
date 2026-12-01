use faraday_organisms::Ui;
use faraday_present::{Drawn, Page};

use crate::{Body, Over, Press};

impl Drawn<Press> for Body<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Body::Decode(m) | Body::NonceCheck(m) | Body::SignerCheck(m) => {
                ui.within(Press::Decode, |ui| faraday_decode::Decode::draw(m, ui))
            }
            Body::Spend(_) | Body::Message(_) | Body::CheckMessage(_) => todo!(),
        }
    }
}

impl Drawn<Press> for Over<'_> {
    fn draw(&self, _ui: &mut Ui<'_, Press>) {
        todo!()
    }
}
