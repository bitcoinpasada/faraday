//! **Change passphrase** and **Memory** on a writable open vault (`docs/VAULT.md` §8, `main`'s
//! `vault/rekey_screen.rs`): two dialogs, each opened by a button on the vault's page.
//!
//! Change passphrase takes the new passphrase typed twice through the passphrase field (it does
//! not ask for the old one: the vault is open) and refuses an empty one and two that differ. Its
//! Save hands the passphrase to the vault composite, which alone holds the store: the vault is
//! sealed at once under it and closed, and its Unlock opens for the one unlock with the new
//! passphrase (F301). Where the seal cannot be made, the vault stays open with the change counted
//! and the next seal writes it; the file it was opened from is not touched either way.
//!
//! Memory lists the file's five steps with the next seal's marked; a step pressed is asked of what
//! this computer has free first and refused where Unlock would refuse it, else it is the next
//! seal's. Escape, Back and a press beside close either dialog as Cancel does, dropping what was
//! typed.

use faraday_kernel::feature::UnlockWhy;
use faraday_kernel::{AtLock, Ctx, Effects, Holds};
use faraday_keys::vault::VaultId;
use faraday_pass_field::{Kind, State as PassField};
use faraday_port::ask::Memory as AskMemory;
use faraday_port::event::Key;
use faraday_text::secret::SecretText;

use crate::{Msg, Out, State};

/// Which dialog is up.
pub(crate) enum Dialog {
    /// Change passphrase: the new passphrase, typed twice.
    Pass(PassField),
    /// Memory: the step pressed, while what this computer has free is asked for it.
    Memory(Option<u32>),
}

/// Why Change passphrase's Save or a Memory step was not taken. Nothing changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    /// No passphrase was typed.
    Empty,
    /// The two passphrases differ.
    Differ,
}

/// What the page asks the store of an open vault's passphrase or memory step. A passphrase is a
/// secret: no `Clone`, no `Debug`, and it wipes when it drops.
pub enum Rekey {
    /// The vault is sealed at once under this passphrase and closed (F301).
    Passphrase(SecretText),
    /// The next seal writes this memory step, KiB, if this computer, with the MiB it has free
    /// (`None` where it does not say), could unlock it.
    Step(u32, Option<u32>),
}

/// What came of a [`Rekey`], told by the vault composite.
#[derive(faraday_kernel::Public)]
pub enum Rekeyed {
    /// The memory step is the next seal's, or was taken back (`true` where the step changed).
    Stepped(bool),
    /// The step is one this computer could not unlock with, as Unlock words it. Nothing changed.
    Memory(UnlockWhy),
    /// The vault is read-only or being sealed: no change was taken.
    Locked,
}

/// The dialogs' state: the one up, over which vault, and the last refusal said in it. It holds
/// a typed passphrase only inside the field, which wipes it.
#[derive(Default)]
pub(crate) struct Rekeys {
    pub(crate) up: Option<(VaultId, Dialog)>,
    pub(crate) refused: Option<Refused>,
    pub(crate) said: Option<Rekeyed>,
}

impl Rekeys {
    /// The dialog goes, with what was typed in it.
    pub(crate) fn close(&mut self) {
        *self = Rekeys::default();
    }

    /// The passphrase field of Change passphrase, where it is up.
    pub(crate) fn pass(&self) -> Option<&PassField> {
        match &self.up {
            Some((_, Dialog::Pass(p))) => Some(p),
            _ => None,
        }
    }

    fn pass_mut(&mut self) -> Option<&mut PassField> {
        match &mut self.up {
            Some((_, Dialog::Pass(p))) => Some(p),
            _ => None,
        }
    }
}

impl AtLock for Rekeys {
    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self.pass().is_some_and(|p| AtLock::holds(p).typed),
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    fn hide(&mut self) {
        if let Some(p) = self.pass_mut() {
            AtLock::hide(p);
        }
    }

    fn stick_arrived(&mut self) {
        if let Some(p) = self.pass_mut() {
            AtLock::stick_arrived(p);
        }
    }

    fn at_lock(&mut self) {
        self.close();
    }
}

/// Whether the vault shown may take a new passphrase or memory step now: writable, not being
/// sealed, and nothing else being written over the page (`main`'s `vault_may_reseal` and
/// `writing`).
pub(crate) fn may(state: &State, cx: &Ctx<'_>) -> Option<VaultId> {
    let id = state.shown()?;
    let store = cx.view.vaults.open();
    let free = store.read_only(id).is_none()
        && !store.is_locked(id)
        && state.place.item.is_none()
        && state.forms.form.is_none()
        && !state.other_sheet_up()
        && !state.key.busy()
        && !state.export.busy()
        && state.export.prompt.is_none();
    free.then_some(id)
}

/// Change passphrase: its dialog, two empty boxes, typing on the first.
pub(crate) fn ask_passphrase(state: &mut State, cx: &Ctx<'_>) {
    let Some(id) = may(state, cx) else {
        return;
    };
    state.hide_secrets();
    let mut pass = PassField::pair(Kind::Vault, faraday_pass_field::Where::VaultChange);
    let _ = faraday_pass_field::update(
        &mut pass,
        faraday_pass_field::Msg::Press(faraday_pass_field::Press::Box(
            faraday_pass_field::Which::First,
        )),
        cx,
    );
    state.rekey.close();
    state.rekey.up = Some((id, Dialog::Pass(pass)));
}

/// Memory: its dialog.
pub(crate) fn ask_memory(state: &mut State, cx: &Ctx<'_>) {
    let Some(id) = may(state, cx) else {
        return;
    };
    state.rekey.close();
    state.rekey.up = Some((id, Dialog::Memory(None)));
}

/// A press on a box or the eye of Change passphrase.
pub(crate) fn pass(state: &mut State, press: faraday_pass_field::Press, cx: &Ctx<'_>) {
    if let Some(p) = state.rekey.pass_mut() {
        let _ = faraday_pass_field::update(p, faraday_pass_field::Msg::Press(press), cx);
    }
}

/// A key typed while a dialog is up: Escape is Cancel; in Change passphrase Enter is Save and
/// every other key is the field's.
pub(crate) fn typed(state: &mut State, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match key {
        Key::Escape => {
            state.rekey.close();
            Effects::none()
        }
        Key::Enter if state.rekey.pass().is_some() => save(state, cx),
        key => {
            if let Some(p) = state.rekey.pass_mut() {
                let _ = faraday_pass_field::update(
                    p,
                    faraday_pass_field::Msg::Key(key, faraday_pass_field::By::Hardware),
                    cx,
                );
                state.rekey.refused = None;
            }
            Effects::none()
        }
    }
}

/// Change passphrase's Save: refused empty, then where the two differ, the dialog staying up with
/// what was typed; else the passphrase moves to the composite and the dialog goes.
pub(crate) fn save(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some((id, Some(p))) = state.rekey.up.as_mut().map(|(id, d)| {
        (
            *id,
            if let Dialog::Pass(p) = d {
                Some(p)
            } else {
                None
            },
        )
    }) else {
        return Effects::none();
    };
    let refused = if p.is_empty() {
        Some(Refused::Empty)
    } else if p.differ() {
        Some(Refused::Differ)
    } else {
        None
    };
    if refused.is_some() {
        state.rekey.refused = refused;
        return Effects::none();
    }
    if may(state, cx) != Some(id) {
        state.rekey.close();
        return Effects::none();
    }
    let phrase = state
        .rekey
        .pass_mut()
        .map(PassField::take)
        .unwrap_or_default();
    state.rekey.close();
    Effects::none().out(Out::Rekey(id, Box::new(Rekey::Passphrase(phrase))))
}

/// A step of Memory pressed, by its place in the file's steps: what this computer has free is
/// asked first, as Unlock asks it.
pub(crate) fn step(state: &mut State, k: usize) -> Effects<Msg, Out> {
    let Some(&kib) = faraday_vault::file::STEPS_KIB.get(k) else {
        return Effects::none();
    };
    match state.rekey.up.as_mut() {
        Some((_, Dialog::Memory(asked @ None))) => {
            *asked = Some(kib);
            state.rekey.said = None;
            Effects::none().ask(AskMemory, false, |_, free| Msg::StepRoom(free))
        }
        _ => Effects::none(),
    }
}

/// What this computer has free, for the step pressed: the step goes to the composite, which takes
/// it or refuses it.
pub(crate) fn room(state: &mut State, free: Option<u32>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some((id, kib)) = (match state.rekey.up.as_mut() {
        Some((id, Dialog::Memory(asked))) => asked.take().map(|k| (*id, k)),
        _ => None,
    }) else {
        return Effects::none();
    };
    if may(state, cx) != Some(id) {
        state.rekey.close();
        return Effects::none();
    }
    Effects::none().out(Out::Rekey(id, Box::new(Rekey::Step(kib, free))))
}

/// The composite's answer to a step: taken or taken back closes the dialog and says so on the
/// page; a refusal stays in the dialog.
pub(crate) fn answered(state: &mut State, id: VaultId, done: Rekeyed) {
    let here = matches!(state.rekey.up, Some((v, Dialog::Memory(_))) if v == id);
    match done {
        Rekeyed::Memory(_) if here => state.rekey.said = Some(done),
        Rekeyed::Memory(_) => {}
        done => {
            state.rekey.close();
            state.rekey.said = Some(done);
        }
    }
}
