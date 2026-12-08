use faraday_add_key::AddKey;
use faraday_bip85::Bip85;
use faraday_codex_shares::CodexShares;
use faraday_convert::Convert;
use faraday_keygen::KeyGen;
use faraday_krux::Krux;
use faraday_organisms::Ui;
use faraday_kernel::{Show, View};
use faraday_present::aids::{Aided, Aids, Hands};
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
            Over::SecureBoot(m) => ui.within(Press::SecureBoot, |ui| SecureBoot::draw(m, ui)),
        }
    }
}

impl<'s> Hands<'s, Press> for Body<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Body::Entry(m) => AddKey::aids(m, view, show).lifted(Press::AddKey),
            Body::KeyGen(_)
            | Body::Randomness(_)
            | Body::KefTool(_)
            | Body::Bip85(_)
            | Body::Convert(_)
            | Body::Vanity(_) => Aids::none(),
        }
    }
}

impl<'s> Hands<'s, Press> for Over<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Over::CodexShares(m) => CodexShares::aids(m, view, show).lifted(Press::CodexShares),
            Over::SecureBoot(_) => Aids::none(),
        }
    }
}
