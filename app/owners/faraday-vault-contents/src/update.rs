use faraday_bip::keys::Network;
use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, View};
use faraday_keys::session::Reveal;
use faraday_keys::vault::{VaultId, key_identity};
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::records::kind;

use crate::kinds;
use crate::msg::Secret;
use crate::state::{Found, Shown};
use crate::{Msg, Out, Press, State, VaultContents};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {}

impl Feature for VaultContents {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::new(), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Press(press) => pressed(state, press, cx),
            Msg::Key(key) => typed(state, key),
            Msg::Open(id, name) => {
                opened(state, id, name);
                find(state, cx);
            }
            Msg::Show(id) => {
                if let Some(at) = state.place.each.iter().position(|e| e.0 == id) {
                    shown(state, at);
                    find(state, cx);
                }
            }
            Msg::Closed(id) => closed(state, id),
            Msg::Refresh => find(state, cx),
        }
        Effects::none()
    }

    fn notice(state: &mut State, notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            // The page is no longer shown: nothing of it is kept.
            Notice::Left => leave(state),
            // Secrets come off the screen at once; what was typed stays.
            Notice::Hide => state.secrets.drop_all(),
            Notice::Shared(_) | Notice::Facts(_) => {}
        }
        Effects::none()
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        None
    }
}

/// The page is left: no secret on show, nothing chosen, nothing typed.
fn leave(state: &mut State) {
    state.secrets.drop_all();
    let p = &mut state.place;
    p.up = false;
    p.item = None;
    p.query.clear();
    p.typing = false;
    p.aside = false;
}

/// A vault was kept: its tab, and its page.
fn opened(state: &mut State, id: VaultId, name: Text) {
    let p = &mut state.place;
    let at = match p.each.iter().position(|e| e.0 == id) {
        Some(at) => {
            p.each[at].1 = name;
            at
        }
        None => {
            p.each.push((id, name));
            p.each.len() - 1
        }
    };
    shown(state, at);
}

/// The `at`th vault's page is up, at its first kind, with nothing chosen.
fn shown(state: &mut State, at: usize) {
    state.secrets.drop_all();
    let p = &mut state.place;
    p.at = at;
    p.up = true;
    p.category = 0;
    p.item = None;
    p.query.clear();
    p.typing = false;
    p.aside = false;
}

fn closed(state: &mut State, id: VaultId) {
    state.secrets.shown.retain(|s| s.vault != id);
    let p = &mut state.place;
    let was = p.each.get(p.at).map(|e| e.0);
    p.each.retain(|e| e.0 != id);
    if p.each.is_empty() {
        leave(state);
        state.place.at = 0;
        return;
    }
    if was == Some(id) || p.at >= p.each.len() {
        p.at = 0;
        p.item = None;
        state.secrets.drop_all();
    }
}

/// The fingerprint and word count of each key record of the vault shown, worked out once for
/// each version of the vault: a PBKDF2 and two curve multiplications a key.
fn find(state: &mut State, cx: &Ctx<'_>) {
    let Some(id) = state.current() else {
        state.place.found = Found::default();
        return;
    };
    let store = cx.view.vaults.open();
    let version = store.version(id);
    if state.place.found.vault == Some((id, version)) {
        return;
    }
    let mut keys = Vec::new();
    for (i, r) in store.records(id).of(kind::KEY) {
        let Some((fp, _)) = key_identity(cx.compute, Network::Mainnet, r) else {
            continue;
        };
        keys.push((
            i,
            Text::formatted(format_args!("{fp}")),
            store.record_word_count(cx.compute, r),
        ));
    }
    state.place.found = Found {
        vault: Some((id, version)),
        keys,
    };
}

fn pressed(state: &mut State, press: Press, cx: &Ctx<'_>) {
    match press {
        Press::Tab(i) => {
            if i < state.place.each.len() {
                shown(state, i);
                find(state, cx);
            }
        }
        Press::Kind(k) => {
            if k < kinds::KINDS.len() {
                state.secrets.drop_all();
                state.place.category = k;
                state.place.item = None;
                state.place.typing = false;
            }
        }
        Press::Item(i) => choose(state, i, cx),
        Press::ItemBack => {
            state.secrets.drop_all();
            state.place.item = None;
        }
        Press::Eye(which) => eye(state, which, cx),
        Press::Search => {
            if kinds::searchable(state.place.category) {
                state.place.typing = true;
            }
        }
        Press::SearchClear => {
            state.place.query.clear();
            state.place.item = None;
            state.secrets.drop_all();
        }
        Press::Back => leave(state),
    }
}

/// A record's page, only for a record of the kind shown.
fn choose(state: &mut State, i: usize, cx: &Ctx<'_>) {
    let Some(id) = state.current() else { return };
    let store = cx.view.vaults.open();
    let fits = store
        .records(id)
        .get(i)
        .and_then(|r| kinds::kind_of(r.kind()))
        == Some(state.place.category);
    if !fits {
        return;
    }
    // Another record's page: nothing of the last is kept on show.
    state.secrets.drop_all();
    state.place.item = Some(i);
    state.place.typing = false;
}

/// The eye of one secret: on show while held, wiped when hidden. It opens only on the selected
/// record's own page, and never while a form, a prompt, saving or signing is up.
fn eye(state: &mut State, which: Secret, cx: &Ctx<'_>) {
    let (Some(id), Some(i)) = (state.current(), state.place.item) else {
        return;
    };
    if !state.secrets_allowed(i) {
        return;
    }
    if state.secrets.is_shown(id, i, which) {
        state
            .secrets
            .shown
            .retain(|s| !(s.vault == id && s.record == i && s.which == which));
        return;
    }
    let store = cx.view.vaults.open();
    let Some(r) = store.records(id).get(i) else {
        return;
    };
    let Some((number, part)) = which.of(r.kind()) else {
        return;
    };
    let lent = store.reveal(cx.compute, id, i, number, Reveal::VaultEntry(part));
    let text: &str = &lent;
    if text.is_empty() {
        return;
    }
    state.secrets.shown.push(Shown {
        vault: id,
        record: i,
        which,
        text: SecretText::of(text),
    });
}

/// A key typed in the search box. Every change to the query drops the chosen item.
fn typed(state: &mut State, key: Key) {
    if !state.place.typing || !state.is_up() {
        return;
    }
    let changed = match key {
        Key::Char(c) if !c.is_control() => {
            state.place.query.push(c);
            true
        }
        Key::Backspace => state.place.query.pop().is_some(),
        Key::Enter | Key::Escape => {
            state.place.typing = false;
            false
        }
        _ => false,
    };
    if changed {
        state.place.item = None;
        state.secrets.drop_all();
    }
}
