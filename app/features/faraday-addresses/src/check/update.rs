//! Check an address's steps and its own messages: what is typed, pasted, scanned or read from a
//! file is checked on the Address card, and an answer opens the Result card.

use faraday_kernel::session::{AddRefusal, FileKind, TakeFile};
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Effects, Ending, FileId, FlowFx, FlowMsg, JobKind, Notice,
    Onward, Public, ScanFor, StepFlow, Steps, Ticket, View, WalletId,
};
use faraday_port::Failure;
use faraday_port::ask::Clipboard;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_text_field::{Last, Msg as FieldMsg};

use super::{Check, CheckOwn, CheckPress, CheckStep, Source};
use crate::accounts::unmade;
use crate::explore;
use crate::explore::state::{AccountOf, MakeWhy};
use crate::list::{Outcome, listed};
use crate::look::{self, LOOK, Look};
use crate::read::{address_read, pasted_secret};
use crate::ways::{self, Way};
use crate::{FIELD_MAX, FILE_MAX, Out, Said, Stepped, Why};

/// Why a message is refused before the flow sees it. None is: a control the card cannot use is not
/// drawn, and a press that arrives anyway does nothing.
#[derive(Public)]
pub enum CheckRefusal {}

type Fx = FlowFx<Check>;

fn own(m: CheckOwn) -> FlowMsg<CheckStep, CheckOwn> {
    FlowMsg::Own(m)
}

impl StepFlow for Check {
    type Step = CheckStep;
    type Own = CheckOwn;
    type Out = Out;
    type Refusal = CheckRefusal;
    type Answer = Source;
    const JOBS: &'static [JobKind] = &[LOOK];

    fn steps(&self) -> Steps<CheckStep> {
        Steps {
            list: vec![CheckStep::Address, CheckStep::Result],
            known: true,
        }
    }

    fn at(&self) -> CheckStep {
        self.step()
    }

    /// The Address names where its text came from, never the text, which may be a secret.
    /// Each step's section of the Guide.
    fn guide_part(&self, s: CheckStep) -> Option<&'static str> {
        Some(match s {
            CheckStep::Address => "check-address.field",
            CheckStep::Result => "check-address.result",
        })
    }

    fn answer(&self, s: CheckStep) -> Option<Source> {
        match s {
            CheckStep::Address if self.has_result() => self.source().map(Source::duplicate),
            CheckStep::Address | CheckStep::Result => None,
        }
    }

    fn back_stop(&self) -> Option<CheckStep> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        !self.field().is_empty() || self.has_result()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (Check, Fx) {
        (Check::new(), Effects::none())
    }

    /// The Address goes on once something is typed, checking it; the Result's Done ends the flow.
    fn onward(&self, _view: &View<'_>) -> Onward<CheckRefusal> {
        match self.step() {
            CheckStep::Address if self.field().is_empty() && !self.has_result() => Onward::Hidden,
            CheckStep::Address | CheckStep::Result => Onward::Ready,
        }
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<Fx, CheckRefusal> {
        match self.step() {
            CheckStep::Address => Ok(go_on(self, cx)),
            CheckStep::Result => Ok(Effects::none().out(Out::Leave(Ending::Finished))),
        }
    }

    /// Back from the Result is the Address, its text kept; Back from the Address leaves.
    fn back(&mut self) -> Back {
        match self.step() {
            CheckStep::Result => {
                self.set_step(CheckStep::Address);
                Back::Stepped
            }
            CheckStep::Address => Back::Leave,
        }
    }

    /// The Result opens only while the check has an answer.
    fn open(&mut self, s: CheckStep) -> bool {
        match s {
            CheckStep::Address => {
                self.set_step(CheckStep::Address);
                true
            }
            CheckStep::Result if self.has_result() => {
                self.drop_text_asks();
                self.set_step(CheckStep::Result);
                true
            }
            CheckStep::Result => false,
        }
    }

    fn own(&mut self, m: CheckOwn, cx: &Ctx<'_>) -> Fx {
        match m {
            CheckOwn::Press(press) => press_of(self, press, cx),
            CheckOwn::Field(m) => field(self, m, cx),
            CheckOwn::Pasted(text) => checked(self, cx, text.as_str(), Source::Typed),
            CheckOwn::Scanned(text) => {
                let fx = emptied(self);
                fx.and(checked(self, cx, text.as_str(), Source::Scanned))
            }
            CheckOwn::Clipboard(ticket, answer) => clipboard(self, cx, ticket, answer),
            CheckOwn::Taken(ticket, id, taken) => taken_file(self, cx, ticket, id, taken),
            CheckOwn::Looked(ticket, step) => looked(self, ticket, step),
            CheckOwn::Added(ticket, done) => added(self, ticket, done),
        }
    }

    /// A wallet that came or went ends a look begun in the others, and a key too makes the address
    /// one to check again; a page left keeps the text and what was checked until a lock (A13), and
    /// stops a look under way where it is.
    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> Fx {
        match n {
            Notice::Shared(Changed::Session(
                session::Changed::WalletCame(_) | session::Changed::WalletGone(_),
            )) => wallets_changed(self, cx),
            Notice::Shared(Changed::Session(
                session::Changed::KeyCame(_) | session::Changed::KeyGone(_),
            )) => {
                self.set_stale();
                Effects::none()
            }
            Notice::Left if self.let_go() => Effects::none().stop(LOOK),
            Notice::Left
            | Notice::Hide
            | Notice::Shared(_)
            | Notice::Facts(_)
            | Notice::LockStopped => Effects::none(),
        }
    }

    /// The person ended the check: the text, what was checked and everything asked for are gone.
    fn discard(&mut self) {
        let _ = self.empty();
    }

    fn refuses(&self, _m: &CheckOwn, _view: &View<'_>) -> Option<CheckRefusal> {
        None
    }

    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
}

/// Continue on the Address: the answer already worked out for this text opens, or the text is
/// checked and its answer opens. An address checked before a key or a wallet came or went is
/// checked again.
fn go_on(state: &mut Check, cx: &Ctx<'_>) -> Fx {
    if state.has_result() && !state.stale() {
        state.drop_text_asks();
        state.set_step(CheckStep::Result);
        return Effects::none();
    }
    let typed = SecretText::of(state.field().secret().as_str());
    let source = state.source().map_or(Source::Typed, Source::duplicate);
    checked(state, cx, typed.as_str(), source)
}

/// What was checked is forgotten: the look further under way is stopped and its answer dropped.
fn forgotten(state: &mut Check) -> Fx {
    if state.forget() {
        Effects::none().stop(LOOK)
    } else {
        Effects::none()
    }
}

/// The flow starts again, empty, on the Address: the look under way is stopped.
fn emptied(state: &mut Check) -> Fx {
    if state.empty() {
        Effects::none().stop(LOOK)
    } else {
        Effects::none()
    }
}

/// The look further under way stops where it is.
fn paused(state: &mut Check) -> Fx {
    if state.pause() {
        Effects::none().stop(LOOK)
    } else {
        Effects::none()
    }
}

fn fill(state: &mut Check, cx: &Ctx<'_>, text: &str) {
    let _ = faraday_text_field::update(state.field_mut(), FieldMsg::Fill(SecretText::of(text)), cx);
}

fn clear_field(state: &mut Check, cx: &Ctx<'_>) {
    let _ = faraday_text_field::update(state.field_mut(), FieldMsg::Clear, cx);
}

/// `t`, at most [`FIELD_MAX`] bytes, cut at a character.
fn cut(t: &str) -> &str {
    let mut end = t.len().min(FIELD_MAX);
    while !t.is_char_boundary(end) {
        end -= 1;
    }
    &t[..end]
}

/// A key or a press on the field. White space is no character of an address: it is refused.
/// Enter goes on as Continue does.
fn field(state: &mut Check, m: FieldMsg, cx: &Ctx<'_>) -> Fx {
    if state.step() == CheckStep::Result {
        // The Result draws no field: Escape goes back from a row's answer to the list, or leaves;
        // nothing else is typed.
        return match m {
            FieldMsg::Key(Key::Escape) if state.list().is_some_and(|l| l.shown.is_some()) => {
                back_to_list(state)
            }
            FieldMsg::Key(Key::Escape) => left_by_escape(state),
            _ => Effects::none(),
        };
    }
    if let FieldMsg::Key(Key::Char(c)) = &m
        && c.is_whitespace()
    {
        return Effects::none();
    }
    // Only a key is typed, Enter or Escape: a press on the box leaves the field's last key as it was.
    let keyed = matches!(m, FieldMsg::Key(_));
    let _ = faraday_text_field::update(state.field_mut(), m, cx);
    match state.field().last() {
        _ if !keyed => Effects::none(),
        Last::Typed => forgotten(state),
        Last::Enter if !state.field().is_empty() => go_on(state, cx),
        Last::Escape => left_by_escape(state),
        _ => Effects::none(),
    }
}

/// Escape leaves the flow as Back from its first card does: the text and what was checked go.
fn left_by_escape(state: &mut Check) -> Fx {
    emptied(state).out(Out::Leave(Ending::Left))
}

/// Back to the list: the row's look is paused where it is (what it went through is kept as looked,
/// and Look further on the reopened row goes on from there), and a chunk it had asked for is
/// dropped, so that no chunk reaches the row opened next.
fn back_to_list(state: &mut Check) -> Fx {
    if state.list().and_then(|l| l.shown).is_none() {
        return Effects::none();
    }
    let fx = paused(state);
    if let Some(l) = state.list_mut() {
        l.shown = None;
    }
    fx
}

/// Costs what the secret check and an address check cost. The text in the field or pasted,
/// checked: a secret is refused and the field emptied; an address or a `bitcoin:` link is
/// searched and its answer opens; anything else is named under the field.
fn checked(state: &mut Check, cx: &Ctx<'_>, text: &str, source: Source) -> Fx {
    let t = text.trim();
    let fx = forgotten(state);
    state.set_step(CheckStep::Address);
    if t.is_empty() {
        state.refuse(Why::PastedNothing);
        return fx;
    }
    if let Some(secret) = pasted_secret(cx.compute, t) {
        clear_field(state, cx);
        state.refuse(Why::Secret(secret));
        return fx;
    }
    // What was pasted is what the field shows, whatever the check says.
    if state.field().secret().as_str() != t {
        fill(state, cx, cut(t));
    }
    match address_read(t, cx.view.mode.network) {
        Some(Ok(addr)) => {
            fill(state, cx, &faraday_text::text!("{}", addr));
            search(state, cx, &addr);
        }
        Some(Err(why)) => state.refuse(Why::Unread(why)),
        None => state.refuse(Why::NotBitcoin),
    }
    opened(state, source);
    fx
}

/// An answer worked out opens the Result card, and the Address names where its text came from.
fn opened(state: &mut Check, source: Source) {
    if state.has_result() {
        state.set_source(source);
        state.set_step(CheckStep::Result);
    }
}

/// Costs an address derivation for each index of the first depth of each loaded wallet. `addr`
/// searched in the loaded wallets, the result kept.
fn search(state: &mut Check, cx: &Ctx<'_>, addr: &faraday_bip::bitcoin::Address) {
    let wallets = cx.view.session.wallets();
    let accounts = unmade(cx.compute, cx.view.session.keys(), wallets);
    if wallets.len() + accounts.len() == 0 {
        state.set_load_first();
        return;
    }
    let mut look = Look::new(
        faraday_text::text!("{}", addr),
        addr.script_pubkey().into_bytes(),
        wallets,
        &accounts,
    );
    if let Some((place, change, index)) = look.first_find(cx.compute, cx.view.mode.network, addr) {
        look.found_at(place, change, index);
    }
    state.set_look(look);
}

fn press_of(state: &mut Check, press: CheckPress, cx: &Ctx<'_>) -> Fx {
    match press {
        CheckPress::Files => Effects::none().out(Out::Files),
        CheckPress::Stick => Effects::none().out(Out::Stick),
        CheckPress::Scan => Effects::none().out(Out::Scan(ScanFor::Address)),
        CheckPress::Paste if cx.view.facts.abilities.clipboard => {
            state.drop_text_asks();
            let ticket = state.paste_ask().begin();
            Effects::none().ask(Clipboard, ticket, |t, a| own(CheckOwn::Clipboard(t, a)))
        }
        CheckPress::Paste => Effects::none(),
        CheckPress::File(id) => file(state, cx, id),
        CheckPress::Row(i) => {
            if let Some(l) = state.list_mut()
                && let Some(row) = l.rows.get(usize::from(i))
                && matches!(row.outcome, Outcome::Checked(_))
            {
                l.shown = Some(usize::from(i));
            }
            Effects::none()
        }
        CheckPress::Way(way) => way_over(state, cx, way),
        CheckPress::List => back_to_list(state),
        CheckPress::LookTo(i) => look_to(state, cx, i),
        CheckPress::Stop => paused(state),
        CheckPress::Another => emptied(state),
        CheckPress::Field(p) => field(state, FieldMsg::from(p), cx),
        CheckPress::Key(t) => field(state, FieldMsg::Key(t.key), cx),
    }
}

fn clipboard(
    state: &mut Check,
    cx: &Ctx<'_>,
    ticket: Ticket,
    answer: Result<SecretText, Failure>,
) -> Fx {
    if !state.paste_ask().take(ticket) {
        return Effects::none();
    }
    match answer {
        Ok(text) => checked(state, cx, text.as_str(), Source::Typed),
        Err(_) => {
            let fx = forgotten(state);
            state.set_step(CheckStep::Address);
            state.refuse(Why::PastedNothing);
            fx
        }
    }
}

/// A held file is chosen: a wallet is refused, any other is asked for.
fn file(state: &mut Check, cx: &Ctx<'_>, id: FileId) -> Fx {
    let Some(held) = cx.view.session.inbox().iter().find(|f| f.id == id) else {
        return Effects::none().note(Said::FileGone);
    };
    match held.kind {
        FileKind::Wallet => {
            let fx = forgotten(state);
            state.set_step(CheckStep::Address);
            state.refuse(Why::Descriptor);
            fx
        }
        FileKind::Text | FileKind::Other => {
            state.drop_text_asks();
            let ticket = state.file_ask().begin();
            Effects::none().change(TakeFile(id), (ticket, id), |(ticket, id), done| {
                own(CheckOwn::Taken(ticket, id, done))
            })
        }
        _ => Effects::none(),
    }
}

/// Costs what the secret check and an address check cost. A held file's bytes arrived: read for
/// its addresses. One is checked as typed, several are listed. An answer to another ask than the
/// last is dropped.
fn taken_file(
    state: &mut Check,
    cx: &Ctx<'_>,
    ticket: Ticket,
    id: FileId,
    taken: Result<Bytes, faraday_keys::Refusal>,
) -> Fx {
    if !state.file_ask().take(ticket) {
        return Effects::none();
    }
    let Ok(bytes) = taken else {
        return Effects::none().note(Said::FileGone);
    };
    let name = cx
        .view
        .session
        .inbox()
        .iter()
        .find(|f| f.id == id)
        .map_or_else(Text::new, |f| f.name.duplicate());
    let fx = forgotten(state);
    state.set_step(CheckStep::Address);
    let b = bytes.expose();
    let text = match std::str::from_utf8(b) {
        Ok(t) if !b.is_empty() && b.len() <= FILE_MAX && !t.trim().is_empty() => t,
        _ => {
            state.refuse(Why::NotText);
            return fx;
        }
    };
    if let Some(secret) = pasted_secret(cx.compute, text) {
        clear_field(state, cx);
        state.refuse(Why::Secret(secret));
        return fx;
    }
    let found = faraday_intake::address::in_text(text);
    match found.addresses.as_slice() {
        [] => {
            state.refuse(Why::NoneInFile);
            fx
        }
        [one] => fx.and(checked(state, cx, one, Source::File(name))),
        many => {
            let wallets = cx.view.session.wallets();
            let accounts = unmade(cx.compute, cx.view.session.keys(), wallets);
            if wallets.len() + accounts.len() == 0 {
                state.set_load_first();
                return fx;
            }
            let rows = listed(
                cx.compute,
                wallets,
                &accounts,
                cx.view.mode.network,
                many,
                found.total,
            );
            clear_field(state, cx);
            state.set_list(rows);
            opened(state, Source::File(name));
            fx
        }
    }
}

/// A look to the depth at `i` of the shown check starts, a chunk at a time.
fn look_to(state: &mut Check, cx: &Ctx<'_>, i: u8) -> Fx {
    let wallets = cx.view.session.wallets();
    let Some(look) = state.active_mut() else {
        return Effects::none();
    };
    let ended = look.sync(wallets);
    if ended || look.running() {
        return if ended {
            state.look_ask().forget();
            Effects::none().stop(LOOK)
        } else {
            Effects::none()
        };
    }
    let ticket = state.look_ask().begin();
    let job = state.active_mut().and_then(|look| look.begin(i, ticket));
    match job {
        Some(job) => Effects::none().job(job),
        None => {
            state.look_ask().forget();
            Effects::none()
        }
    }
}

/// A chunk of the look came back. A chunk of an earlier look, or one asked before a stop, a
/// Back or a lock, is dropped.
fn looked(state: &mut Check, ticket: Ticket, step: Stepped) -> Fx {
    if !state.look_ask().take(ticket) {
        return Effects::none();
    }
    let next = state.look_ask().begin();
    let job = state.active_mut().and_then(|look| look.stepped(step, next));
    match job {
        Some(job) => Effects::none().job(job),
        None => {
            state.look_ask().forget();
            Effects::none()
        }
    }
}

/// A way over from the find on show: its wallet is opened, or the wallet of its account is made.
/// A press for a way the find does not offer now (the wallet came or went) does nothing.
fn way_over(state: &mut Check, cx: &Ctx<'_>, way: Way) -> Fx {
    if way == Way::Sign {
        return match state.active_mut().and_then(|l| ways::sign(l, &cx.view)) {
            Some(at) => Effects::none().out(Out::SignMessage(at)),
            None => Effects::none(),
        };
    }
    let shown = state
        .active_mut()
        .and_then(|l| ways::to(l, cx.view.session.wallets()));
    match shown {
        Some(to) if to.way() == way => match to {
            ways::To::Open(id) => Effects::none().out(Out::OpenWallet(id)),
            ways::To::Make(policy) => {
                state.clear_refusal();
                // As Explore's Make: the key is still loaded and its own first address is the
                // wallet's.
                let keys = cx.view.session.keys();
                let of = policy.keys().first().and_then(|k| {
                    Some(AccountOf {
                        key: Some(k.fingerprint()?),
                        account: faraday_text::text!("{}", k.path()?),
                        script: look::Script::of(policy.script_type()),
                        network: keys.network(),
                        loaded: keys.position(k.fingerprint()?).is_some(),
                    })
                });
                let made = match of {
                    Some(of) => explore::make::prepare(cx, &of),
                    None => Err(MakeWhy::NotLoaded),
                };
                match made {
                    Ok(add) => {
                        let ticket = state.way_ask().begin();
                        Effects::none().change(add, ticket, |ticket, done| {
                            own(CheckOwn::Added(ticket, done.map_err(Box::new)))
                        })
                    }
                    Err(why) => {
                        state.set_make_why(why);
                        Effects::none()
                    }
                }
            }
        },
        _ => Effects::none(),
    }
}

/// The session answered the wallet of a find's account. An answer to another ask than the last is
/// dropped; a refusal is worded on the Result card.
fn added(state: &mut Check, ticket: Ticket, done: Result<WalletId, Box<AddRefusal>>) -> Fx {
    if !state.way_ask().take(ticket) {
        return Effects::none();
    }
    // The wallet is in the session: the find now offers to open it.
    if done.is_err() {
        state.refuse(Why::NotMade);
    }
    Effects::none()
}

/// A wallet came or went: a look that began in other wallets looks no further.
fn wallets_changed(state: &mut Check, cx: &Ctx<'_>) -> Fx {
    let wallets = cx.view.session.wallets();
    state.set_stale();
    let mut ended = false;
    if let Some(look) = state.look_mut() {
        ended |= look.sync(wallets);
    }
    if let Some(list) = state.list_mut() {
        for row in &mut list.rows {
            if let Outcome::Checked(look) = &mut row.outcome {
                ended |= look.sync(wallets);
            }
        }
    }
    if ended {
        state.look_ask().forget();
        Effects::none().stop(LOOK)
    } else {
        Effects::none()
    }
}
