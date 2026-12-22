//! What a Krux code held that is no seed and no note, taken where its kind goes for the page the
//! code was opened for (`docs/KEF.md` §6; `main`'s `kef_road_after_seed`, which handed it to its
//! scanner: `scan_part_routed`, `intake_key_part`, `scan_landed`). A share or a codex32 string goes
//! to its form with it in, an extended private key to its form, a wallet description and a PSBT
//! where Home's Scan takes them (F356 points 2 and 3), an address to Check an address. An
//! aezeed, and a code still sealed (past the depth, or after Not encrypted), stand as the read
//! card, with only the ways over the device routes, as `main` opened its scanner on them. Any
//! other public kind (an account key, a GPG public key, a signed message, an invoice) is filed and
//! said or landed on, as `main` filed it. What is left (a private key of no form, and a public kind
//! with a secret beside it) is named as not taken, on the sheet or the tool that opened it;
//! nothing of it is filed or shown.

use faraday_files_area::ReadBy;
use faraday_kernel::{Ctx, Effects};
use faraday_keys_area::KruxFor;
use faraday_port::bytes::Bytes;
use faraday_scan::{Kind, Route};
use faraday_text::secret::SecretText;

use crate::{Msg, Out, State};

/// Costs a read of the contents as a scan for a key and a `faraday_secrets::check`. The contents of
/// a code opened for `to` (none for the Krux codes tool's own read), taken where their kind goes.
pub(crate) fn landed(
    state: &mut State,
    to: Option<KruxFor>,
    code: &Bytes,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let kind = faraday_scan::opened_kind(cx.compute, code.expose());
    // Before any road, as more than one files what it takes.
    if secret_beside(kind, code.expose(), cx) {
        return not_taken(state, to.is_some(), kind, code);
    }
    let taken = match to {
        // What do you have? takes what its own scanner takes, each kind to its card.
        Some(KruxFor::Intake) => intake(kind, code.expose()),
        // The Seed card takes a share or a codex32 string as its scanner does.
        Some(KruxFor::SeedCard) => part(kind, code.expose()).map(|(_, part)| {
            Effects::none().then(Msg::Checks(faraday_checks_area::Msg::SeedPartOpened(part)))
        }),
        // A key slot of Make a new wallet: a part opens Add a key's form for the slot, and a
        // cosigner's key, or a description that holds one the slot can take, fills it, as one read
        // on its Scan does; any other kind goes as from any page, since no form of Add a key
        // stands open for the slot.
        Some(KruxFor::Slot(slot)) => match part(kind, code.expose()) {
            Some((form, part)) => Some(Effects::none().then(Msg::Keys(
                faraday_keys_area::Msg::SlotPart(slot, form.code(), part),
            ))),
            None => match core::str::from_utf8(code.expose()) {
                Ok(key)
                    if kind == Kind::AccountKey
                        || kind == Kind::Wallet && state.wallets.awaits_key_of(key, cx) =>
                {
                    let fill = faraday_wallets_area::Msg::slot_key(slot, key.trim());
                    Some(Effects::none().then(Msg::Wallets(fill)))
                }
                _ => elsewhere(state, kind, code.expose(), (false, true), cx),
            },
        },
        // Add a key's own form: what it was begun for is kept.
        Some(KruxFor::AddKey) => elsewhere(state, kind, code.expose(), (true, true), cx),
        Some(KruxFor::SeedSheet) => elsewhere(state, kind, code.expose(), (false, true), cx),
        // A wallet's key scanner takes a share, a codex32 string or an extended private key for
        // that wallet, as it does read there; any other kind goes as from any page.
        Some(KruxFor::Wallet(wallet)) => match kind.route() {
            Route::Sheet | Route::Other => elsewhere(state, kind, code.expose(), (false, true), cx),
            Route::Load(_) | Route::Part(_) | Route::Line(_) => {
                Some(crate::wallet_key::read(wallet, kind, code.expose()))
            }
        },
        None => elsewhere(state, kind, code.expose(), (false, false), cx),
    };
    // An account key from What do you have? is not taken: only the form that shapes a wallet from
    // seeds asks for one, by a scan of its own.
    let kept = to == Some(KruxFor::Intake) && kind == Kind::AccountKey;
    taken
        .or_else(|| {
            (!kept)
                .then(|| filed(state, to, kind, code.expose(), cx))
                .flatten()
        })
        .unwrap_or_else(|| not_taken(state, to.is_some(), kind, code))
}

/// Costs a `faraday_secrets::check`. Whether text of a public kind has a secret in it: a key, a
/// link or a wallet description with a seed or a private key beside it, which the file
/// classifier does not know in every form (an `nsec1` key, an Electrum seed, an armoured key), so
/// Files would keep it as public. A file sent in Faraday's envelope is base64 here, and goes on
/// as it was sent.
fn secret_beside(kind: Kind, code: &[u8], cx: &Ctx<'_>) -> bool {
    use faraday_secrets::TextCheck;
    if kind.secret() {
        return false;
    }
    core::str::from_utf8(code).is_ok_and(|text| {
        matches!(
            faraday_secrets::check(cx.compute, text),
            TextCheck::Secret(_) | TextCheck::Inside(_)
        )
    })
}

/// Costs a read of the contents as a file. A public kind no form or page takes, as `main`'s scanner
/// for anything took it (`file_scanned`, `scan_landed`): filed, a PSBT landed on where Home
/// shows its row, any other in Files, said by its name, and Files opens but over a
/// spend or Spend from a backup; a cosigner's key while a wallet being
/// made waits for one, filed and in its slot; an address, which is no file, to Check an address.
fn filed(
    state: &State,
    to: Option<KruxFor>,
    kind: Kind,
    code: &[u8],
    cx: &Ctx<'_>,
) -> Option<Effects<Msg, Out>> {
    if faraday_scan::on_chain(kind, code) {
        let text = SecretText::of(core::str::from_utf8(code).ok()?.trim());
        let page = crate::Page::Wallets(faraday_wallets_area::Page::CheckAddress);
        return Some(
            Effects::none()
                .out(Out::Open(page))
                .then(Msg::Wallets(faraday_wallets_area::Msg::check_address(text))),
        );
    }
    let file = faraday_scan::opened_file(cx.compute, code)?;
    if kind == Kind::AccountKey && state.wallets.awaits_cosigner() {
        return Some(crate::home_scan::read(
            state,
            kind,
            code,
            ReadBy::KruxSheet,
            cx,
        ));
    }
    let name = crate::home_scan::file_name(kind, file.named, file.ext, file.data.expose());
    if kind == Kind::Psbt {
        return Some(
            Effects::none().then(Msg::Files(faraday_files_area::Msg::TakeScanned(
                name, file.data,
            ))),
        );
    }
    let kept = Effects::none().then(Msg::Files(faraday_files_area::Msg::KeepScanned(
        name, file.data,
    )));
    // A spend under way, and Spend from a backup, stay on show (`main`'s `scan_landed`).
    Some(match to {
        Some(KruxFor::Wallet(_) | KruxFor::Intake) => kept,
        _ => kept.out(Out::Open(crate::Page::FILES)),
    })
}

/// What has no place where the code was opened. An aezeed, and a code still sealed, gone on as an
/// unknown code (`main`'s `kef_road_after_seed`: `unknown_kind`), stand as the read card in place
/// of the sheet, as Home's Scan reads them. Any other kind is named as not taken, on the sheet
/// (`sheet`) or the tool.
fn not_taken(state: &mut State, sheet: bool, kind: Kind, code: &Bytes) -> Effects<Msg, Out> {
    let card = match kind {
        Kind::Aezeed => Some(kind),
        Kind::Kef => Some(faraday_scan::unknown_kind(code.expose())),
        _ => None,
    };
    match card {
        Some(shown) => {
            let ask = crate::home_scan::reopened(state);
            let held = Bytes::new(code.expose().clone());
            Effects::none().then(Msg::Scan(faraday_scan::Msg::Held(
                ask,
                shown,
                held,
                crate::update::ways_taken(),
            )))
        }
        None => Effects::none().then(Msg::Keys(faraday_keys_area::Msg::KruxHanded(
            sheet,
            faraday_krux::Handed::NotTaken(kind),
        ))),
    }
}

/// A share or a codex32 string, with its form, as text.
fn part(kind: Kind, code: &[u8]) -> Option<(faraday_forms::Form, SecretText)> {
    let form = kind.part_form()?;
    let text = core::str::from_utf8(code).ok()?;
    Some((form, SecretText::of(text.trim())))
}

/// What do you have?'s kinds, those its own scanner takes (`ScanFor::Any`, sent on by
/// `home_scan::spend_read`); none for any other. An account key is not one: only the form that
/// shapes a wallet from seeds asks for one, by a scan of its own.
fn intake(kind: Kind, code: &[u8]) -> Option<Effects<Msg, Out>> {
    let takes = kind.seed()
        || kind.part_form().is_some()
        || matches!(kind, Kind::Wallet | Kind::SplitSheets | Kind::Psbt);
    takes.then(|| crate::home_scan::spend_read(kind, code))
}

/// Any other page: a share, a codex32 string or an extended private key opens its form of Add a
/// key with it in (for itself, or with what it was begun for `kept`); a description and a PSBT
/// go where Home's Scan takes them, and land on Home. A description that does not load is said on
/// the sheet (`sheet`) or the tool that opened the code.
fn elsewhere(
    state: &State,
    kind: Kind,
    code: &[u8],
    (kept, sheet): (bool, bool),
    cx: &Ctx<'_>,
) -> Option<Effects<Msg, Out>> {
    use faraday_add_key::Msg as A;
    use faraday_keys_area::Msg as K;
    let opened = if kept {
        Effects::none()
    } else {
        Effects::none().then(Msg::Keys(K::AddKeyForTool))
    };
    let text = || {
        core::str::from_utf8(code)
            .ok()
            .map(|t| SecretText::of(t.trim()))
    };
    match kind.route() {
        Route::Part(form) | Route::Load(form @ faraday_forms::Form::Codex32) => {
            let part = text()?;
            Some(opened.then(Msg::Keys(K::AddKey(A::PartOf(form.code(), part)))))
        }
        Route::Line(form) => {
            let line = text()?;
            Some(
                opened
                    .then(Msg::Keys(K::AddKey(A::FormKept(form.code()))))
                    .then(Msg::Keys(K::AddKey(A::Scanned(line)))),
            )
        }
        _ if matches!(kind, Kind::Wallet | Kind::Psbt) => {
            let by = if sheet {
                ReadBy::KruxSheet
            } else {
                ReadBy::KruxTool
            };
            Some(crate::home_scan::read(state, kind, code, by, cx))
        }
        _ => None,
    }
}
