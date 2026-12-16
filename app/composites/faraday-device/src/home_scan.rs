//! Home's Scan: what it read goes where its kind goes (`docs/SCANNING.md` §4.2), the kind the
//! one classifier gave it at the read (§4.6), so nothing is read twice. Each kind that comes into
//! the session ends on Home with its row marked (F356, §5.4); a cosigner's key a wallet being made
//! waits for ends in its slot.

use faraday_kernel::{Ctx, Effects, ScanFor};
use faraday_port::bytes::Bytes;
use faraday_scan::Kind;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::{Msg, Out, State};

/// A code Home's Scan took, as read. A seed opens the seed sheet over the page, and lands on its
/// key once the sheet has added it. A wallet description is loaded as a wallet (its confirmation
/// sheet first where the session asks for one) and landed on. A PSBT is filed, or where it is
/// another device's copy of the spend under way, added to that spend; both are landed on. A GPG
/// file is filed and landed on. While a slot of the wallet being made waits for a cosigner's key
/// (`ScanFor::HomeForSlot`), an account key goes to it, as does a description that holds the slot's
/// key. The scan takes no other kind (`faraday_scan_part::asked` names the rest on its line), so
/// nothing else comes here.
pub(crate) fn read(state: &State, kind: Kind, code: &[u8], cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match kind {
        Kind::SeedWords | Kind::SeedQr | Kind::CompactSeedQr => Effects::none().then(Msg::Wallets(
            faraday_wallets_area::Msg::home_seed(Bytes::new(code.to_vec())),
        )),
        // A cosigner's key, while a wallet being made waits for one: it is filed and fills the slot
        // that waits (`main`'s `create_scan_arrived`).
        Kind::AccountKey => key_elsewhere(code),
        Kind::Wallet => match core::str::from_utf8(code) {
            // So does a description the slot can take its key from; any other is a wallet's.
            Ok(text) if state.wallets.awaits_key_of(text, cx) => key_elsewhere(code),
            Ok(text) => Effects::none().then(Msg::Files(faraday_files_area::Msg::Described(
                Text::of(text.trim()),
            ))),
            Err(_) => Effects::none(),
        },
        Kind::Psbt => psbt(state, code, cx),
        Kind::Gpg => Effects::none().then(Msg::Files(faraday_files_area::Msg::TakeScanned(
            gpg_name(code),
            Bytes::new(code.to_vec()),
        ))),
        _ => Effects::none(),
    }
}

/// The name a GPG file scanned is filed under: a key Faraday restores under its own,
/// `{name}-{fp8}.asc`, so two keys never clash; any other under one name.
fn gpg_name(code: &[u8]) -> Text {
    match faraday_pgp::Certificate::read(code) {
        Ok(cert) => {
            let id = cert.user_ids().first().map_or("", |u| u.as_str());
            faraday_pgp::public_file_name(id, &cert.fingerprint())
        }
        Err(_) => Text::of(EN.scan_gpg_file),
    }
}

/// What the scanner is asked for: while a wallet being made waits for a cosigner's key, Home's Scan
/// takes one too.
pub(crate) fn ask_of(state: &State, scan: ScanFor) -> ScanFor {
    if scan == ScanFor::Home && state.wallets.awaits_cosigner() {
        ScanFor::HomeForSlot
    } else {
        scan
    }
}

/// A cosigner's key, to the wallet being made.
fn key_elsewhere(code: &[u8]) -> Effects<Msg, Out> {
    Effects::none().then(Msg::Wallets(faraday_wallets_area::Msg::home_key(
        Bytes::new(code.to_vec()),
    )))
}

/// A PSBT: another device's copy of the spend under way is added to its signatures, and the
/// spend's row is the one landed on; any other is filed, and its Waiting row is.
fn psbt(state: &State, code: &[u8], cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let bytes = Bytes::new(code.to_vec());
    match state.signing.spend_copy(cx, code) {
        Some(under) => {
            let fx =
                Effects::none().then(Msg::Signing(faraday_signing_area::Msg::spend_copy(bytes)));
            match under.wallet {
                Some(wallet) => {
                    fx.then(Msg::Landed(faraday_kernel::session::Landed::Wallet(wallet)))
                }
                // A spend of no loaded wallet has no row: Home is shown, nothing marked.
                None => fx.out(Out::Open(crate::Page::Home)),
            }
        }
        None => Effects::none().then(Msg::Files(faraday_files_area::Msg::TakeScanned(
            Text::of(EN.scan_psbt_file),
            bytes,
        ))),
    }
}

/// A code Spend from a backup's scanner took, as read: a seed opens the seed sheet, which says what
/// it came to; a part of a key opens Add a key on its form with it in; a wallet's description, a split sheet and a PSBT are filed, and the tab takes them
/// from Files; a cosigner's account key goes to the form that asked for it. Its scans ask for no
/// other kind (`faraday_scan_part::asked` for `ScanFor::Any`, `Psbt` and `Cosigner`).
pub(crate) fn spend_read(kind: Kind, code: &[u8]) -> Effects<Msg, Out> {
    use faraday_wallets_area::Msg as W;
    let bytes = Bytes::new(code.to_vec());
    let to = match kind {
        Kind::SeedWords | Kind::SeedQr | Kind::CompactSeedQr => W::SpendSeed(bytes),
        Kind::Slip39Share | Kind::Codex32Share | Kind::Codex32Secret => W::SpendPart(bytes),
        Kind::Wallet | Kind::SplitSheets => W::SpendCode(false, bytes),
        Kind::Psbt => W::SpendCode(true, bytes),
        // Its sheet asks the passphrase, and the seed it holds comes back to the intake.
        Kind::Kef => {
            return Effects::none().then(Msg::Keys(faraday_keys_area::Msg::OpenKrux(
                faraday_keys_area::KruxFor::Intake,
                faraday_kernel::KruxFrom::Code(bytes),
            )));
        }
        // The form that shapes a wallet from seeds asked for a cosigner's key.
        Kind::AccountKey => match core::str::from_utf8(code) {
            Ok(text) => W::Scanned(SecretText::of(text)),
            Err(_) => return Effects::none(),
        },
        _ => return Effects::none(),
    };
    Effects::none().then(Msg::Wallets(to))
}
