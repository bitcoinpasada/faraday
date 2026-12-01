use faraday_kernel::shared::Changed;
use faraday_kernel::{
    Carried, Ctx, Effects, FactsChanged, Feature, Gate, Notice, Public, View, vaults,
};
use faraday_keys::session::Reveal;
use faraday_keys::vault::{VaultId, gpg_facts};
use faraday_port::event::Key;
use faraday_vault::records::kind;

use crate::fault::Fault;
use crate::restore::Live;
use crate::rules::{self, Unusable};
use crate::state::Paperkey;
use crate::{Gpg, Msg, Out, Press, State};

/// Why a message is refused before `update` sees it. Public: no key, no line.
#[derive(Public, PartialEq, Eq)]
pub enum Refusal {
    /// Nothing to restore: no public key was chosen first.
    NoRestore,
    /// A key is needed and none is shown.
    NoKey,
    /// Practice makes no secrets: no key is restored in it (`main`'s `steps.rs:2384`).
    Practice,
    /// A stick is in the way or the self-test has not passed (`may_load_keys`).
    RemoveFirst,
    /// This computer's clock is not known: no signature is made without it.
    NoClock,
}

impl Feature for Gpg {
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
            Msg::Show(vault, record) => {
                show(state, vault, record, cx);
                Effects::none()
            }
            Msg::Cleared(gate) => cleared(state, gate, cx),
            Msg::Key(key) => {
                typed(state, key);
                Effects::none()
            }
            Msg::Begin(file, names) => {
                begin(state, &file, names);
                Effects::none()
            }
            Msg::Code(bytes) => {
                if let Some(live) = state.restore.as_mut() {
                    live.code(&bytes);
                }
                Effects::none()
            }
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            // The page is no longer shown: no paperkey, no key shown, no lines typed.
            Notice::Left => {
                *state.paperkey = None;
                state.shown = None;
                state.waiting = None;
                end_restore(state);
            }
            // Secrets off the screen now; what was typed stays (the lines are held for the
            // person, not shown).
            Notice::Hide => {
                *state.paperkey = None;
                state.waiting = None;
            }
            // A vault's records changed or it closed: the places in it may have moved.
            Notice::Shared(Changed::Vaults(
                vaults::Changed::Edited(id) | vaults::Changed::Closed(id),
            )) => {
                if state.shown.is_some_and(|(v, _)| v == *id) {
                    *state.paperkey = None;
                    state.waiting = None;
                    if matches!(
                        notice,
                        Notice::Shared(Changed::Vaults(vaults::Changed::Closed(_)))
                    ) {
                        state.shown = None;
                    }
                }
            }
            Notice::Shared(_) | Notice::Facts(FactsChanged::Time) | Notice::Facts(_) => {}
            Notice::LockStopped => {}
        }
        Effects::none()
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Press(Press::Eye) => state.shown.is_none().then_some(Refusal::NoKey),
            Msg::Press(Press::Sign) => {
                if state.shown.is_none() {
                    Some(Refusal::NoKey)
                } else if view.clock.known().is_none() {
                    Some(Refusal::NoClock)
                } else {
                    None
                }
            }
            Msg::Press(Press::Next | Press::Again(_) | Press::Restore) => {
                if state.restore.is_none() {
                    Some(Refusal::NoRestore)
                } else if matches!(msg, Msg::Press(Press::Restore)) && !view.facts.may_load_keys() {
                    Some(Refusal::RemoveFirst)
                } else {
                    None
                }
            }
            Msg::Begin(..) => view.mode.practice.then_some(Refusal::Practice),
            Msg::Show(..) | Msg::Cleared(_) | Msg::Key(_) | Msg::Code(_) => None,
        }
    }
}

/// A key is shown: a paperkey made for another key goes.
fn show(state: &mut State, vault: VaultId, record: usize, cx: &Ctx<'_>) {
    let is_key = cx
        .view
        .vaults
        .open()
        .records(vault)
        .get(record)
        .is_some_and(|r| r.kind() == kind::GPG);
    if !is_key {
        return;
    }
    if state.shown != Some((vault, record)) {
        *state.paperkey = None;
        state.waiting = None;
    }
    state.shown = Some((vault, record));
}

fn pressed(state: &mut State, press: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match press {
        Press::Eye => {
            if state.paperkey.is_some() {
                *state.paperkey = None;
                return Effects::none();
            }
            // The device check is asked each time; the new gate replaces the old, so a cancelled
            // check never leaves a dead one. Nothing is made before the answer.
            state.gates += 1;
            let gate = Gate::app(state.gates);
            state.waiting = Some(gate);
            Effects::none().out(Out::Reveal(gate))
        }
        Press::Sign => sign(state, cx),
        Press::Next => {
            if let Some(live) = state.restore.as_mut() {
                live.hand_in(false);
            }
            Effects::none()
        }
        Press::Again(n) => {
            if let Some(live) = state.restore.as_mut() {
                live.again(n);
            }
            Effects::none()
        }
        Press::Restore => restore(state, cx),
    }
}

/// The device check cleared the eye: the paperkey is made, once, for the key still shown.
fn cleared(state: &mut State, gate: Gate, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.waiting.take_if(|w| *w == gate).is_none() {
        return Effects::none();
    }
    let Some((vault, record)) = state.shown else {
        return Effects::none();
    };
    let store = cx.view.vaults.open();
    let text = store
        .records(vault)
        .get(record)
        .and_then(|r| store.gpg_paperkey(r, Reveal::GpgPaperkey));
    if let Some(text) = text {
        *state.paperkey = Some(Paperkey {
            vault,
            record,
            text,
        });
    }
    Effects::none()
}

/// Sign a file: the key must be usable at the time the clock gives (`main`'s `gpg_sign_ticked`).
fn sign(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some((vault, record)) = state.shown else {
        return Effects::none();
    };
    let now = rules::clock(cx.view.clock.known());
    let store = cx.view.vaults.open();
    let Some(view) = store.records(vault).get(record) else {
        return Effects::none();
    };
    let Some(facts) = gpg_facts(view) else {
        return Effects::none();
    };
    match rules::usable(&facts, rules::revoked_at(view), now) {
        Ok(()) => match now {
            Some(at) => Effects::none().out(Out::Sign(vault, record, at)),
            None => Effects::none().note(Unusable::NoClock),
        },
        Err(why) => Effects::none().note(why),
    }
}

/// A public key was chosen: the restore of its key begins, or why not.
fn begin(state: &mut State, file: &[u8], names: Vec<(VaultId, faraday_port::Text)>) {
    end_restore(state);
    state.names = names;
    match Live::new(file) {
        Ok(live) => *state.restore = Some(live),
        Err(fault) => state.begin_fault = Some(fault),
    }
}

fn end_restore(state: &mut State) {
    if let Some(live) = state.restore.as_mut() {
        live.wipe();
    }
    *state.restore = None;
    state.begin_fault = None;
}

fn typed(state: &mut State, key: Key) {
    let Some(live) = state.restore.as_mut() else {
        return;
    };
    match key {
        Key::Char(c) if !c.is_control() => live.push(c),
        Key::Backspace => live.back(),
        Key::Enter => live.hand_in(false),
        _ => {}
    }
}

/// Costs two Ed25519 public keys of each GPG record in the open vaults, and what
/// `Restore::finish` costs. **Restore the key**: refused where an open vault holds the key
/// already, saying which; else the key made from the lines, or why not, said under the button.
fn restore(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(live) = state.restore.as_mut() else {
        return Effects::none();
    };
    let store = cx.view.vaults.open();
    let held = store.ids().find(|id| {
        store
            .records(*id)
            .of(kind::GPG)
            .any(|(_, r)| gpg_facts(r).is_some_and(|f| f.fingerprint == live.fingerprint))
    });
    if let Some(id) = held {
        live.refused = Some(Fault::InVault(id));
        return Effects::none();
    }
    match live.finish(|set| set.finish(cx.compute)) {
        Some(restored) => Effects::none().out(Out::Restored(Box::new(restored))),
        None => Effects::none(),
    }
}
