use faraday_kernel::session::{AddRefusal, AddWallet, FileKind, TakeFile, WalletSource};
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Effects, Ending, FileId, FlowFx, JobKind, Notice, Onward,
    Public, ScanFor, StepFlow, Steps, Ticket, View,
};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_secrets::{SecretKind, TextCheck, check};
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_text_field::{Last, Msg as FieldMsg};

use crate::state::{Card, FILL_MAX, Source, TYPED_MAX, Tool};
use crate::work::work;
use crate::{Calculators, Msg, Out, Own, Press, units};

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

impl Calculators {
    /// The steps of the calculator open: Units is one card.
    fn order(&self) -> Vec<Card> {
        if self.tool() == Tool::Units {
            vec![Card::Input]
        } else {
            vec![Card::Input, Card::Result]
        }
    }

    /// Whether the Result can be shown: something typed, on a calculator that has one.
    fn has_result(&self) -> bool {
        self.tool() != Tool::Units && !self.text().is_empty()
    }
}

impl StepFlow for Calculators {
    type Step = Card;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Source;
    const JOBS: &'static [JobKind] = &[];

    fn steps(&self) -> Steps<Card> {
        Steps {
            list: self.order(),
            known: true,
        }
    }

    fn at(&self) -> Card {
        self.card()
    }

    /// The Input names where its text came from, never the text, which may be a secret.
    fn answer(&self, s: Card) -> Option<Source> {
        match s {
            Card::Input if self.has_result() => self.source().map(Source::duplicate),
            Card::Input | Card::Result => None,
        }
    }

    fn back_stop(&self) -> Option<Card> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        self.entries().iter().any(|e| !e.text().is_empty())
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (Calculators, FlowFx<Calculators>) {
        (Calculators::new(), FlowFx::<Calculators>::none())
    }

    /// The Input goes on to the Result once something is typed; the Result's Done ends the
    /// calculator. Units' one card goes on by its own presses.
    fn onward(&self, _view: &View<'_>) -> Onward<Refusal> {
        match self.card() {
            Card::Input if !self.has_result() => Onward::Hidden,
            Card::Input | Card::Result => Onward::Ready,
        }
    }

    fn forward(&mut self, _cx: &Ctx<'_>) -> Result<FlowFx<Calculators>, Refusal> {
        match self.card() {
            Card::Input if self.has_result() => self.set_card(Card::Result),
            Card::Input => {}
            Card::Result => {
                return Ok(FlowFx::<Calculators>::none().out(Out::Leave(Ending::Finished)));
            }
        }
        Ok(FlowFx::<Calculators>::none())
    }

    fn back(&mut self) -> Back {
        match self.card() {
            Card::Result => {
                self.set_card(Card::Input);
                Back::Stepped
            }
            Card::Input => Back::Leave,
        }
    }

    /// The Result opens only once something is typed, and never on Units.
    fn open(&mut self, s: Card) -> bool {
        match s {
            Card::Input => {
                self.set_card(Card::Input);
                true
            }
            Card::Result => {
                self.has_result() && {
                    self.set_card(Card::Result);
                    true
                }
            }
        }
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<Calculators> {
        self.ensure();
        match m {
            Own::Open(t) => {
                self.choose(t);
                Effects::none()
            }
            Own::Press(press) => press_of(self, press, cx),
            Own::Field(m) => field(self, m, cx),
            Own::Scanned(text) => scanned(self, &text, cx),
            Own::Taken(ticket, id, is_key, done) => taken(self, (ticket, id, is_key), done, cx),
            Own::Added(ticket, done) => {
                if !self.asked.take(ticket) {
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

    fn notice(&mut self, notice: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<Calculators> {
        match notice {
            // A key loaded or dropped, or another network: what a policy or a key reads as
            // changes.
            Notice::Shared(Changed::Session(
                session::Changed::KeyCame(_)
                | session::Changed::KeyGone(_)
                | session::Changed::Network(_),
            )) => refresh(self, cx),
            // The runner calls `left` after a page left.
            Notice::Left
            | Notice::Hide
            | Notice::Shared(_)
            | Notice::Facts(_)
            | Notice::LockStopped => {}
        }
        Effects::none()
    }

    /// Everything typed and what it worked out goes: a result is the typed text's, which may be
    /// a mistyped secret, so none is kept for a calculator left before its end.
    fn left(&mut self) {
        Calculators::left(self);
    }

    fn refuses(&self, _m: &Own, _view: &View<'_>) -> Option<Refusal> {
        None
    }

    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
}

/// The session's answer to the file asked for: its text goes into the field, or a key file of
/// several gives a row for each key.
fn taken(
    state: &mut Calculators,
    (ticket, id, is_key): (Ticket, FileId, bool),
    done: Result<Bytes, KeysRefusal>,
    cx: &Ctx<'_>,
) -> FlowFx<Calculators> {
    // An answer to an ask that a Back, a lock, another calculator or a newer ask has since made
    // stale is dropped.
    if !state.asked.take(ticket) || !state.tool().takes_codes() {
        return Effects::none();
    }
    let Ok(bytes) = done else {
        return Effects::none().note(Said::NoSuchFile);
    };
    let name = cx
        .view
        .session
        .inbox()
        .iter()
        .find(|f| f.id == id)
        .map_or_else(Text::default, |f| f.name.duplicate());
    let from = Source::File(name);
    let text = faraday_text::Text::from_utf8_lossy(bytes.expose());
    if state.tool() == Tool::ConvertKey {
        let keys = if is_key {
            faraday_secrets::read_keys(&text)
        } else {
            Vec::new()
        };
        let several = keys.len() > 1;
        let one = (keys.len() == 1).then(|| bare_xpub(&keys[0]).to_owned()); // public text: an xpub
        state.set_file_keys(if several { keys } else { Vec::new() });
        if several {
            // A key pressed among them came from this file.
            state.set_source(Some(from));
            return Effects::none();
        }
        if let Some(key) = one {
            return fill(state, &key, from, cx);
        }
    }
    fill(state, text.trim(), from, cx)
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
fn refresh(state: &mut Calculators, cx: &Ctx<'_>) {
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
fn fill(state: &mut Calculators, text: &str, from: Source, cx: &Ctx<'_>) -> FlowFx<Calculators> {
    if text.chars().count() > FILL_MAX {
        return Effects::none().note(Said::TooLong);
    }
    if let Some(e) = state.entry_mut() {
        let _ = faraday_text_field::update(&mut e.field, FieldMsg::Fill(SecretText::of(text)), cx);
    }
    state.set_source((!text.is_empty()).then_some(from));
    refresh(state, cx);
    Effects::none()
}

/// A key, a pointer press or the lines the last frame drew, for the field. Typing is bounded as
/// `main`'s key handler was: a thousand characters, and in Units only digits and one point. Escape
/// clears and leaves. The Result has no field: Escape leaves from it, and nothing else is typed.
fn field(state: &mut Calculators, m: FieldMsg, cx: &Ctx<'_>) -> FlowFx<Calculators> {
    let tool = state.tool();
    if state.card() == Card::Result {
        if matches!(m, FieldMsg::Key(Key::Escape)) {
            state.left();
            return Effects::none().out(Out::Leave(Ending::Left));
        }
        return Effects::none();
    }
    let Some(e) = state.entry_mut() else {
        return Effects::none();
    };
    if matches!(m, FieldMsg::Key(Key::Char(_))) && e.field.chars() >= TYPED_MAX {
        return Effects::none();
    }
    // An amount is a number: what the key made of it is checked whole, and put back if it is not
    // one. An amount is no secret.
    let before = faraday_text::Text::of(e.text());
    let _ = faraday_text_field::update(&mut e.field, m, cx);
    let last = e.field.last();
    if tool == Tool::Units && !units::valid(e.text(), e.unit) {
        let _ =
            faraday_text_field::update(&mut e.field, FieldMsg::Fill(SecretText::of(&before)), cx);
    }
    let changed = before != e.text();
    if matches!(last, Last::Escape) {
        state.left();
        return Effects::none().out(Out::Leave(Ending::Left));
    }
    // A caret, a shift or a drawn line changes no text: the calculator runs once per change.
    if changed {
        let typed = !state.text().is_empty();
        state.set_source(typed.then_some(Source::Typed));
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
fn scanned(state: &mut Calculators, text: &SecretText, cx: &Ctx<'_>) -> FlowFx<Calculators> {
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
    fill(state, text.as_str().trim(), Source::Scanned, cx)
}

fn press_of(state: &mut Calculators, press: Press, cx: &Ctx<'_>) -> FlowFx<Calculators> {
    match press {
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
            state.set_source(None);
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
                let kept = faraday_text::Text::of(units::cut(e.text(), e.unit));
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
        Press::Scan => {
            if state.tool().takes_codes() {
                Effects::none().out(Out::Scan(ScanFor::ToolText))
            } else {
                Effects::none()
            }
        }
        Press::File(id) => take_file(state, id, cx),
        Press::FileKey(n) => {
            let key = state
                .file_keys()
                .get(usize::from(n))
                .map(|k| bare_xpub(k).to_owned()); // public text: an xpub and a fingerprint
            match key {
                Some(key) if state.tool() == Tool::ConvertKey => {
                    let from = state.source().map_or(Source::Typed, Source::duplicate);
                    fill(state, &key, from, cx)
                }
                _ => Effects::none(),
            }
        }
        Press::Take(name, source) => take(state, cx, name, source),
    }
}

/// A held file is asked for; its bytes come back as `Msg::Taken` with this ask's ticket.
fn take_file(state: &mut Calculators, id: FileId, cx: &Ctx<'_>) -> FlowFx<Calculators> {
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
        |(ticket, id, is_key), done| Msg::Own(Own::Taken(ticket, id, is_key, done)),
    )
}

/// Costs a parse of the descriptor: the typed descriptor goes to Wallets as a descriptor with its
/// origins does.
fn take(state: &mut Calculators, cx: &Ctx<'_>, name: Text, source: Text) -> FlowFx<Calculators> {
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
        Msg::Own(Own::Added(ticket, done.map_err(Box::new)))
    })
}
