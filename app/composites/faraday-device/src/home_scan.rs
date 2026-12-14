//! Home's Scan: what it read goes where its kind goes (`docs/SCANNING.md` §4.2), the kind the
//! one classifier gave it at the read (§4.6), so nothing is read twice.

use faraday_kernel::Effects;
use faraday_port::bytes::Bytes;
use faraday_scan::Kind;
use faraday_text::secret::SecretText;

use crate::{Msg, Out, Page};

/// A code Home's Scan took, as read: a seed opens the seed sheet over the page, and a wallet
/// description opens Restore on it. The scan takes no other kind (`faraday_scan_part::asked`
/// for `ScanFor::Home` names the rest on its line), so nothing else comes here.
pub(crate) fn read(kind: Kind, code: &[u8]) -> Effects<Msg, Out> {
    match kind {
        Kind::SeedWords | Kind::SeedQr | Kind::CompactSeedQr => Effects::none().then(Msg::Wallets(
            faraday_wallets_area::Msg::home_seed(Bytes::new(code.to_vec())),
        )),
        Kind::Wallet => match core::str::from_utf8(code) {
            Ok(text) => Effects::none()
                .then(Msg::Wallets(faraday_wallets_area::Msg::restore_described(
                    SecretText::of(text.trim()),
                )))
                .out(Out::Open(Page::Wallets(
                    faraday_wallets_area::Page::Restore,
                ))),
            Err(_) => Effects::none(),
        },
        _ => Effects::none(),
    }
}
