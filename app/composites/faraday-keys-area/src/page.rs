use faraday_add_key::AddKey;
use faraday_bip85::Bip85;
use faraday_codex_shares::CodexShares;
use faraday_convert::Convert;
use faraday_keygen::KeyGen;
use faraday_krux::Krux;
use faraday_organisms::Ui;
use faraday_present::{Drawn, Page};
use faraday_randomness::Randomness;
use faraday_secure_boot::SecureBoot;
use faraday_vanity::Vanity;

use crate::{Body, Over, Press};

impl Drawn<Press> for Body<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Body::KeyGen(m) => ui.within(Press::KeyGen, |ui| KeyGen::draw(m, ui)),
            Body::Randomness(m) => ui.within(Press::Randomness, |ui| Randomness::draw(m, ui)),
            Body::Entry(m) => ui.within(Press::AddKey, |ui| AddKey::draw(m, ui)),
            Body::KefTool(m) => ui.within(Press::Krux, |ui| Krux::draw(m, ui)),
            Body::Bip85(m) => ui.within(Press::Bip85, |ui| Bip85::draw(m, ui)),
            Body::Convert(m) => ui.within(Press::Convert, |ui| Convert::draw(m, ui)),
            Body::Vanity(m) => ui.within(Press::Vanity, |ui| Vanity::draw(m, ui)),
        }
    }
}

impl Drawn<Press> for Over<'_> {
    fn draw(&self, ui: &mut Ui<'_, Press>) {
        match self {
            Over::CodexShares(m) => ui.within(Press::CodexShares, |ui| CodexShares::draw(m, ui)),
            Over::Krux(m) => ui.within(Press::KruxSheet, |ui| {
                let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
                faraday_organisms::sheet::dialog(m, ui, (0.0, w, h));
            }),
            Over::SecureBoot(m) => ui.within(Press::SecureBoot, |ui| SecureBoot::draw(m, ui)),
        }
    }
}
