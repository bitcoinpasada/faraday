use faraday_kernel::session::{AddRefusal, FileKind, TakeFile};
use faraday_kernel::shared::{Changed, session};
use faraday_kernel::{
    Carried, Ctx, Effects, Feature, FileId, Notice, Public, ScanFor, Ticket, View, WalletId,
};
use faraday_port::Failure;
use faraday_port::ask::Clipboard;
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_text_field::{Last, Msg as FieldMsg};

use crate::accounts::unmade;
use crate::explore;
use crate::explore::state::{AccountOf, MakeWhy};
use crate::list::{Outcome, listed};
use crate::look::{self, LOOK, Look};
use crate::read::{address_read, pasted_secret};
use crate::ways::{self, Way};
use crate::{Addresses, FIELD_MAX, FILE_MAX, Msg, Out, Press, State, Stepped, Why};

/// Why a message is refused before `update` sees it. None is: a control the page cannot use is
/// not drawn, and a press that arrives anyway does nothing.
#[derive(Public)]
pub enum Refusal {}

/// What a note tells the person.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Said {
    /// The file is no longer held.
    FileGone,
}

type Fx = Effects<Msg, Out>;

impl Feature for Addresses {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Fx) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Fx {
        match msg {
            Msg::Press(press) => press_of(state, press, cx),
            Msg::Field(m) => field(state, m, cx),
            Msg::Pasted(text) => checked(state, cx, text.as_str()),
            Msg::Scanned(text) => {
                let fx = left(state);
                fx.and(checked(state, cx, text.as_str()))
            }
            Msg::Clipboard(ticket, answer) => clipboard(state, cx, ticket, answer),
            Msg::Taken(ticket, _, taken) => taken_file(state, cx, ticket, taken),
            Msg::Looked(ticket, step) => looked(state, ticket, step),
            Msg::Added(ticket, done) => added(state, ticket, done),
            Msg::PathField(m) => explore::update::path_field(state, m, cx),
            Msg::QueryField(m) => explore::update::query_field(state, m, cx),
            Msg::ExploreClipboard(ticket, answer) => {
                explore::update::clipboard(state, cx, ticket, answer)
            }
            Msg::Found(ticket, step) => explore::update::found(state, cx, ticket, step),
            Msg::Made(ticket, done) => explore::update::made(state, cx, ticket, done),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Fx {
        match notice {
            Notice::Left => left(state),
            Notice::Shared(Changed::Session(
                session::Changed::WalletCame(_) | session::Changed::WalletGone(_),
            )) => wallets_changed(state, cx),
            Notice::Hide => {
                state.explore_mut().shown_mut().clear();
                Effects::none()
            }
            Notice::Shared(_) | Notice::Facts(_) | Notice::LockStopped => Effects::none(),
        }
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        None
    }
}

/// What was checked is forgotten: the look further under way is stopped and its answer dropped.
fn forgotten(state: &mut State) -> Fx {
    if state.forget() {
        Effects::none().stop(LOOK)
    } else {
        Effects::none()
    }
}

/// The page left or opens again: the text and everything asked for are gone.
fn left(state: &mut State) -> Fx {
    let (look, find) = state.left();
    let mut fx = Effects::none();
    if look {
        fx = fx.stop(LOOK);
    }
    if find {
        fx = fx.stop(explore::find::FIND);
    }
    fx
}

/// The look on show: a listed row's answer when one is open, the check's own otherwise.
fn active(state: &mut State) -> Option<&mut Look> {
    let shown = state.list().and_then(|l| l.shown);
    match shown {
        Some(i) => {
            let row = state.list_mut()?.rows.get_mut(i)?;
            match &mut row.outcome {
                Outcome::Checked(look) => Some(&mut **look),
                Outcome::Unread(_) => None,
            }
        }
        None => state.look_mut(),
    }
}

fn fill(state: &mut State, cx: &Ctx<'_>, text: &str) {
    let _ = faraday_text_field::update(state.field_mut(), FieldMsg::Fill(SecretText::of(text)), cx);
}

fn clear_field(state: &mut State, cx: &Ctx<'_>) {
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
fn field(state: &mut State, m: FieldMsg, cx: &Ctx<'_>) -> Fx {
    if let FieldMsg::Key(Key::Char(c)) = &m
        && c.is_whitespace()
    {
        return Effects::none();
    }
    let _ = faraday_text_field::update(state.field_mut(), m, cx);
    match state.field().last() {
        Last::Typed => forgotten(state),
        Last::Enter if !state.field().is_empty() => {
            let typed = SecretText::of(state.field().secret().as_str());
            checked(state, cx, typed.as_str())
        }
        Last::Escape => back_to_list(state),
        _ => Effects::none(),
    }
}

/// Back to the list: the row's look is paused where it is (what it went through is kept as looked,
/// and Look further on the reopened row goes on from there), and a chunk it had asked for is
/// dropped, so that no chunk reaches the row opened next.
fn back_to_list(state: &mut State) -> Fx {
    if state.list().and_then(|l| l.shown).is_none() {
        return Effects::none();
    }
    let mut fx = Effects::none();
    if let Some(look) = active(state)
        && look.running()
    {
        look.stop();
        fx = fx.stop(LOOK);
    }
    state.look_ask().forget();
    if let Some(l) = state.list_mut() {
        l.shown = None;
    }
    fx
}

/// Costs what the secret check and an address check cost. The text in the field or pasted,
/// checked: a secret is refused and the field emptied; an address or a `bitcoin:` link is
/// searched; anything else is named.
fn checked(state: &mut State, cx: &Ctx<'_>, text: &str) -> Fx {
    let t = text.trim();
    let fx = forgotten(state);
    if t.is_empty() {
        state.refuse(Why::PastedNothing);
        return fx;
    }
    // The whole text and the address cut from a link are each checked: the shared check does not
    // split a link's address from its query.
    let cut_address = faraday_codec::bip21::parse(t).map_or(t, |u| u.address);
    if let Some(secret) =
        pasted_secret(cx.compute, t).or_else(|| pasted_secret(cx.compute, cut_address))
    {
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
            fill(state, cx, &addr.to_string());
            search(state, cx, &addr);
        }
        Some(Err(why)) => state.refuse(Why::Unread(why)),
        None => state.refuse(Why::NotBitcoin),
    }
    fx
}

/// Costs an address derivation for each index of the first depth of each loaded wallet. `addr`
/// searched in the loaded wallets, the result kept.
fn search(state: &mut State, cx: &Ctx<'_>, addr: &faraday_bip::bitcoin::Address) {
    let wallets = cx.view.session.wallets();
    let accounts = unmade(cx.compute, cx.view.session.keys(), wallets);
    if wallets.len() + accounts.len() == 0 {
        state.set_load_first();
        return;
    }
    let mut look = Look::new(
        Text::of(&addr.to_string()),
        addr.script_pubkey().into_bytes(),
        wallets,
        &accounts,
    );
    if let Some((place, change, index)) = look.first_find(cx.compute, cx.view.mode.network, addr) {
        look.found_at(place, change, index);
    }
    state.set_look(look);
}

fn press_of(state: &mut State, press: Press, cx: &Ctx<'_>) -> Fx {
    match press {
        Press::Scan => Effects::none().out(Out::Scan(ScanFor::Address)),
        Press::Paste if cx.view.facts.abilities.clipboard => {
            let ticket = state.paste_ask().begin();
            Effects::none().ask(Clipboard, ticket, Msg::Clipboard)
        }
        Press::Paste => Effects::none(),
        Press::File(id) => file(state, cx, id),
        Press::Row(i) => {
            if let Some(l) = state.list_mut()
                && let Some(row) = l.rows.get(usize::from(i))
                && matches!(row.outcome, Outcome::Checked(_))
            {
                l.shown = Some(usize::from(i));
            }
            Effects::none()
        }
        Press::Way(way) => way_over(state, cx, way),
        Press::Back => back_to_list(state),
        Press::LookTo(i) => look_to(state, cx, i),
        Press::Stop => {
            if let Some(look) = active(state) {
                look.stop();
            }
            state.look_ask().forget();
            Effects::none().stop(LOOK)
        }
        Press::Another => left(state),
        Press::Field(p) => field(state, FieldMsg::from(p), cx),
        Press::Explore(p) => explore::update::press(state, p, cx),
    }
}

fn clipboard(
    state: &mut State,
    cx: &Ctx<'_>,
    ticket: Ticket,
    answer: Result<SecretText, Failure>,
) -> Fx {
    if !state.paste_ask().take(ticket) {
        return Effects::none();
    }
    match answer {
        Ok(text) => checked(state, cx, text.as_str()),
        Err(_) => {
            let fx = forgotten(state);
            state.refuse(Why::PastedNothing);
            fx
        }
    }
}

/// A held file is chosen: a wallet is refused, any other is asked for.
fn file(state: &mut State, cx: &Ctx<'_>, id: FileId) -> Fx {
    let Some(held) = cx.view.session.inbox().iter().find(|f| f.id == id) else {
        return Effects::none().note(Said::FileGone);
    };
    match held.kind {
        FileKind::Wallet => {
            let fx = forgotten(state);
            state.refuse(Why::Descriptor);
            fx
        }
        FileKind::Text | FileKind::Other => {
            let ticket = state.file_ask().begin();
            Effects::none().change(TakeFile(id), (ticket, id), |(ticket, id), done| {
                Msg::Taken(ticket, id, done)
            })
        }
        _ => Effects::none(),
    }
}

/// Costs what the secret check and an address check cost. A held file's bytes arrived: read for
/// its addresses. One is checked as typed, several are listed. An answer to another ask than the
/// last is dropped.
fn taken_file(
    state: &mut State,
    cx: &Ctx<'_>,
    ticket: Ticket,
    taken: Result<Bytes, faraday_keys::Refusal>,
) -> Fx {
    if !state.file_ask().take(ticket) {
        return Effects::none();
    }
    let Ok(bytes) = taken else {
        return Effects::none().note(Said::FileGone);
    };
    let fx = forgotten(state);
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
    let found = faraday_codec::address_text::find(text);
    match found.addresses.as_slice() {
        [] => {
            state.refuse(Why::NoneInFile);
            fx
        }
        [one] => fx.and(checked(state, cx, one)),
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
            fx
        }
    }
}

/// A look to the depth at `i` of the shown check starts, a chunk at a time.
fn look_to(state: &mut State, cx: &Ctx<'_>, i: u8) -> Fx {
    let wallets = cx.view.session.wallets();
    let Some(look) = active(state) else {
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
    let job = active(state).and_then(|look| look.begin(i, ticket));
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
fn looked(state: &mut State, ticket: Ticket, step: Stepped) -> Fx {
    if !state.look_ask().take(ticket) {
        return Effects::none();
    }
    let next = state.look_ask().begin();
    let job = active(state).and_then(|look| look.stepped(step, next));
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
fn way_over(state: &mut State, cx: &Ctx<'_>, way: Way) -> Fx {
    let shown = active(state).and_then(|l| ways::to(l, cx.view.session.wallets()));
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
                        account: Text::of(&k.path()?.to_string()),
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
                            Msg::Added(ticket, done.map_err(Box::new))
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
/// dropped; a refusal is worded under the field.
fn added(state: &mut State, ticket: Ticket, done: Result<WalletId, Box<AddRefusal>>) -> Fx {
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
fn wallets_changed(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let wallets = cx.view.session.wallets();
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
