use faraday_bip::keys::Fingerprint;
use faraday_port::Text;
use faraday_strings::EN;

use crate::{App, Bip85};

impl Bip85 {
    pub(crate) fn app_name(app: App) -> &'static str {
        match app {
            App::Words => EN.bip85_app_words,
            App::Wif => EN.bip85_app_wif,
            App::Xprv => EN.bip85_app_xprv,
            App::Hex => EN.bip85_app_hex,
            App::Base64 => EN.bip85_app_base64,
            App::Base85 => EN.bip85_app_base85,
        }
    }

    /// What the value is called where it is kept.
    pub(crate) fn title(&self) -> Text {
        Bip85::title_of(self.app, self.key, self.index().unwrap_or(0))
    }

    /// The title of the value of `app` from `key` at `index`.
    pub(crate) fn title_of(app: App, key: Option<[u8; 4]>, index: u32) -> Text {
        let fp = key
            .map(|f| faraday_keys::fp_text(Fingerprint(f)))
            .unwrap_or_default();
        Text::fill(
            EN.bip85_bip_85_index,
            &[Bip85::app_name(app), &fp, &Text::num(u64::from(index))],
        )
    }
}
