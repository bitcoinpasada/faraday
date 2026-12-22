//! Home's Scan: what it read goes where its kind goes (`docs/SCANNING.md` §4.2), the kind the
//! one classifier gave it at the read (§4.6), so nothing is read twice. Each kind that comes into
//! the session ends on Home with its row marked (F356, §5.4); a cosigner's key a wallet being made
//! waits for ends in its slot.

use faraday_files_area::ReadBy;
use faraday_kernel::{Ctx, Effects, ScanFor};
use faraday_port::bytes::Bytes;
use faraday_scan::Kind;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::update::{area_read, area_read_code, forget_carried};
use crate::{Msg, Out, State};

/// A code Home's Scan took, as read. A seed opens the seed sheet over the page, and lands on its
/// key once the sheet has added it. A wallet description is loaded as a wallet (its confirmation
/// sheet first where the session asks for one) and landed on. A PSBT is filed, or where it is
/// another device's copy of the spend under way, added to that spend; both are landed on. A GPG
/// file is filed and landed on. While a slot of the wallet being made waits for a cosigner's key
/// (`ScanFor::HomeForSlot`), an account key goes to it, as does a description that holds the slot's
/// key. The scan takes no other kind (`faraday_scan_part::asked` names the rest on its line), so
/// nothing else comes here. A Krux code's description and PSBT come here too: `by` says what read
/// it, which is where a description that does not load is said.
pub(crate) fn read(
    state: &State,
    kind: Kind,
    code: &[u8],
    by: ReadBy,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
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
                by,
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

/// The name a public code is filed under: the one it was sent under in Faraday's file envelope, a
/// GPG file's own, or one name for its extension, which Files numbers where it is taken
/// (`main`'s `scanned_file_name`).
pub(crate) fn file_name(kind: Kind, named: Option<Text>, ext: &str, code: &[u8]) -> Text {
    match (named, kind) {
        (Some(name), _) => name,
        (None, Kind::Gpg) => gpg_name(code),
        (None, _) => Text::fill(EN.scan_file, &[ext]),
    }
}

/// Costs a SHA-1 of each key. Restore a GPG key's Scan the public key read a GPG file (`main`'s
/// `gpg_restore_scanned`): a public key is filed and its restore opens; any other GPG file is not
/// kept, and the scan opens again saying so.
fn public_key(state: &mut State, code: &[u8]) -> Effects<Msg, Out> {
    if !faraday_backup_flow::is_public_key(code) {
        state.waiting.ask_scan(crate::Area::GpgPublic);
        return Effects::none().then(Msg::Scan(faraday_scan::Msg::Refused(
            ScanFor::GpgPublic,
            Text::of(EN.gpg_restore_not_public),
        )));
    }
    Effects::none().then(Msg::Files(faraday_files_area::Msg::TakePublicKey(
        gpg_name(code),
        Bytes::new(code.to_vec()),
    )))
}

/// The name a GPG file scanned is filed under: a key Faraday restores under its own,
/// `{name}-{fp8}.asc`, read as the backup flow's restore reads it, so two keys never clash; any
/// other under one name.
fn gpg_name(code: &[u8]) -> Text {
    faraday_backup_flow::scanned_gpg_name(code).unwrap_or_else(|| Text::of(EN.scan_gpg_file))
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

/// Home's Scan opened by the device itself (again, after a description that did not load; or to
/// stand on what a Krux code held): Home waits for its read, and what it takes is what a press on
/// Scan would have it take now.
pub(crate) fn reopened(state: &mut State) -> ScanFor {
    state.waiting.ask_scan(crate::Area::Home);
    ask_of(state, ScanFor::Home)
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

/// Whether the scan in flight sends `kind` to where it loads: a seed, a share or a Krux code read
/// on a key slot's Scan of Make a new wallet, on Add a key's own or on New key's.
pub(crate) fn loads_by_kind(state: &State, kind: Kind) -> bool {
    (kind.part_form().is_some() || kind.seed() || kind == Kind::Kef)
        && (state.key_scans() || state.slot_scans())
}

/// A seed, a share or a Krux code, as [`loads_by_kind`] says (`main`'s `read_into_slot`,
/// `scan_lands` and the form's own scan): a seed to the seed sheet, a share to its form with it
/// in, a Krux code to its passphrase sheet, whose seed goes where a SeedQR read there does.
pub(crate) fn key_read(state: &mut State, kind: Kind, code: &[u8]) -> Effects<Msg, Out> {
    use faraday_wallets_area::Msg as W;
    let slot = state.slot_scans();
    let _ = state.waiting.scanned();
    if kind == Kind::Kef {
        let code = Bytes::new(code.to_vec());
        return Effects::none().then(if slot {
            Msg::Wallets(W::SlotKrux(code))
        } else {
            Msg::Keys(faraday_keys_area::Msg::KruxScanned(code))
        });
    }
    let Some(form) = kind.part_form() else {
        let seed = Bytes::new(code.to_vec());
        return Effects::none().then(if slot {
            Msg::Wallets(W::SlotSeed(seed))
        } else {
            Msg::Keys(faraday_keys_area::Msg::SeedScanned(seed))
        });
    };
    let Ok(text) = core::str::from_utf8(code) else {
        return Effects::none();
    };
    let part = faraday_text::secret::SecretText::of(text.trim());
    Effects::none().then(if slot {
        Msg::Wallets(W::SlotPart(form.code(), part))
    } else {
        Msg::Keys(faraday_keys_area::Msg::PartScanned(form.code(), part))
    })
}

/// Where what a scan read goes: by its kind for Spend from a backup's scanner, a key's and Home's,
/// else to the area that asked.
pub(crate) fn went(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match msg {
        Msg::Read(_, text) if state.waiting.public_key_scan() => {
            let _ = state.waiting.scanned();
            public_key(state, text.as_str().as_bytes())
        }
        Msg::ReadCode(_, code) if state.waiting.public_key_scan() => {
            let _ = state.waiting.scanned();
            public_key(state, code.expose())
        }
        // Spend from a backup's scanner takes what its cards name, each kind to its own place.
        Msg::Read(kind, text) if state.spend_scans() => {
            let _ = state.waiting.scanned();
            spend_read(kind, text.as_str().as_bytes())
        }
        Msg::ReadCode(kind, code) if state.spend_scans() => {
            let _ = state.waiting.scanned();
            spend_read(kind, code.expose())
        }
        // A seed, a share or a Krux code read on a key slot's Scan of Make a new wallet, on Add a
        // key's own or on New key's go by their kind; every other goes to the asker as text.
        Msg::Read(kind, text) if loads_by_kind(state, kind) => {
            let fx = forget_carried(state, kind, cx);
            fx.and(key_read(state, kind, text.as_str().as_bytes()))
        }
        Msg::ReadCode(kind, code) if loads_by_kind(state, kind) => {
            let fx = forget_carried(state, kind, cx);
            fx.and(key_read(state, kind, code.expose()))
        }
        // Home's Scan routes what it read by its kind; any other ask's area takes it, a
        // wallet's key scanner by its kind.
        Msg::Read(kind, text) if state.waiting.home_scans() => {
            let _ = state.waiting.scanned();
            let fx = forget_carried(state, kind, cx);
            fx.and(read(
                state,
                kind,
                text.as_str().as_bytes(),
                ReadBy::HomeScan,
                cx,
            ))
        }
        Msg::Read(kind, text) => area_read(state, kind, text, cx),
        Msg::ReadCode(kind, code) if state.waiting.home_scans() => {
            let _ = state.waiting.scanned();
            let fx = forget_carried(state, kind, cx);
            fx.and(read(state, kind, code.expose(), ReadBy::HomeScan, cx))
        }
        Msg::ReadCode(kind, code) => area_read_code(state, kind, code, cx),
        _ => Effects::none(),
    }
}
