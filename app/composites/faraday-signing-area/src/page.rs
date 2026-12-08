use faraday_kernel::{Show, View};
use faraday_present::aids::{Aids, Hands};
use faraday_organisms::Ui;
use faraday_present::{Drawn, Page};

use crate::{Body, Over, Press};

impl Drawn<Press> for Body<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Body::Decode(m) => ui.within(Press::Decode, |ui| faraday_decode::Decode::draw(m, ui)),
            Body::NonceCheck(m) => {
                ui.within(Press::Nonce, |ui| faraday_templates::flow::draw(&**m, ui))
            }
            Body::SignerCheck(m) => {
                ui.within(Press::Signer, |ui| faraday_templates::flow::draw(&**m, ui))
            }
            Body::Spend(m) => ui.within(Press::Spend, |ui| faraday_templates::flow::draw(&**m, ui)),
            Body::Message(m) | Body::CheckMessage(m) => ui.within(Press::Messages, |ui| {
                faraday_messages::Messages::draw(m, ui)
            }),
        }
    }
}

impl Drawn<Press> for Over<'_> {
    fn draw(&self, _ui: &mut Ui<'_, Press>) {
        match self {
            Over::None(never, _) => match *never {},
        }
    }
}

impl<'s> Hands<'s, Press> for Body<'s> {
    fn aids(&self, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Body::Decode(_)
            | Body::NonceCheck(_)
            | Body::SignerCheck(_)
            | Body::Spend(_)
            | Body::Message(_)
            | Body::CheckMessage(_) => Aids::none(),
        }
    }
}

impl<'s> Hands<'s, Press> for Over<'s> {
    fn aids(&self, _view: &View<'s>, _show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Over::None(never, _) => match *never {},
        }
    }
}
