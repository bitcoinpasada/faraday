//! The ways over from the scan's read card (`docs/SCANNING.md` §4.2, §5.3; `main`'s `read_go`):
//! what the device tells the card of what stands around a code, and the flow each way takes the
//! code to. Every way the card draws has its arm here.

use faraday_files_area::FiledFor;
use faraday_kernel::feature::SetupInto;
use faraday_kernel::{Ctx, Effects, Top};
use faraday_port::bytes::Bytes;
use faraday_scan::{Beside, Gone, Kind, Route, Way};
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::update::{forget_carried, scan_closed};
use crate::{Msg, Out, Page, State};

/// Costs, for a PSBT, its parse and the wallet it spends from (a script derivation). What the card's ways over depend on that the
/// scan does not see.
pub(crate) fn beside(state: &State, code: &[u8], cx: &Ctx<'_>) -> Beside {
    Beside {
        spends_from: faraday_signing_area::spends_from(cx, code),
        same_spend: state.signing.spend_copy(cx, code).is_some(),
        signs_messages: faraday_signing_area::offers_message(&cx.view),
    }
}

/// The way pressed: the area that asked for the scan hears it closed, then the code goes to the
/// flow that takes it.
pub(crate) fn taken(state: &mut State, gone: &Gone, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let wallet = state.waiting.wallet_key();
    let closed = scan_closed(state, cx);
    let closed = closed.and(forget_carried(state, gone.kind, cx));
    let fx = match &gone.way {
        Way::Key | Way::Share => key(state, gone, cx),
        Way::Sweep => to(Msg::Wallets(faraday_wallets_area::Msg::sweep_card(code(
            gone,
        )))),
        Way::Lightning => match text(gone.code()) {
            Some(words) => faraday_tools_area::Msg::lightning_aezeed(words)
                .into_iter()
                .fold(Effects::none(), |fx, m| fx.then(Msg::Tools(m)))
                .out(Out::Open(Page::Tools(faraday_tools_area::Page::Lightning))),
            None => Effects::none(),
        },
        Way::Invoice => match text(gone.code()) {
            Some(invoice) => opens(
                Page::Tools(faraday_tools_area::Page::Invoice),
                Msg::Tools(faraday_tools_area::Msg::invoice_text(invoice.as_str())),
            ),
            None => Effects::none(),
        },
        Way::AddTo(vault, _) => setup(gone, SetupInto::Open(*vault)),
        Way::Unlock(file, name) => setup(gone, SetupInto::Locked(*file, name.clone())),
        // The code is not kept, which the card said: Vaults opens Make a new vault where no vault
        // file is held.
        Way::MakeVault => Effects::none().out(Out::Vaults),
        // The spend may have ended under the card: the PSBT is then one to sign.
        Way::Collect if state.signing.spend_copy(cx, gone.code()).is_some() => opens(
            Page::Signing(faraday_signing_area::Page::Spend),
            Msg::Signing(faraday_signing_area::Msg::spend_copy(code(gone))),
        ),
        Way::Collect | Way::Sign => filed(gone, FiledFor::Sign),
        Way::Decode => filed(gone, FiledFor::Decode),
        Way::Wallet => filed(gone, FiledFor::LoadWallet),
        Way::Restore => filed(gone, FiledFor::RestoreShares),
        Way::Check => filed(gone, FiledFor::CheckMessage),
        Way::UseKey => filed(gone, FiledFor::UseKey),
        Way::RestoreGpg => filed(gone, FiledFor::RestoreGpg),
        Way::Note => filed(gone, FiledFor::AddToVault),
        // The card offers it only for a code whose own bytes are text.
        Way::SignMessage => match core::str::from_utf8(gone.own()) {
            Ok(own) => opens(
                Page::Signing(faraday_signing_area::Page::Message),
                Msg::Signing(faraday_signing_area::Msg::sign_message_text(
                    SecretText::of(own),
                )),
            ),
            Err(_) => Effects::none(),
        },
        Way::Keep => to(Msg::Files(faraday_files_area::Msg::KeepScanned(
            name(gone),
            code(gone),
        ))),
        Way::Open => to(Msg::Keys(faraday_keys_area::Msg::OpenKrux(
            wallet.map_or(
                faraday_keys_area::KruxFor::SeedSheet,
                faraday_keys_area::KruxFor::Wallet,
            ),
            faraday_kernel::KruxFrom::Code(code(gone)),
        ))),
        // quiet: the scan part takes it itself, carding the code again as an unknown one, so it
        // never leaves the scan.
        Way::NotEncrypted => Effects::none(),
    };
    closed.and(fx)
}

fn to(msg: Msg) -> Effects<Msg, Out> {
    Effects::none().then(msg)
}

/// The page opens beside the message that gives it the code.
fn opens(page: Page, msg: Msg) -> Effects<Msg, Out> {
    to(msg).out(Out::Open(page))
}

fn code(gone: &Gone) -> Bytes {
    Bytes::new(gone.code().to_vec())
}

fn text(code: &[u8]) -> Option<SecretText> {
    Some(SecretText::of(core::str::from_utf8(code).ok()?.trim()))
}

/// The name a public code is filed under.
fn name(gone: &Gone) -> Text {
    if gone.kind == Kind::Psbt && gone.named.is_none() {
        return Text::of(EN.scan_psbt_file);
    }
    crate::home_scan::file_name(gone.kind, gone.named.clone(), gone.ext, gone.code())
}

/// A public kind is filed, and its flow opens on the file.
fn filed(gone: &Gone, next: FiledFor) -> Effects<Msg, Out> {
    to(Msg::Files(faraday_files_area::Msg::TakeFor(
        name(gone),
        code(gone),
        next,
    )))
}

/// A setup code or entries go up to the vault owner, with the vault the way named.
fn setup(gone: &Gone, into: SetupInto) -> Effects<Msg, Out> {
    match text(gone.code()) {
        Some(code) => Effects::none().out(Out::Top(Top::SetupCode(code, into))),
        None => Effects::none(),
    }
}

/// A seed opens Add a key and its sheet over it; a codex32 string, a share or an extended private
/// key opens its form with it in.
fn key(state: &mut State, gone: &Gone, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    use faraday_keys_area::Msg as K;
    if matches!(gone.kind.route(), Route::Load(faraday_forms::Form::Words)) {
        return to(Msg::Keys(K::AddKeyForTool)).then(Msg::Keys(K::AddKey(
            faraday_add_key::Msg::SeedCode(code(gone)),
        )));
    }
    crate::krux_contents::elsewhere(state, gone.kind, gone.code(), (false, true), cx)
        .unwrap_or_else(Effects::none)
}
