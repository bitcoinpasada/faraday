//! Explore's presses, its fields and the answers it waits for (`main`'s `explore/mod.rs`,
//! `addresses.rs`, `shown.rs` and `make.rs`). Every message that can change what a path gives
//! settles after it: the eyes are pruned, a search of another account is dropped, and the reading
//! and the page of the list are worked out again where their inputs moved.

use faraday_bip::bitcoin::CompressedPublicKey;
use faraday_bip::bitcoin::bip32::{ChildNumber, DerivationPath};
use faraday_bip::keys::{Fingerprint, ScriptType};
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::AddRefusal;
use faraday_kernel::{CodeOf, Ctx, Effects, Ticket, View, WalletId};
use faraday_keys::{Held, Reveal};
use faraday_port::Failure;
use faraday_port::ask::Clipboard;
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_text_field::{Last, Msg as FieldMsg};

use super::find::{FIND, QUERY_MAX, Search, Step, page};
use super::make::{address_of, existing, offered, prepare};
use super::shown::{Eye, address_path, xprv_path};
use super::state::{AccountOf, Explore, ListOf, Made, MakeWhy, ReadOf, Reading, preset, script_of};
use super::{ExplorePress, PRESETS, Tab};
use crate::path::{DEPTHS, account_of as account_of_path, path_takes, stepped};
use crate::read::pasted_secret;
use crate::{Msg, Out, Script, State, Why};

type Fx = Effects<Msg, Out>;

fn coin(cx: &Ctx<'_>) -> u32 {
    cx.view.session.keys().network().coin_type()
}

fn net(cx: &Ctx<'_>) -> faraday_bip::keys::Network {
    cx.view.session.keys().network()
}

/// The account the explored path is in, of the key explored, with what it is of.
pub(crate) fn account_of(e: &Explore, view: &View<'_>) -> Option<AccountOf> {
    let keys = view.session.keys();
    let path = e.path(keys.network().coin_type()).ok()?;
    let account = account_of_path(&path)?;
    let key = e.key_of(keys);
    Some(AccountOf {
        key,
        account: faraday_text::text!("{}", account),
        script: Script::of(script_of(&path, e.script())),
        network: keys.network(),
        loaded: key.is_some_and(|fp| keys.position(fp).is_some()),
    })
}

/// Costs a public key derivation. The account's addresses as a single-key wallet over its
/// extended public key.
pub(crate) fn account_policy(cx: &Ctx<'_>, of: &AccountOf) -> Option<WalletPolicy> {
    let keys = cx.view.session.keys();
    let place = keys.position(of.key?)?;
    let account: DerivationPath = of.account.as_str().parse().ok()?;
    let xpub = keys.xpub_at(cx.compute, place, &account)?;
    WalletPolicy::from_xpub(xpub, of.script.kind()).ok()
}

/// The wallet is opened when it is still loaded.
fn open(cx: &Ctx<'_>, id: Option<WalletId>) -> Fx {
    match id.filter(|id| cx.view.session.wallets().iter().any(|w| w.id == *id)) {
        Some(id) => Effects::none().out(Out::OpenWallet(id)),
        None => Effects::none(),
    }
}

/// What the reading at the chosen key, path and script is keyed by.
pub(crate) fn read_of(state: &State, view: &View<'_>, coin: u32) -> ReadOf {
    let e = state.explore();
    let keys = view.session.keys();
    let key = e.key_of(keys);
    ReadOf {
        key,
        path: Text::of(&e.path_text(coin)),
        script: e.script(),
        network: keys.network(),
        loaded: key.is_some_and(|fp| keys.position(fp).is_some()),
    }
}

/// The value at the path that a code row shows, as the page prints it, read as the page reads it.
fn code_text(state: &State, view: &View<'_>, coin: u32, of: CodeOf) -> Option<Text> {
    let r = state
        .explore()
        .reading()
        .get(&read_of(state, view, coin))?
        .as_ref()?;
    Some(
        match of {
            CodeOf::Address => &r.address,
            CodeOf::PublicKey => &r.public_key,
            CodeOf::ExtendedKey => &r.xpub,
            // Explore offers no wallet's descriptor, no node id and no signed message.
            CodeOf::Descriptor(_)
            | CodeOf::NodeId(_)
            | CodeOf::SilentAddress(_)
            | CodeOf::SilentRecord(_)
            | CodeOf::SilentDns(_)
            | CodeOf::Transaction
            | CodeOf::FinishedTransaction
            | CodeOf::SignedPsbt
            | CodeOf::NextPsbt
            | CodeOf::Message
            | CodeOf::SentText => return None,
        }
        .clone(),
    )
}

/// A press on Explore.
pub(crate) fn press(state: &mut State, p: ExplorePress, cx: &Ctx<'_>) -> Fx {
    let fx = apply(state, p, cx);
    fx.and(settle(state, cx))
}

fn apply(state: &mut State, p: ExplorePress, cx: &Ctx<'_>) -> Fx {
    let keys = cx.view.session.keys();
    let c = coin(cx);
    let e = state.explore_mut();
    // A refusal is said until the next press, and an eye's ask is of the page as it was pressed on.
    e.set_make_error(None);
    if !matches!(p, ExplorePress::Eye(_)) {
        e.reveal_mut().forget();
    }
    match p {
        ExplorePress::Key(i) => {
            if let Some(k) = keys.info(usize::from(i)) {
                e.choose(k.fingerprint);
            }
        }
        ExplorePress::Row(faraday_present::SessionPress::Key(id)) => {
            if let Some(k) = cx.view.session.key(id) {
                e.choose(k.fingerprint);
            }
        }
        // The pane lists keys only: no other row of the session's is in it.
        ExplorePress::Row(_) => {}
        ExplorePress::Preset(i) => {
            if usize::from(i) < PRESETS.len() {
                put_path(e, &preset(usize::from(i), c), cx);
            }
        }
        ExplorePress::Script(i) => {
            if let Some(&s) = ScriptType::ALL.get(usize::from(i)) {
                e.set_script(Script::of(s));
            }
        }
        ExplorePress::Index(d) => index(e, i32::from(d), cx),
        ExplorePress::Page(t) => e.set_tab(t),
        ExplorePress::Chain(change) => e.set_change(change),
        ExplorePress::Step(d) => {
            let from = stepped(e.from(), i32::from(d));
            e.set_from(from);
        }
        ExplorePress::Depth(i) => {
            if usize::from(i) < DEPTHS.len() {
                e.set_depth(i);
                return drop_search(state);
            }
        }
        ExplorePress::Search => return search(state, cx),
        ExplorePress::Paste => {
            if cx.view.facts.abilities.clipboard {
                let ticket = e.paste_ask().begin();
                return Effects::none().ask(Clipboard, ticket, Msg::ExploreClipboard);
            }
        }
        ExplorePress::Eye(eye) => return eye_pressed(state, cx, eye),
        ExplorePress::Make => return make(state, cx),
        ExplorePress::OpenWallet => {
            let at = account_of(e, &cx.view).and_then(|o| existing(&cx.view, &o));
            return open(cx, at);
        }
        ExplorePress::OpenMade => {
            let made = e.made().map(|m| m.id);
            return open(cx, made);
        }
        ExplorePress::MadeDone => {
            e.set_made(None);
        }
        ExplorePress::PathBox(p) => return path_field(state, FieldMsg::from(p), cx),
        ExplorePress::QueryBox(p) => return query_field(state, FieldMsg::from(p), cx),
        ExplorePress::PathKey(t) => return path_field(state, FieldMsg::Key(t.key), cx),
        ExplorePress::QueryKey(t) => return query_field(state, FieldMsg::Key(t.key), cx),
        // The value as the page prints it, read now; none is shown while the path reads nothing.
        ExplorePress::Code(of) => {
            return match code_text(state, &cx.view, c, of) {
                Some(text) => Effects::none().out(Out::Code(of, text)),
                None => Effects::none(),
            };
        }
    }
    Effects::none()
}

fn fill(f: &mut faraday_text_field::State, text: &str, cx: &Ctx<'_>) {
    let _ = faraday_text_field::update(f, FieldMsg::Fill(SecretText::of(text)), cx);
}

/// The path field holds `text`, as chosen or stepped to.
fn put_path(e: &mut Explore, text: &str, cx: &Ctx<'_>) {
    fill(e.path_field_mut(), text, cx);
    e.set_edited();
}

/// The path's last level up or down, kept as it was typed (hardened or not), clamped to 0..2^31-1.
fn index(e: &mut Explore, d: i32, cx: &Ctx<'_>) {
    let Ok(path) = e.path(coin(cx)) else {
        return;
    };
    let mut levels: Vec<ChildNumber> = path.into_iter().copied().collect();
    let Some(last) = levels.last_mut() else {
        return;
    };
    let (i, hard) = match *last {
        ChildNumber::Normal { index } => (index, false),
        ChildNumber::Hardened { index } => (index, true),
    };
    let n = (i64::from(i) + i64::from(d)).clamp(0, (1 << 31) - 1) as u32;
    *last = if hard {
        ChildNumber::from_hardened_idx(n).unwrap_or(*last)
    } else {
        ChildNumber::from_normal_idx(n).unwrap_or(*last)
    };
    let text = faraday_text::Text::replaced(
        &faraday_text::text!("{}", DerivationPath::from(levels)),
        "'",
        "h",
    );
    put_path(e, &text, cx);
}

/// A message for the path's box: the characters a path has are taken, the rest are not.
pub(crate) fn path_field(state: &mut State, m: FieldMsg, cx: &Ctx<'_>) -> Fx {
    let c = coin(cx);
    let e = state.explore_mut();
    if let FieldMsg::Key(Key::Char(ch)) = &m
        && !path_takes(*ch, e.path_field().chars())
    {
        return Effects::none();
    }
    if !e.edited() {
        // The first preset stands in the field until it is touched.
        let first = preset(0, c);
        fill(e.path_field_mut(), &first, cx);
        e.set_edited();
    }
    let keyed = matches!(m, FieldMsg::Key(_));
    let _ = faraday_text_field::update(e.path_field_mut(), m, cx);
    if keyed && e.path_field().last() == Last::Typed {
        e.set_make_error(None);
        e.reveal_mut().forget();
    }
    settle(state, cx)
}

/// A message for the search's box: ASCII letters and digits, at most [`QUERY_MAX`].
pub(crate) fn query_field(state: &mut State, m: FieldMsg, cx: &Ctx<'_>) -> Fx {
    if let FieldMsg::Key(Key::Char(ch)) = &m
        && !ch.is_ascii_alphanumeric()
    {
        return Effects::none();
    }
    // Only a key is typed, Enter or Escape: a press on the box leaves the field's last key as it was.
    let keyed = matches!(m, FieldMsg::Key(_));
    let e = state.explore_mut();
    let _ = faraday_text_field::update(e.query_field_mut(), m, cx);
    match e.query_field().last() {
        _ if !keyed => Effects::none(),
        Last::Typed => {
            e.set_note(None);
            // The clipboard's late answer does not replace what was typed since.
            e.paste_ask().forget();
            drop_search(state)
        }
        Last::Enter => search(state, cx),
        Last::Escape => {
            e.set_tab(Tab::Path);
            settle(state, cx)
        }
        _ => Effects::none(),
    }
}

/// The search is gone and its job stopped.
fn drop_search(state: &mut State) -> Fx {
    let e = state.explore_mut();
    let live = e.find_ask().live();
    e.find_ask().forget();
    e.set_search(None);
    if live {
        Effects::none().stop(FIND)
    } else {
        Effects::none()
    }
}

/// Costs a public key derivation and the first chunk of addresses. A search of the account for the
/// text in the box; pressed while it runs, it stops where it is.
fn search(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let n = net(cx);
    let e = state.explore_mut();
    e.paste_ask().forget();
    if let Some(s) = e.search_mut()
        && s.running()
    {
        s.stop();
        e.find_ask().forget();
        return Effects::none().stop(FIND);
    }
    let query = faraday_text::Text::of(e.query_field().secret().as_str());
    let Some(of) = account_of(e, &cx.view).filter(|o| o.loaded) else {
        return Effects::none();
    };
    if query.is_empty() {
        return Effects::none();
    }
    let Some(policy) = account_policy(cx, &of) else {
        return Effects::none();
    };
    e.set_note(None);
    let depth = DEPTHS
        .get(usize::from(e.depth()))
        .copied()
        .unwrap_or(DEPTHS[0]);
    let s = Search::new(of, policy, &query, depth);
    let ticket = e.find_ask().begin();
    let job = s.chunk(n, ticket);
    e.set_search(Some(s));
    match job {
        Some(job) => Effects::none().job(job),
        None => Effects::none(),
    }
}

/// A chunk of the search came back. One asked before a stop, a depth change, a typed letter, a
/// Back or a lock is dropped.
pub(crate) fn found(state: &mut State, cx: &Ctx<'_>, ticket: Ticket, step: Step) -> Fx {
    let n = net(cx);
    let e = state.explore_mut();
    if !e.find_ask().take(ticket) {
        return Effects::none();
    }
    let next = e.find_ask().begin();
    let job = e.search_mut().and_then(|s| s.stepped(step, n, next));
    match job {
        Some(job) => Effects::none().job(job),
        None => {
            e.find_ask().forget();
            Effects::none()
        }
    }
}

/// The clipboard's answer to the paste into the search's box. A paste is reduced to its address
/// (a payment link), refused when empty, a secret, not letters and digits or too long; the search
/// is cleared whatever the answer.
pub(crate) fn clipboard(
    state: &mut State,
    cx: &Ctx<'_>,
    ticket: Ticket,
    answer: Result<SecretText, Failure>,
) -> Fx {
    if !state.explore_mut().paste_ask().take(ticket) {
        return Effects::none();
    }
    let fx = drop_search(state);
    let e = state.explore_mut();
    let text = match &answer {
        Ok(t) => t.as_str().trim(),
        Err(_) => "",
    };
    let secret = pasted_secret(cx.compute, text);
    let text = faraday_intake::address::searched(text);
    if text.is_empty() {
        e.set_note(Some(Why::PastedNothing));
    } else if let Some(secret) = secret {
        e.set_note(Some(Why::Secret(secret)));
    } else if text.len() > QUERY_MAX || !text.bytes().all(|b| b.is_ascii_alphanumeric()) {
        e.set_note(Some(Why::NotSearchable));
    } else {
        fill(e.query_field_mut(), text, cx);
        e.set_note(None);
    }
    fx.and(settle(state, cx))
}

/// An eye pressed: an open one closes; a closed one asks the device check, and opens only on its
/// answer (`revealed`), as every reveal does (06 §7). With a stick in the check answers none.
fn eye_pressed(state: &mut State, cx: &Ctx<'_>, eye: Eye) -> Fx {
    if eye_open(state, cx, eye) {
        open_eye(state, cx, eye);
        return Effects::none();
    }
    match state.explore_mut().reveal_mut().press(eye) {
        Some(gate) => Effects::none().out(Out::Reveal(gate)),
        None => Effects::none(),
    }
}

/// Costs a key derivation. The device check's answer: the eye it answers opens.
pub(crate) fn revealed(
    state: &mut State,
    cx: &Ctx<'_>,
    answer: faraday_kernel::reveal::Answer,
) -> Fx {
    let r = state.explore_mut().reveal_mut();
    let eye = r.answer(answer);
    // The part keeps only the ask: what is open is `Shown`'s.
    r.hide();
    if let Some(eye) = eye
        && !eye_open(state, cx, eye)
    {
        open_eye(state, cx, eye);
    }
    settle(state, cx)
}

/// Whether `eye`'s secret is on show now.
fn eye_open(state: &State, cx: &Ctx<'_>, eye: Eye) -> bool {
    let e = state.explore();
    let s = e.shown();
    match eye {
        Eye::Secret => s.secret(),
        Eye::Xprv => s.xprv_open(),
        Eye::Wif | Eye::Row(..) => {
            wif_path(e, coin(cx), eye).is_some_and(|at| s.wif(&at).is_some())
        }
    }
}

/// The path of the address key an eye names.
fn wif_path(e: &Explore, c: u32, eye: Eye) -> Option<DerivationPath> {
    let path = e.path(c).ok();
    match (eye, path) {
        (Eye::Row(change, index), Some(p)) => {
            account_of_path(&p).map(|account| address_path(&account, change, index))
        }
        (_, p) => p,
    }
}

/// Costs a key derivation. An eye opened, on the device check's answer, or closed. With no key,
/// or one not in the session, an eye does nothing.
fn open_eye(state: &mut State, cx: &Ctx<'_>, eye: Eye) {
    let keys = cx.view.session.keys();
    let c = coin(cx);
    let e = state.explore_mut();
    let path = e.path(c).ok();
    let Some(fp) = e.key_of(keys) else {
        return;
    };
    let Some(place) = keys.position(fp) else {
        return;
    };
    let s = e.shown_mut();
    s.for_key((fp, keys.network()));
    match eye {
        Eye::Secret if s.secret() => s.close_secret(),
        Eye::Secret => s.set_secret(keys.seed_shown(place, Reveal::SeedShown)),
        Eye::Xprv if s.xprv_open() => s.close_xprv(),
        Eye::Xprv => {
            let Some(path) = path else {
                return;
            };
            let at = xprv_path(&path);
            let why = Reveal::ExtendedPrivateKey;
            let root = keys.xprv_at(cx.compute, place, &DerivationPath::master(), why);
            let account = keys.xprv_at(cx.compute, place, &at, why);
            if let (Some(root), Some(account)) = (root, account) {
                s.set_xprv(at, root, account);
            }
        }
        Eye::Wif | Eye::Row(..) => {
            let at = match (eye, path) {
                (Eye::Row(change, index), Some(p)) => match account_of_path(&p) {
                    Some(account) => address_path(&account, change, index),
                    None => return,
                },
                (_, Some(p)) => p,
                (_, None) => return,
            };
            let made =
                || -> Option<Held<_>> { keys.wif_at(cx.compute, place, &at, Reveal::AddressKey) };
            s.toggle_wif(at.clone(), made);
        }
    }
}

/// Costs a key derivation, a descriptor parse and an address. Make a wallet at the explored
/// account, the session's answer awaited.
fn make(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let e = state.explore_mut();
    let Some(of) = account_of(e, &cx.view).filter(|o| offered(&cx.view, o)) else {
        return Effects::none();
    };
    match prepare(cx, &of) {
        Ok(add) => {
            let ticket = e.make_ask().begin();
            e.set_make_of(of);
            Effects::none().change(add, ticket, |ticket, done| {
                Msg::Made(ticket, done.map_err(Box::new))
            })
        }
        Err(why) => {
            e.set_make_error(Some(why));
            Effects::none()
        }
    }
}

/// The session answered the wallet added. An answer to another ask than the last is dropped, and
/// so is a refusal once the page is on another account.
pub(crate) fn made(
    state: &mut State,
    cx: &Ctx<'_>,
    ticket: Ticket,
    done: Result<WalletId, Box<AddRefusal>>,
) -> Fx {
    let now = account_of(state.explore(), &cx.view);
    let e = state.explore_mut();
    if !e.make_ask().take(ticket) {
        return Effects::none();
    }
    match done {
        Ok(id) => {
            let name = cx
                .view
                .session
                .wallets()
                .iter()
                .find(|w| w.id == id)
                .map(|w| w.name.clone())
                .unwrap_or_default();
            e.set_made(Some(Made { id, name }));
            e.set_make_error(None);
        }
        Err(_) if e.make_of() == now.as_ref() => e.set_make_error(Some(MakeWhy::Session)),
        Err(_) => {}
    }
    Effects::none()
}

/// What follows every message: the eyes pruned, a search of another account dropped, the reading
/// and the page of the list worked out where their inputs moved.
pub(crate) fn settle(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let keys = cx.view.session.keys();
    let c = coin(cx);
    let of = account_of(state.explore(), &cx.view);
    let e = state.explore_mut();
    let loaded = e
        .key_of(keys)
        .filter(|fp| keys.position(*fp).is_some())
        .map(|fp| (fp, keys.network()));
    let path = e.path(c).ok();
    let list = (e.change(), e.from());
    let tab = e.tab();
    e.shown_mut().prune(loaded, tab, path, list);
    let mut fx = Effects::none();
    if e.search().is_some_and(|s| Some(&s.of) != of.as_ref()) {
        fx = drop_search(state);
    }
    refresh(state, cx, of);
    fx
}

/// Costs what [`settle`] costs where the page stands worked out with no key, and nothing where
/// Explore was not opened or already reads a key. A key came into the session: it is explored.
pub(crate) fn key_came(state: &mut State, cx: &Ctx<'_>) -> Fx {
    let e = state.explore();
    let bare = ReadOf {
        key: None,
        path: Text::of(&e.path_text(coin(cx))),
        script: e.script(),
        network: cx.view.session.keys().network(),
        loaded: false,
    };
    if e.reading().get(&bare).is_none() {
        return Effects::none();
    }
    settle(state, cx)
}

/// Costs a key derivation, and on the Addresses page an address for each of its rows. Worked out
/// where what they are of is not what was kept.
fn refresh(state: &mut State, cx: &Ctx<'_>, of: Option<AccountOf>) {
    let keys = cx.view.session.keys();
    let c = coin(cx);
    let e = state.explore_mut();
    let key = e.key_of(keys);
    let text = e.path_text(c);
    let loaded = key.is_some_and(|fp| keys.position(fp).is_some());
    let read_of = ReadOf {
        key,
        path: Text::of(&text),
        script: e.script(),
        network: keys.network(),
        loaded,
    };
    if e.reading().get(&read_of).is_none() {
        let r = e
            .path(c)
            .ok()
            .and_then(|p| key.and_then(|fp| reading(cx, fp, &p, e.script())));
        e.reading_mut().put(read_of, r);
    }
    if e.tab() == Tab::Addresses
        && let Some(account) = of
    {
        let list_of = ListOf {
            account: account.clone(),
            change: e.change(),
            from: e.from(),
        };
        if e.list().get(&list_of).is_none() {
            let rows = account_policy(cx, &account)
                .map(|p| page(cx.compute, &p, net(cx), list_of.change, list_of.from))
                .unwrap_or_default();
            e.list_mut().put(list_of, rows);
        }
    }
}

/// Costs a public key derivation. What the path gives for `fp`: the extended public key, the public
/// key and the address, none for a key not loaded or a path that does not derive.
fn reading(cx: &Ctx<'_>, fp: Fingerprint, path: &DerivationPath, asked: Script) -> Option<Reading> {
    let keys = cx.view.session.keys();
    let place = keys.position(fp)?;
    let xpub = keys.xpub_at(cx.compute, place, path)?;
    let pk = CompressedPublicKey(xpub.public_key);
    let script = script_of(path, asked);
    let address = address_of(&pk, script, net(cx).into());
    Some(Reading {
        xpub: faraday_text::text!("{}", xpub),
        public_key: faraday_text::text!("{}", pk),
        script: Script::of(script),
        address: faraday_text::text!("{}", address),
    })
}
