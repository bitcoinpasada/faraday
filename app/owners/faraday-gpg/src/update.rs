use faraday_kernel::session::PutOutbox;
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{GpgChange, GpgEdit, GpgRefusal};
use faraday_kernel::{
    Carried, Ctx, Effects, FactsChanged, Feature, Gate, Notice, Public, ScanFor, View, vaults,
};
use faraday_keys::session::Reveal;
use faraday_keys::vault::{VaultId, gpg_facts, gpg_field};
use faraday_pgp::{Armor, armor};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_vault::records::kind;

use crate::fault::Fault;
use crate::msg::Which;
use crate::restore::Live;
use crate::rules::{self, Unusable};
use crate::state::Paperkey;
use crate::told::Told;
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
    /// Renew needs the new term chosen first.
    ChooseTerm,
    /// The clock is before the key's last signature (GnuPG's "Time conflict").
    TimeConflict,
    /// The key was revoked at this time: it renews nothing.
    Revoked(u32),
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
            // Only the scan this feature asked for is answered; another, or a late one, is not.
            Msg::Code(bytes) => {
                if let Some(live) = state.restore.as_mut()
                    && std::mem::take(&mut live.scanning)
                {
                    live.code(&bytes);
                }
                Effects::none()
            }
            Msg::Edited(which, done) => edited(state, which, done, cx),
            Msg::Placed(_) => Effects::none(),
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            // The page is no longer shown: no paperkey, no key shown, no lines typed.
            Notice::Left => {
                *state.paperkey = None;
                state.shown = None;
                state.waiting = None;
                state.term = None;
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
                        state.term = None;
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
            Msg::Press(Press::Term(_)) => state.shown.is_none().then_some(Refusal::NoKey),
            Msg::Press(Press::KeepRevocation) => state.shown.is_none().then_some(Refusal::NoKey),
            Msg::Press(Press::MarkRevoked) => {
                if state.shown.is_none() {
                    Some(Refusal::NoKey)
                } else if view.clock.known().is_none() {
                    Some(Refusal::NoClock)
                } else {
                    None
                }
            }
            Msg::Press(Press::Renew) => renew_refusal(state, view),
            Msg::Press(Press::Scan) => {
                if view.mode.practice {
                    Some(Refusal::Practice)
                } else if state.restore.is_none() {
                    Some(Refusal::NoRestore)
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
            Msg::Show(..)
            | Msg::Cleared(_)
            | Msg::Key(_)
            | Msg::Code(_)
            | Msg::Edited(..)
            | Msg::Placed(_) => None,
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
        state.term = None;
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
        Press::Scan => {
            if let Some(live) = state.restore.as_mut() {
                live.scanning = true;
            }
            Effects::none().out(Out::Scan(ScanFor::Text))
        }
        Press::Term(years) => {
            state.term = Some(years);
            Effects::none()
        }
        Press::Renew => renew(state, cx),
        Press::MarkRevoked => mark_revoked(state, cx),
        Press::KeepRevocation => keep_revocation(state, cx),
    }
}

/// The record shown and what it says of itself, as the open vaults hold it now.
fn shown_key<'a>(
    state: &State,
    view: &'a View<'_>,
) -> Option<(VaultId, usize, faraday_keys::vault::RecordView<'a>)> {
    let (vault, record) = state.shown?;
    let r = view.vaults.open().records(vault).get(record)?;
    (r.kind() == kind::GPG).then_some((vault, record, r))
}

/// Why Renew is refused before it asks anything, in `main`'s order (`gpg_renew`): a clock not yet
/// checked is no refusal here (it opens Set the time instead, `time_asked`).
fn renew_refusal(state: &State, view: &View<'_>) -> Option<Refusal> {
    let Some((_, _, r)) = shown_key(state, view) else {
        return Some(Refusal::NoKey);
    };
    view.clock.checked()?;
    let Some(_) = state.term else {
        return Some(Refusal::ChooseTerm);
    };
    let Some(now) = rules::clock(view.clock.known()) else {
        return Some(Refusal::NoClock);
    };
    if let Some(t) = rules::revoked_at(r) {
        return Some(Refusal::Revoked(t));
    }
    let facts = gpg_facts(r)?;
    let last = rules::certified_at(r).unwrap_or(facts.created);
    (last > now && last - now >= rules::SKEW).then_some(Refusal::TimeConflict)
}

/// Renew: new self-signatures with the term chosen, counted from now as `gpg --quick-set-expire`
/// counts it (`main`'s `gpg_renew`). With the clock not checked, Set the time opens instead.
fn renew(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if cx.view.clock.checked().is_none() {
        return Effects::none().out(Out::SetTime);
    }
    let (Some((vault, record, r)), Some(years), Some(now)) = (
        shown_key(state, &cx.view),
        state.term,
        rules::clock(cx.view.clock.known()),
    ) else {
        return Effects::none();
    };
    let Some(facts) = gpg_facts(r) else {
        return Effects::none();
    };
    // GnuPG signs one second after the last signature when the clock is within 4 seconds of it.
    let last = rules::certified_at(r).unwrap_or(facts.created);
    let at = now.max(last.saturating_add(1));
    let expiry = match years {
        0 => 0,
        y => now
            .saturating_sub(facts.created)
            .saturating_add(y.saturating_mul(rules::YEAR)),
    };
    let edit = GpgEdit {
        vault,
        record,
        edit: GpgChange::Renew { at, expiry },
    };
    Effects::none().change(edit, Which::Renew(years), Msg::Edited)
}

/// The key is marked revoked, as importing its own revocation certificate marks it in GnuPG.
fn mark_revoked(state: &State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let (Some((vault, record)), Some(now)) = (state.shown, rules::clock(cx.view.clock.known()))
    else {
        return Effects::none();
    };
    let edit = GpgEdit {
        vault,
        record,
        edit: GpgChange::MarkRevoked(now),
    };
    Effects::none().change(edit, Which::Revoke, Msg::Edited)
}

/// Makes the revocation certificate a record lacks, with the clock as it is: nothing is made
/// while the clock is not checked or the record keeps one (`main`'s `gpg_keep_revocation`).
fn keep_revocation(state: &State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some((vault, record, r)) = shown_key(state, &cx.view) else {
        return Effects::none();
    };
    let Some(now) = cx.view.clock.checked().and_then(|t| rules::clock(Some(t))) else {
        return Effects::none();
    };
    if r.has(gpg_field::REVOCATION) {
        return Effects::none();
    }
    let edit = GpgEdit {
        vault,
        record,
        edit: GpgChange::KeepRevocation(now),
    };
    Effects::none().change(edit, Which::Keep, Msg::Edited)
}

/// The vault owner answered an edit: what the person is told, and for a renewal the key's public
/// file offered to the Outbox, unless a file of that name waits there (GnuPG's batch mode does
/// not overwrite either).
fn edited(
    state: &mut State,
    which: Which,
    done: Result<(), GpgRefusal>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if let Err(why) = done {
        return Effects::none().note(Told::Refused(why));
    }
    match which {
        Which::Keep => Effects::none(),
        Which::Revoke => Effects::none().note(Told::MarkedRevoked),
        Which::Renew(_) => {
            state.term = None;
            let Some((_, _, r)) = shown_key(state, &cx.view) else {
                return Effects::none();
            };
            let (Some(facts), Some(cert)) = (gpg_facts(r), r.public(gpg_field::CERTIFICATE)) else {
                return Effects::none();
            };
            let id = facts.user_ids.first().map_or("", |u| u.as_str());
            let name =
                faraday_port::Text::fill("{}.asc", &[&rules::file_stem(id, &facts.fingerprint)]);
            let taken = cx
                .view
                .session
                .outbox()
                .iter()
                .any(|f| f.name.as_str().eq_ignore_ascii_case(name.as_str()));
            if taken {
                return Effects::none().note(Told::Exists(name));
            }
            let put = PutOutbox {
                name: name.clone(),
                bytes: Bytes::new(armor(Armor::PublicKey, cert).as_bytes().to_vec()),
                secret: false,
            };
            Effects::none()
                .change(put, (), |(), done| Msg::Placed(done.is_ok()))
                .note(Told::Renewed(
                    name,
                    cx.view.facts.medium == faraday_port::values::Medium::SdCard,
                ))
        }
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
        // The key is out: the lines are wiped and the restore ends, as `main`'s flow wiped them
        // once the key was made (`steps.rs:2427`), so a second press makes nothing.
        Some(restored) => {
            end_restore(state);
            Effects::none().out(Out::Restored(Box::new(restored)))
        }
        None => Effects::none(),
    }
}
