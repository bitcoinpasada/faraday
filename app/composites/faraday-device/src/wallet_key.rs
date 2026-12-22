//! A wallet's key scanner, opened by a spend short of a key: what it read goes where its kind goes
//! (`docs/SCANNING.md` §4.3, `main`'s `wallet_key_code`).

use faraday_kernel::{Effects, WalletId};
use faraday_port::bytes::Bytes;
use faraday_scan::{Kind, Route};
use faraday_text::secret::SecretText;

use crate::{Msg, Out};

/// A code the key scanner of `wallet` took, as read. A seed is matched to the wallet's missing
/// keys: one of them loads, and for any other the seed sheet asks a passphrase. A codex32 string
/// or a SLIP-39 share goes to its form in Add a key, begun for the wallet, which takes the key once
/// whole as one of the wallet's. The scan takes no other kind (`faraday_scan_part::asked`).
pub(crate) fn read(wallet: WalletId, kind: Kind, code: &[u8]) -> Effects<Msg, Out> {
    match kind.route() {
        Route::Load(faraday_forms::Form::Words) => Effects::none().then(Msg::Wallets(
            faraday_wallets_area::Msg::wallet_seed(wallet, Bytes::new(code.to_vec())),
        )),
        Route::Load(form) | Route::Part(form) | Route::Line(form) => {
            match core::str::from_utf8(code) {
                Ok(text) => Effects::none().then(Msg::Keys(faraday_keys_area::Msg::ForSpend {
                    wallet,
                    form: form.code(),
                    part: Some(SecretText::of(text.trim())),
                })),
                Err(_) => Effects::none(),
            }
        }
        // quiet: the scan cards a Krux code and every other kind, with the ways they have; a Krux
        // code's Open comes back here for what it held (`krux_contents`).
        Route::Sheet | Route::Other => Effects::none(),
    }
}
