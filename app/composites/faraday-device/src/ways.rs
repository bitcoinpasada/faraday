//! The ways over from the scan's read card (`docs/SCANNING.md` §4.2, §5.3; `main`'s `read_go`):
//! what the device tells the card of what stands around a code, and the flow each way takes the
//! code to. Every way the card draws has its arm here.

use faraday_files_area::FiledFor;
use faraday_kernel::feature::{SetupAnswer, SetupInto};
use faraday_kernel::{Ctx, Effects, Feature, Line, Public, Show, Ticket, Top, Worded};
use faraday_port::bytes::Bytes;
use faraday_scan::{Beside, Gone, Kind, Route, Way};
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::update::{forget_carried, scan_closed};
use crate::{Device, Msg, Out, Page, State};

/// Costs, for a PSBT, its parse and the wallet it spends from (a script derivation). What the card's ways over depend on that the
/// scan does not see.
pub(crate) fn beside(state: &State, code: &[u8], cx: &Ctx<'_>) -> Beside {
    Beside {
        spends_from: faraday_signing_area::spends_from(cx, code),
        same_spend: state.signing.spend_copy(cx, code).is_some(),
        signs_messages: faraday_signing_area::offers_message(&cx.view),
    }
}

/// What the flow a way leads to says of the code. Only [`Took::Taken`] ends the scan ([`settled`]),
/// so a way that did not hand the code over leaves the card up with it.
#[must_use]
enum Took {
    /// The flow takes the code, by these messages.
    Taken(Effects<Msg, Out>),
    /// It does not, and the note says why.
    Refused(Effects<Msg, Out>),
    /// The vault owner, beside the app, is asked: it answers by the scan's ticket.
    Asked(Effects<Msg, Out>),
}

impl Took {
    fn refused(why: impl Worded + Public) -> Took {
        Took::Refused(Effects::none().note(why))
    }
}

/// Why a flow does not take the read card's code, where the flow has no words of its own for it.
#[derive(Public)]
enum NotTaken {
    /// Add a key is adding a key.
    Adding,
    /// Add a key holds something typed.
    KeyTyped,
    /// Lightning node key holds words or a passphrase typed.
    WordsTyped,
    /// Decode a Lightning invoice holds one typed and not decoded.
    InvoiceTyped,
    /// The code is not the text the flow reads.
    Unread,
}

impl Worded for NotTaken {
    fn words(&self, _show: &Show<'_>) -> Line {
        Line::Fixed(match self {
            NotTaken::Adding => EN.read_key_adding,
            NotTaken::KeyTyped => EN.read_key_typed,
            NotTaken::WordsTyped => EN.read_words_typed,
            NotTaken::InvoiceTyped => EN.read_invoice_typed,
            NotTaken::Unread => EN.read_not_taken,
        })
    }
}

/// The way pressed: the flow it leads to is asked, and the scan hears what it said.
pub(crate) fn pressed(
    state: &mut State,
    ticket: Ticket,
    gone: &Gone,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    match taken(state, ticket, gone, cx) {
        Took::Taken(fx) => settled(state, ticket, gone.kind, cx).and(fx),
        Took::Refused(fx) => fx.and(Device::update(
            state,
            Msg::Scan(faraday_scan::Msg::WayRefused(ticket)),
            cx,
        )),
        Took::Asked(fx) => fx,
    }
}

/// The vault owner's answer to a setup code or entries: what it did not take stays on the card,
/// and it has said why.
pub(crate) fn answered(
    state: &mut State,
    ticket: Ticket,
    answer: &SetupAnswer,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    match answer {
        // An answer to a scan that ended since closes nothing.
        SetupAnswer::Taken if state.scan.offers(ticket) => settled(state, ticket, Kind::Totp, cx),
        SetupAnswer::Taken => Effects::none(),
        SetupAnswer::Refused => {
            Device::update(state, Msg::Scan(faraday_scan::Msg::WayRefused(ticket)), cx)
        }
    }
}

/// The code of `kind` was taken: the area that asked for the scan hears it closed, and the scan
/// ends.
fn settled(state: &mut State, ticket: Ticket, kind: Kind, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    scan_closed(state, cx)
        .and(forget_carried(state, kind, cx))
        .and(Device::update(
            state,
            Msg::Scan(faraday_scan::Msg::WayTaken(ticket)),
            cx,
        ))
}

/// Each way's flow, asked before anything is sent to it: a message cannot come back with a no.
fn taken(state: &State, ticket: Ticket, gone: &Gone, cx: &Ctx<'_>) -> Took {
    match &gone.way {
        Way::Key | Way::Share => key(state, gone, cx),
        Way::Sweep => match state.wallets.takes_sweep(gone.code(), cx) {
            Ok(()) => Took::Taken(to(Msg::Wallets(faraday_wallets_area::Msg::sweep_card(
                code(gone),
            )))),
            Err(why) => Took::refused(why),
        },
        Way::Lightning => match text(gone.code()) {
            _ if state.tools.lightning().words_typed() => Took::refused(NotTaken::WordsTyped),
            Some(words) => Took::Taken(
                faraday_tools_area::Msg::lightning_aezeed(words)
                    .into_iter()
                    .fold(Effects::none(), |fx, m| fx.then(Msg::Tools(m)))
                    .out(Out::Open(Page::Tools(faraday_tools_area::Page::Lightning))),
            ),
            None => Took::refused(NotTaken::Unread),
        },
        Way::Invoice => match text(gone.code()) {
            _ if state.tools.lightning().invoice_typed() => Took::refused(NotTaken::InvoiceTyped),
            Some(invoice) => Took::Taken(opens(
                Page::Tools(faraday_tools_area::Page::Invoice),
                Msg::Tools(faraday_tools_area::Msg::invoice_text(invoice.as_str())),
            )),
            None => Took::refused(NotTaken::Unread),
        },
        Way::AddTo(vault, _) => setup(ticket, gone, SetupInto::Open(*vault)),
        Way::Unlock(file, name) => setup(ticket, gone, SetupInto::Locked(*file, name.clone())),
        // The code is not kept, which the card said: Vaults opens Make a new vault where no vault
        // file is held.
        Way::MakeVault => Took::Taken(Effects::none().out(Out::Vaults)),
        // The spend may have ended under the card: the PSBT is then one to sign.
        Way::Collect if state.signing.spend_copy(cx, gone.code()).is_some() => Took::Taken(opens(
            Page::Signing(faraday_signing_area::Page::Spend),
            Msg::Signing(faraday_signing_area::Msg::spend_copy(code(gone))),
        )),
        Way::Collect | Way::Sign => filed(gone, FiledFor::Sign),
        Way::Decode => filed(gone, FiledFor::Decode),
        Way::Wallet => filed(gone, FiledFor::LoadWallet),
        Way::Restore => filed(gone, FiledFor::RestoreShares),
        Way::Check => filed(gone, FiledFor::CheckMessage),
        Way::UseKey => filed(gone, FiledFor::UseKey),
        Way::RestoreGpg => filed(gone, FiledFor::RestoreGpg),
        Way::Note => filed(gone, FiledFor::AddToVault),
        // The card offers it only for a code whose own bytes are text.
        Way::SignMessage => match core::str::from_utf8(gone.own()).map(SecretText::of) {
            Ok(own) => match state.signing.takes_message(&own) {
                Ok(()) => Took::Taken(opens(
                    Page::Signing(faraday_signing_area::Page::Message),
                    Msg::Signing(faraday_signing_area::Msg::sign_message_text(own)),
                )),
                Err(why) => Took::refused(why),
            },
            Err(_) => Took::refused(NotTaken::Unread),
        },
        Way::Keep => Took::Taken(to(Msg::Files(faraday_files_area::Msg::KeepScanned(
            name(gone),
            code(gone),
        )))),
        Way::Open => Took::Taken(to(Msg::Keys(faraday_keys_area::Msg::OpenKrux(
            state.waiting.wallet_key().map_or(
                faraday_keys_area::KruxFor::SeedSheet,
                faraday_keys_area::KruxFor::Wallet,
            ),
            faraday_kernel::KruxFrom::Code(code(gone)),
        )))),
        // The scan part takes it itself, carding the code again as an unknown one, so it never
        // leaves the scan.
        Way::NotEncrypted => Took::refused(NotTaken::Unread),
    }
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
fn filed(gone: &Gone, next: FiledFor) -> Took {
    Took::Taken(to(Msg::Files(faraday_files_area::Msg::TakeFor(
        name(gone),
        code(gone),
        next,
    ))))
}

/// A setup code or entries go up to the vault owner, with the vault the way named.
fn setup(ticket: Ticket, gone: &Gone, into: SetupInto) -> Took {
    match text(gone.code()) {
        Some(code) => {
            Took::Asked(Effects::none().out(Out::Top(Top::SetupCode(ticket, code, into))))
        }
        None => Took::refused(NotTaken::Unread),
    }
}

/// A seed opens Add a key begun afresh and its sheet over it; a codex32 string, a share or an
/// extended private key opens its form with it in. Nothing typed at Add a key gives way to it.
fn key(state: &State, gone: &Gone, cx: &Ctx<'_>) -> Took {
    use faraday_add_key::NoRoom;
    let part = match gone.kind.route() {
        Route::Part(form) | Route::Load(form @ faraday_forms::Form::Codex32) => Some(form),
        _ => None,
    };
    match state.keys.add_key().room_for(part) {
        Ok(()) => {}
        Err(NoRoom::Adding) => return Took::refused(NotTaken::Adding),
        Err(NoRoom::Typed) => return Took::refused(NotTaken::KeyTyped),
    }
    if part.is_none() && matches!(gone.kind.route(), Route::Load(_)) {
        return Took::Taken(to(Msg::Keys(faraday_keys_area::Msg::AddKeySeed(code(
            gone,
        )))));
    }
    crate::krux_contents::elsewhere(state, gone.kind, gone.code(), (false, true), cx)
        .map_or_else(|| Took::refused(NotTaken::Unread), Took::Taken)
}
