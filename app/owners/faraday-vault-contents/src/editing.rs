//! The presses that change an open vault, and what comes of them: Add, Edit, Rename, the form's
//! Save and Cancel, Delete by hold, Load at unlock, Trim. The page never writes: a press that
//! changes the vault hands an `Edit` up (`Out::Edit`), the vault composite makes it and counts it,
//! and the answer is `Msg::Edited` (`edit.rs`).

use faraday_kernel::{Ctx, Effects, Gate};
use faraday_keys::vault::OpenVaults;
use faraday_keys::vault::VaultId;
use faraday_port::ask::Memory as AskMemory;
use faraday_port::event::Key;
use faraday_vault::records::{field, kind};

use crate::edit::{Done, Edit, Refused};
use crate::form::{Form, Memory, Trim, Typed};
use crate::kinds;
use crate::loading;
use crate::said::Said;
use crate::{Msg, Out, Press, State};

/// The vault shown, where it may be changed: open and not read-only. (The store refuses an edit
/// of a read-only vault as well; the page offers none.)
fn writable(state: &State, cx: &Ctx<'_>) -> Option<VaultId> {
    let id = state.current()?;
    cx.view.vaults.open().read_only(id).is_none().then_some(id)
}

/// The record whose page is up, in the vault shown, where it may be changed.
fn selected(state: &State, cx: &Ctx<'_>) -> Option<(VaultId, usize, u8)> {
    let id = writable(state, cx)?;
    let i = state.place.item?;
    let k = cx.view.vaults.open().records(id).get(i)?.kind();
    Some((id, i, k))
}

pub(crate) fn pressed(state: &mut State, press: Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match press {
        Press::Add => add(state, cx),
        Press::AddKind(k) => {
            if k >= kinds::KINDS.len() {
                return Effects::none();
            }
            state.hide_secrets();
            state.loads.drop_prompt();
            state.place.category = k;
            state.place.item = None;
            state.place.typing = false;
            add(state, cx)
        }
        Press::Edit => edit(state, cx),
        Press::Rename => rename(state, cx),
        Press::FormFocus(i) => {
            if let Some(f) = state.forms.form.as_mut().filter(|f| i < f.fields.len()) {
                f.focus = i;
            }
            Effects::none()
        }
        Press::FormEye => form_eye(state, cx),
        Press::FormSave => save(state),
        Press::FormCancel => {
            state.drop_form(Some(cx));
            Effects::none()
        }
        Press::HoldDelete => match selected(state, cx) {
            Some((id, i, _)) => Effects::none().out(Out::Edit(id, Box::new(Edit::Delete(i)))),
            None => Effects::none(),
        },
        Press::ToggleLoad => match selected(state, cx) {
            Some((id, i, kind::KEY | kind::WALLET)) => {
                Effects::none().out(Out::Edit(id, Box::new(Edit::ToggleLoad(i))))
            }
            _ => Effects::none(),
        },
        Press::TrimAsk(number) => {
            trim_ask(state, number, cx);
            Effects::none()
        }
        Press::TrimGo => match state.forms.trim.take() {
            Some(t) => Effects::none().out(Out::Edit(
                t.vault,
                Box::new(Edit::Trim {
                    at: t.record,
                    field: t.field,
                    version: t.version,
                }),
            )),
            None => Effects::none(),
        },
        Press::TrimCancel => {
            state.forms.trim = None;
            Effects::none()
        }
        _ => Effects::none(),
    }
}

/// The form's eye. Shut, it shuts at once. Over text filled from a record (Edit) it opens only
/// when the device check clears it, as the item page's eye does (a capture or remote device held
/// shows nothing); until the vault area routes that check, nothing shows. A new record's form holds
/// only what was typed, which opens at once.
fn form_eye(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(f) = state.forms.form.as_mut() else {
        return Effects::none();
    };
    if f.eye_open() || f.record.is_none() || !f.holds_secrets() {
        f.toggle_eye(cx);
        state.place.waiting_form = None;
        return Effects::none();
    }
    let p = &mut state.place;
    p.gates += 1;
    let gate = Gate::app(p.gates);
    p.waiting_form = Some(gate);
    Effects::none().out(Out::Reveal(gate))
}

/// Add in the kind shown (`main`'s `V::Add`). An entry or a note opens its form. A key or a wallet
/// puts up, or takes down, the panel of what the session can save. A GPG key and Secure Boot keys
/// are made by their flows, which this page does not open.
fn add(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(id) = writable(state, cx) else {
        return Effects::none();
    };
    let Some(kinds) = kinds::KINDS.get(state.place.category) else {
        return Effects::none();
    };
    match state.place.category {
        0 | 1 => {
            let on = !state.place.saving;
            state.drop_form(Some(cx));
            state.place.saving = on;
            state.set_aside(on);
        }
        2 | 3 => {
            let store = cx.view.vaults.open();
            if let Some(form) = Form::open(store, id, kinds[0], None, cx) {
                state.drop_form(Some(cx));
                state.forms.form = Some(form);
                state.set_aside(true);
            }
        }
        _ => {}
    }
    Effects::none()
}

/// Edit the entry or note shown: only these two have a form here (`vault_form` returns for any
/// other kind).
fn edit(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some((id, i, k)) = selected(state, cx) else {
        return Effects::none();
    };
    if !matches!(k, kind::ENTRY | kind::NOTE) {
        return Effects::none();
    }
    if let Some(form) = Form::open(cx.view.vaults.open(), id, k, Some(i), cx) {
        state.drop_form(Some(cx));
        state.forms.form = Some(form);
        state.set_aside(true);
    }
    Effects::none()
}

/// The vault's name, in a form of its own with the name it has now.
fn rename(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(id) = writable(state, cx) else {
        return Effects::none();
    };
    let store = cx.view.vaults.open();
    let label = store.records(id).of(kind::SLOT_LABEL).next().map(|r| r.0);
    if let Some(form) = Form::open(store, id, kind::SLOT_LABEL, label, cx) {
        state.hide_secrets();
        state.loads.drop_prompt();
        state.drop_form(Some(cx));
        state.forms.form = Some(form);
        state.set_aside(true);
    }
    Effects::none()
}

/// Save: the form goes up as an edit and stays until the vault says it was made.
fn save(state: &mut State) -> Effects<Msg, Out> {
    let Some(f) = state.forms.form.as_mut().filter(|f| !f.saving) else {
        return Effects::none();
    };
    f.saving = true;
    f.error = None;
    let (vault, edit) = (f.vault, f.edit());
    Effects::none().out(Out::Edit(vault, Box::new(edit)))
}

/// Remove codex32 set, Remove BIP-85 origin: the dialog that asks first, only for a seed that has
/// the field, in a vault that may be changed (`trim::ask`).
fn trim_ask(state: &mut State, number: u8, cx: &Ctx<'_>) {
    if number != field::KEY_CODEX32 && number != field::KEY_CHILD {
        return;
    }
    let Some((vault, record, kind::KEY)) = selected(state, cx) else {
        return;
    };
    let store = cx.view.vaults.open();
    if !store
        .records(vault)
        .get(record)
        .is_some_and(|r| r.has(number))
    {
        return;
    }
    state.hide_secrets();
    state.loads.drop_prompt();
    state.forms.trim = Some(Trim {
        vault,
        record,
        field: number,
        version: store.version(vault),
    });
}

/// A key typed while the form is up. Enter on the last field saves, Escape gives the form up.
pub(crate) fn typed(state: &mut State, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let stick = !loading::takes_typing(&cx.view);
    let Some(form) = state.forms.form.as_mut() else {
        return Effects::none();
    };
    match form.key(key, stick, cx) {
        Typed::Nothing => Effects::none(),
        Typed::Save => save(state),
        Typed::Cancel => {
            state.drop_form(Some(cx));
            Effects::none()
        }
    }
}

/// What memory is short for: a copy of a document of `len` bytes, or the whole seal where that
/// needs more, MiB (`main`'s `short_text`, `need_mib`: the seal's Argon2id is freed before it
/// builds, so a seal needs the larger of the two).
pub(crate) fn short_need_mib(store: &OpenVaults, id: VaultId, len: usize) -> u32 {
    const MIB: u64 = 1024 * 1024;
    const TIMES: u64 = 16;
    const ATTACHMENT_TIMES: u64 = 3;
    const APP_MIB: u32 = 100;
    let mib = |bytes: u64| u32::try_from(bytes.div_ceil(MIB)).unwrap_or(u32::MAX);
    let copy = mib(TIMES.saturating_mul(len as u64));
    let seal = match (store.next_cost(id), store.held(id)) {
        (Some(cost), Some((document, attachments))) => (cost.memory_kib / 1024)
            .max(mib(TIMES.saturating_mul(document as u64).saturating_add(
                ATTACHMENT_TIMES.saturating_mul(attachments as u64),
            )))
            .saturating_add(APP_MIB),
        _ => 0,
    };
    seal.max(copy)
}

/// What came of an edit the vault composite made (or refused).
pub(crate) fn edited(
    state: &mut State,
    id: VaultId,
    done: Result<Done, Refused>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    match done {
        Err(why) => {
            // The form stays with the reason; the Trim dialog says nothing was removed.
            if let Some(f) = state
                .forms
                .form
                .as_mut()
                .filter(|f| f.saving && f.vault == id)
            {
                f.saving = false;
                f.error = Some(why);
                f.memory = None;
                if let Refused::Short(len) = why {
                    f.memory = Some(Memory {
                        need: short_need_mib(cx.view.vaults.open(), id, len),
                        free: None,
                    });
                    return Effects::none().ask(AskMemory, false, |_, free| Msg::Memory(free));
                }
                return Effects::none();
            }
            if why == Refused::TrimRefused {
                return Effects::none().note(Said::TrimRefused);
            }
            Effects::none()
        }
        Ok(done) => {
            // Whatever was shown of the record is not shown of what it is now.
            state.hide_secrets();
            state.loads.drop_prompt();
            if state.forms.form.as_ref().is_some_and(|f| f.vault == id) {
                state.drop_form(Some(cx));
            }
            match done {
                Done::Saved { at, was, note } => {
                    if !was {
                        // The new record is the one shown (`select_place`).
                        state.place.category = if note { 3 } else { 2 };
                        state.place.item = Some(at);
                    }
                    Effects::none().note(Said::Saved { note, was })
                }
                Done::Renamed(name) => {
                    // The records moved up by one: nothing that named one by its place stays.
                    state.loads.drop_vault(id);
                    state.place.item = None;
                    if name.is_empty() {
                        Effects::none().note(Said::NameRemoved)
                    } else {
                        Effects::none().note(Said::Renamed(name))
                    }
                }
                Done::Deleted => {
                    state.loads.drop_vault(id);
                    state.place.item = None;
                    Effects::none().note(Said::Deleted)
                }
                // A copy or a move is answered by `copy::answered`.
                Done::LoadToggled | Done::Copied | Done::Moved { .. } => Effects::none(),
                Done::Trimmed(number) => {
                    Effects::none().note(Said::Trimmed(number == field::KEY_CODEX32))
                }
            }
        }
    }
}
