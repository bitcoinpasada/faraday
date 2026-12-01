use faraday_kernel::session::{AddRefusal, AddWallet, FileKind, TakeFile, WalletSource};
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{Carried, Ctx, Effects, Feature, FileId, Notice, Public, ScanFor, View};
use faraday_port::event::Key;
use faraday_secrets::{SecretKind, TextCheck, check};
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_text_field::{Last, Msg as FieldMsg};

use crate::state::{Card, FILL_MAX, TYPED_MAX, Tool};
use crate::work::work;
use crate::{Calculators, Msg, Out, Press, State, units};

/// Why a message is refused before `update` sees it. None is: what a calculator cannot do it
/// says with a note (`Said`).
#[derive(Public)]
pub enum Refusal {}

/// What a note tells the person.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Said {
    /// A text or file over what a field takes.
    TooLong,
    /// A scanned code is a secret of this kind (an index into the names `present` lists): not
    /// used here.
    NotUsedHere(u8),
    /// The file is gone.
    NoSuchFile,
    /// Take to Wallets did not add the wallet.
    NotAdded,
    /// A wallet of several keys is confirmed in Wallets.
    ConfirmInWallets,
}

impl Feature for Calculators {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        state.ensure();
        match msg {
            Msg::Press(press) => press_of(state, press, cx),
            Msg::Field(m) => field(state, m, cx),
            Msg::Scanned(text) => scanned(state, &text, cx),
            Msg::Taken(ticket, id, is_key, done) => {
                // An answer to an ask that a Back, a lock, another calculator or a newer ask
                // has since made stale is dropped.
                if !state.asked.take(ticket) || !state.tool().takes_codes() {
                    return Effects::none();
                }
                let Ok(bytes) = done else {
                    return Effects::none().note(Said::NoSuchFile);
                };
                let _ = id;
                let text = String::from_utf8_lossy(bytes.expose());
                if state.tool() == Tool::ConvertKey {
                    let keys = if is_key {
                        faraday_secrets::read_keys(&text)
                    } else {
                        Vec::new()
                    };
                    let several = keys.len() > 1;
                    let one = (keys.len() == 1).then(|| bare_xpub(&keys[0]).to_owned());
                    state.set_file_keys(if several { keys } else { Vec::new() });
                    if several {
                        return Effects::none();
                    }
                    if let Some(key) = one {
                        return fill(state, &key, cx);
                    }
                }
                fill(state, text.trim(), cx)
            }
            Msg::Added(ticket, done) => {
                if !state.asked.take(ticket) {
                    return Effects::none();
                }
                match done {
                    Ok(_) => Effects::none().out(Out::ShowWallets),
                    Err(boxed) => match *boxed {
                        AddRefusal::Unconfirmed(_) => Effects::none().note(Said::ConfirmInWallets),
                        AddRefusal::Refused(_) => Effects::none().note(Said::NotAdded),
                    },
                }
            }
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            Notice::Left => state.left(),
            // A key loaded or dropped, or another network: what a policy or a key reads as
            // changes.
            Notice::Shared(Changed::Session(
                session::Changed::KeyCame(_)
                | session::Changed::KeyGone(_)
                | session::Changed::Network(_),
            )) => refresh(state, cx),
            Notice::Hide | Notice::Shared(_) | Notice::Facts(_) | Notice::LockStopped => {}
        }
        Effects::none()
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        None
    }
}

/// A key's xpub without its origin, which the converter does not read.
pub(crate) fn bare_xpub(key: &str) -> &str {
    key.rsplit_once(']').map_or(key, |(_, xpub)| xpub)
}

/// Whether a held file can go into such a field: a wallet description, an account key or plain
/// text, never one that holds a secret.
fn fits(kind: FileKind, secret: bool) -> bool {
    !secret && matches!(kind, FileKind::Wallet | FileKind::Key | FileKind::Text)
}

/// Costs what the calculator costs: the shown text is worked out again.
fn refresh(state: &mut State, cx: &Ctx<'_>) {
    let outcome = work(
        cx,
        state.tool(),
        state.text(),
        state.read_as(),
        state.script(),
    );
    state.set_outcome(outcome);
}

/// The field takes `text` in place of what it holds, or a note says it does not fit.
fn fill(state: &mut State, text: &str, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if text.chars().count() > FILL_MAX {
        return Effects::none().note(Said::TooLong);
    }
    if let Some(e) = state.entry_mut() {
        let _ = faraday_text_field::update(&mut e.field, FieldMsg::Fill(SecretText::of(text)), cx);
    }
    refresh(state, cx);
    Effects::none()
}

/// A key, a pointer press or the lines the last frame drew, for the field. Typing is bounded as
/// `main`'s key handler was: a thousand characters, and in Units only digits and one point. Escape
/// clears and leaves.
fn field(state: &mut State, m: FieldMsg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let tool = state.tool();
    let Some(e) = state.entry_mut() else {
        return Effects::none();
    };
    if matches!(m, FieldMsg::Key(Key::Char(_))) && e.field.chars() >= TYPED_MAX {
        return Effects::none();
    }
    // An amount is a number: what the key made of it is checked whole, and put back if it is not
    // one. An amount is no secret.
    let before = e.text().to_owned();
    let _ = faraday_text_field::update(&mut e.field, m, cx);
    let last = e.field.last();
    if tool == Tool::Units && !units::valid(e.text(), e.unit) {
        let _ =
            faraday_text_field::update(&mut e.field, FieldMsg::Fill(SecretText::of(&before)), cx);
    }
    let changed = e.text() != before;
    if matches!(last, Last::Escape) {
        state.left();
        return Effects::none().out(Out::Leave);
    }
    // A caret, a shift or a drawn line changes no text: the calculator runs once per change.
    if changed {
        refresh(state, cx);
    }
    Effects::none()
}

/// The words of `SecretKind` in the order `present` names them.
fn secret_index(kind: SecretKind) -> u8 {
    match kind {
        SecretKind::SeedWords => 0,
        SecretKind::SeedQr => 1,
        SecretKind::CompactSeedQr => 2,
        SecretKind::Codex32Secret => 3,
        SecretKind::Codex32Share => 4,
        SecretKind::Slip39Share => 5,
        SecretKind::BadChecksum => 6,
        SecretKind::Aezeed => 7,
        SecretKind::Wif => 8,
        SecretKind::Xprv => 9,
        SecretKind::UrSeed => 10,
        SecretKind::Nostr => 11,
        SecretKind::SpendKey => 12,
        SecretKind::Paperkey => 13,
        SecretKind::Totp => 14,
        SecretKind::Entries => 15,
        SecretKind::Wallet => 16,
    }
}

/// Costs what `check` costs. A code read on Convert an xpub's, Descriptor checksum's or
/// Miniscript's scanner: its text goes into the field; a secret is named and nothing goes in.
fn scanned(state: &mut State, text: &SecretText, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if !state.tool().takes_codes() {
        return Effects::none();
    }
    match check(cx.compute, text.as_str()) {
        TextCheck::Fine => {}
        TextCheck::TooLong => return Effects::none().note(Said::TooLong),
        TextCheck::Secret(k) | TextCheck::Inside(k) => {
            return Effects::none().note(Said::NotUsedHere(secret_index(k)));
        }
        TextCheck::Partial => return Effects::none().note(Said::NotUsedHere(17)),
        TextCheck::SeedHex => return Effects::none().note(Said::NotUsedHere(0)),
    }
    fill(state, text.as_str().trim(), cx)
}

fn press_of(state: &mut State, press: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match press {
        Press::Tool(t) => {
            state.choose(t);
            Effects::none()
        }
        Press::Field(p) => {
            if let Some(e) = state.entry_mut() {
                let _ = faraday_text_field::update(&mut e.field, FieldMsg::Press(p), cx);
            }
            Effects::none()
        }
        Press::Clear => {
            if let Some(e) = state.entry_mut() {
                let _ = faraday_text_field::update(&mut e.field, FieldMsg::Clear, cx);
            }
            refresh(state, cx);
            Effects::none()
        }
        Press::Read(r) => {
            if state.tool() == Tool::Hashes {
                state.set_read_as(r);
                refresh(state, cx);
            }
            Effects::none()
        }
        Press::Script(s) => {
            if state.tool() == Tool::Miniscript {
                state.set_script(s);
                refresh(state, cx);
            }
            Effects::none()
        }
        Press::Unit(i) => {
            if state.tool() == Tool::Units
                && let Some(e) = state.entry_mut()
            {
                e.unit = i.min(3);
                // Places the new unit does not have are dropped.
                let kept = units::cut(e.text(), e.unit).to_owned();
                if kept != e.text() {
                    let _ = faraday_text_field::update(
                        &mut e.field,
                        FieldMsg::Fill(SecretText::of(&kept)),
                        cx,
                    );
                }
            }
            Effects::none()
        }
        Press::AddAmount => {
            state.add_amount();
            Effects::none()
        }
        Press::Amount(i) => {
            state.show_amount(usize::from(i));
            Effects::none()
        }
        Press::RemoveAmount(i) => {
            state.remove_amount(usize::from(i));
            Effects::none()
        }
        // The Result card waits for something typed and is never Units'.
        Press::Card(card) => {
            if state.tool() != Tool::Units
                && state.card() != card
                && (card == Card::Input || !state.text().is_empty())
            {
                state.set_card(card);
            }
            Effects::none()
        }
        Press::Scan => {
            if state.tool().takes_codes() {
                Effects::none().out(Out::Scan(ScanFor::Text))
            } else {
                Effects::none()
            }
        }
        Press::File(id) => take_file(state, id, cx),
        Press::FileKey(n) => {
            let key = state
                .file_keys()
                .get(usize::from(n))
                .map(|k| bare_xpub(k).to_owned());
            match key {
                Some(key) if state.tool() == Tool::ConvertKey => fill(state, &key, cx),
                _ => Effects::none(),
            }
        }
        Press::Take(name, source) => take(state, cx, name, source),
    }
}

/// A held file is asked for; its bytes come back as `Msg::Taken` with this ask's ticket.
fn take_file(state: &mut State, id: FileId, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if !state.tool().takes_codes() {
        return Effects::none();
    }
    let Some(file) = cx.view.session.inbox().iter().find(|f| f.id == id) else {
        return Effects::none();
    };
    if !fits(file.kind, file.secret) {
        return Effects::none();
    }
    let is_key = file.kind == FileKind::Key;
    let ticket = state.asked.begin();
    Effects::none().change(
        TakeFile(id),
        (ticket, id, is_key),
        |(ticket, id, is_key), done| Msg::Taken(ticket, id, is_key, done),
    )
}

/// Costs a parse of the descriptor: the typed descriptor goes to Wallets as a descriptor with its
/// origins does.
fn take(state: &mut State, cx: &Ctx<'_>, name: Text, source: Text) -> Effects<Msg, Out> {
    if state.tool() != Tool::Descriptor || !state.outcome().is_some_and(|o| o.take) {
        return Effects::none();
    }
    let Some(policy) =
        faraday_bip::descriptor::checksum_facts(cx.compute, state.text()).and_then(|f| f.wallet)
    else {
        return Effects::none();
    };
    let ticket = state.asked.begin();
    let add = AddWallet {
        policy,
        name: Some(name),
        source: WalletSource::Named(source),
    };
    Effects::none().change(add, ticket, |ticket, done| {
        Msg::Added(ticket, done.map_err(Box::new))
    })
}
