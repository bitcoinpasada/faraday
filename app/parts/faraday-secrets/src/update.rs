//! The sheet's messages (`main`'s `secret_act`, `secret_to_vault`, `secret_hold` and
//! `secret_cancel`).

use faraday_kernel::HoldDone;
use faraday_kernel::session::{Admit, Consent, PutOutbox, RemoveFile};
use faraday_kernel::vaults::{Put, PutRefusal};
use faraday_kernel::{Ctx, Effects, Keep, Message, Never, Plain, Public, SecretOut, Then};
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::state::{Answer, Finished, InVault, Pending, State};

/// What a press on the sheet sends; its owner's `Press` holds it.
#[derive(Public, PartialEq, Eq)]
pub enum Press {
    /// Into the open vault.
    Vault,
    /// Into the open vault with the key's passphrase (a BIP-39 passphrase, or an Electrum key's
    /// extension), where the key has one (`docs/KEY-FORMS.md` §8.4).
    VaultWithPassphrase,
    /// Hold to save without encryption: the sheet that asks for the hold.
    Unprotected,
    /// The hold was held to its end.
    Hold,
    /// A file form picked.
    Form(usize),
    /// A field of the key's record unticked, or ticked again.
    Field(u8),
    /// Nothing chosen.
    Cancel,
}

/// The messages of the secrets part.
#[derive(Message)]
pub enum Msg {
    /// A press on the part.
    Press(Press),
    /// A secret waits for the person to say where. Withheld: it holds the secret.
    #[withheld]
    Offer(SecretOut),
    /// A plain save waits for its hold; `Plain` holds no secret.
    AskPlain(Plain),
    /// `Unprotected`, with where it goes named by the owner (the stick's noun).
    UnprotectedOn(Text),
    /// The answer to a put into a vault.
    #[withheld]
    Put(Result<(), faraday_kernel::vaults::PutRefusal>),
    /// The answer to a key's removal.
    #[withheld]
    Removed(Result<(), faraday_keys::Refusal>),
    #[withheld]
    /// An Outbox write answered, and whether a file of that name (in letters of either case) was
    /// there before it.
    Outbox(Result<faraday_kernel::FileId, faraday_keys::Refusal>, bool),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// Handles one message and gives the effects.
pub fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Never> {
    match msg {
        Msg::Offer(out) => {
            state.out = Some(out);
            state.plain = None;
            state.answer = None;
            state.finished = None;
            look_in_vault(state, cx);
            Effects::none()
        }
        Msg::AskPlain(plain) => {
            state.plain = Some(plain);
            Effects::none()
        }
        Msg::UnprotectedOn(on) => {
            if let Some(out) = state.out.as_ref() {
                let names: Vec<&str> = out.names().iter().map(|n| n.as_str()).collect();
                state.plain = Some(Plain {
                    name: Text::joined(&names, ", "),
                    on: on.clone(),
                    keep: on,
                    then: Then::Secret,
                });
            }
            Effects::none()
        }
        Msg::Press(Press::Form(i)) => {
            state.pick_form(i);
            Effects::none()
        }
        Msg::Press(Press::Field(n)) => {
            state.toggle_left(n);
            Effects::none()
        }
        Msg::Press(Press::Vault) => to_vault(state, cx, false),
        Msg::Press(Press::VaultWithPassphrase) => to_vault(state, cx, true),
        // The owner words the ask for the hold with `UnprotectedOn`.
        Msg::Press(Press::Unprotected) => Effects::none(),
        Msg::Press(Press::Hold) => hold(state, cx),
        Msg::Press(Press::Cancel) => {
            let then = state.plain.take().map(|p| p.then);
            drop(state.out.take());
            state.finished = Some(Finished::Cancelled(
                then.filter(|t| !matches!(t, Then::Secret | Then::Lock)),
            ));
            Effects::none()
        }
        Msg::Put(done) => {
            match done {
                Ok(()) => {
                    if let Some(out) = state.out.take() {
                        let what = match &out.keep {
                            Keep::Key { key, .. } => cx
                                .view
                                .session
                                .key(*key)
                                .map_or_else(|| out.name.clone(), |k| k.name.clone()),
                            Keep::Note | Keep::None => out.name.clone(),
                        };
                        state.finished = Some(Finished::SavedToVault { what });
                    }
                }
                // The vault refused it: the sheet stays as it was, with the secret on it.
                Err(PutRefusal::NoVault) => state.answer = Some(Answer::NoVaultOpen),
                Err(
                    why @ (PutRefusal::NoRoom
                    | PutRefusal::Unwritable
                    | PutRefusal::Holds
                    | PutRefusal::AsksFirst
                    | PutRefusal::Short(_)),
                ) => state.answer = Some(Answer::VaultRefused(why)),
            }
            Effects::none()
        }
        Msg::Outbox(done, earlier) => outbox_answered(state, done, earlier),
        Msg::Removed(done) => removed_answered(state, done.is_ok()),
    }
}

/// Costs a parse of each key record's words in the open vault. Reads what that vault holds of the
/// key waiting: done as the sheet comes up, never while it is drawn, and by its owner when a sheet
/// put away is shown again, since a vault may have been opened or changed meanwhile.
pub fn look_in_vault(state: &mut State, cx: &Ctx<'_>) {
    state.held = InVault::default();
    let keys = cx.view.session.keys();
    let Some(Keep::Key { fp, .. }) = state.out.as_ref().map(|o| &o.keep) else {
        return;
    };
    let (Some(k), Some(id)) = (keys.position(*fp), cx.view.vaults.current()) else {
        return;
    };
    let store = cx.view.vaults.open();
    for (i, r) in store.records(id).of(kind::KEY) {
        let holds = |whole| store.key_record_holds(cx.compute, keys, id, (i, r), k, whole);
        if holds(false) {
            state.held.key = true;
            state.held.whole |= holds(true);
        }
    }
}

/// The secret into the open vault.
fn to_vault(state: &mut State, cx: &Ctx<'_>, with_passphrase: bool) -> Effects<Msg, Never> {
    if cx.view.vaults.current().is_none() {
        state.answer = Some(Answer::NoVaultOpen);
        return Effects::none();
    }
    state.plain = None;
    state.answer = None;
    let Some(out) = state.out.as_ref() else {
        return Effects::none();
    };
    let record = match &out.keep {
        Keep::Note => Some(Record::new(kind::NOTE).with(field::NOTE, out.bytes.expose())),
        Keep::Key { key, fp, left } => key_record(cx, *key, *fp, left, with_passphrase),
        Keep::None => None,
    };
    let Some(record) = record else {
        // A key whose fingerprint changed, or whose record cannot be made, or a secret no vault
        // takes: the sheet closes with no message.
        drop(state.out.take());
        state.finished = Some(Finished::Closed);
        return Effects::none();
    };
    Effects::none().change(
        Put {
            vault: None,
            record,
            also: false,
        },
        false,
        |_, done| Msg::Put(done),
    )
}

/// Session key `key` as the vault's key record, with its passphrase or extension when
/// `with_passphrase`, when it is still the key whose fingerprint was offered. The record says its backup is not done while the key is held, and that it was written
/// on an online computer when the key was made online or the app runs online (`main`'s
/// `written_online`).
#[expect(
    clippy::disallowed_methods,
    reason = "a key's vault record leaves its guard here, for the open vault: the reveal named VaultEntry (docs/KEYS.md)"
)]
pub(crate) fn key_record(
    cx: &Ctx<'_>,
    key: faraday_kernel::KeyId,
    fp: faraday_bip::keys::Fingerprint,
    left: &[u8],
    with_passphrase: bool,
) -> Option<Record> {
    let view = cx.view.session.key(key).filter(|k| k.fingerprint == fp)?;
    let keys = cx.view.session.keys();
    let at = keys.position(fp)?;
    let flags = faraday_kernel::session::key_record_flags(
        cx.view.session.hold_is_stored(key),
        view.made_online,
        cx.view.mode,
    );
    keys.key_record(
        cx.compute,
        at,
        flags,
        with_passphrase,
        left,
        faraday_keys::Reveal::VaultEntry(faraday_keys::Part::Words),
    )
    .map(faraday_keys::Held::release)
}

/// The hold, held to its end: what the sheet asked for is done. A secret goes to the Outbox only
/// with the person's completed hold (`Ctx::hold`); a press that lends none puts nothing.
fn hold(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Never> {
    let Some(plain) = state.plain.take() else {
        return Effects::none();
    };
    match plain.then {
        Then::Secret => match cx.hold() {
            Some(held) => unprotected_now(state, cx, &held),
            None => {
                state.plain = Some(plain);
                Effects::none()
            }
        },
        other => {
            state.finished = Some(Finished::Held(other));
            Effects::none()
        }
    }
}

/// The secret to the Outbox unprotected, past its hold. The secret stays on the sheet until every
/// write is answered `Ok`; a refusal keeps it there and says so. A file with a name the Outbox
/// holds is replaced once the new one is in: a share saved before is not there twice.
fn unprotected_now(state: &mut State, cx: &Ctx<'_>, held: &HoldDone) -> Effects<Msg, Never> {
    // From the Inbox to another stick: ticked on the visit, written from the Inbox when the
    // person presses Write.
    if state.out.as_ref().is_some_and(|o| o.to_visit) {
        if let Some(out) = state.out.take() {
            state.finished = Some(Finished::ToVisit { name: out.name });
        }
        return Effects::none();
    }
    let Some(out) = state.out.as_ref() else {
        return Effects::none();
    };
    let mut fx = Effects::none();
    let mut names = Vec::new();
    let mut old = Vec::new();
    let files =
        core::iter::once((&out.name, &out.bytes)).chain(out.also.iter().map(|(n, b)| (n, b)));
    for (name, bytes) in files {
        let earlier = held_before(cx.view.session.outbox(), name.as_str());
        old.extend(
            cx.view
                .session
                .outbox()
                .iter()
                .filter(|f| f.name == *name)
                .map(|f| f.id),
        );
        // The person held "save without encryption" (F129) for these very bytes.
        let consent = Consent::held(cx.compute, held, bytes.expose().as_slice());
        fx = fx.change(
            PutOutbox {
                name: name.clone(),
                bytes: Bytes::new(bytes.expose().clone()),
                admit: Admit::Held(consent),
            },
            earlier,
            |earlier, done| Msg::Outbox(done, earlier),
        );
        names.push(name.clone());
    }
    state.answer = None;
    state.pending = Some(Pending {
        waiting: names.len(),
        names,
        refused: false,
        old,
        written: Vec::new(),
        fresh: Vec::new(),
        removing: None,
        old_stays: false,
    });
    fx
}

/// Whether the Outbox already holds a file of this name, in letters of either case (the session
/// replaces such a file, `main`'s `put_item`).
pub(crate) fn held_before(outbox: &[faraday_kernel::session::FileView], name: &str) -> bool {
    outbox
        .iter()
        .any(|f| f.name.as_str().eq_ignore_ascii_case(name))
}

/// The removals as changes.
fn removing(ids: Vec<faraday_kernel::FileId>) -> Effects<Msg, Never> {
    let mut fx = Effects::none();
    for id in ids {
        fx = fx.change(RemoveFile(id), false, |_, done| Msg::Removed(done));
    }
    fx
}

/// One Outbox write answered, with the file it made.
fn outbox_answered(
    state: &mut State,
    made: Result<faraday_kernel::FileId, faraday_keys::Refusal>,
    earlier: bool,
) -> Effects<Msg, Never> {
    removing(outbox_step(state, made, earlier))
}

/// The state's side of [`outbox_answered`]: the files to remove now. When the last write is in and
/// every one was accepted, those are the earlier files of the same names, and the sheet finishes
/// once those answers are in. When any was refused the save is all or nothing: those are the
/// files this save newly made (not a file the session answered a repeat put with, nor one that
/// replaced an earlier file, as `earlier` says), the secret stays on the sheet and the refusal is said.
pub(crate) fn outbox_step(
    state: &mut State,
    made: Result<faraday_kernel::FileId, faraday_keys::Refusal>,
    earlier: bool,
) -> Vec<faraday_kernel::FileId> {
    let Some(pending) = state.pending.as_mut() else {
        return Vec::new();
    };
    pending.waiting = pending.waiting.saturating_sub(1);
    match made {
        Ok(id) => {
            pending.written.push(id);
            if !earlier {
                pending.fresh.push(id);
            }
        }
        Err(why) => {
            // The first refusal is the one said: the others are of the same save.
            if !pending.refused {
                state.answer = Some(Answer::OutboxRefused(Box::new(why)));
            }
            pending.refused = true;
        }
    }
    if pending.waiting > 0 {
        return Vec::new();
    }
    if pending.refused {
        let fresh = core::mem::take(&mut pending.fresh);
        state.pending = None;
        return fresh;
    }
    // A put of the same name and bytes is answered with the file already there: that one was
    // just saved and stays.
    let written = core::mem::take(&mut pending.written);
    let mut old = core::mem::take(&mut pending.old);
    old.retain(|id| !written.contains(id));
    pending.written = written;
    if old.is_empty() {
        finish_unprotected(state);
    } else {
        pending.removing = Some(old.len());
    }
    old
}

/// One removal answered. Only the removals of earlier files, after a save, count; those of a
/// refused save's own files are not waited for.
fn removed_answered(state: &mut State, ok: bool) -> Effects<Msg, Never> {
    removed_step(state, ok);
    Effects::none()
}

/// The state's side of [`removed_answered`].
pub(crate) fn removed_step(state: &mut State, ok: bool) {
    let Some(pending) = state.pending.as_mut() else {
        return;
    };
    let Some(left) = pending.removing.as_mut() else {
        return;
    };
    *left = left.saturating_sub(1);
    pending.old_stays |= !ok;
    if *left == 0 {
        finish_unprotected(state);
    }
}

/// Every write is in and the earlier files are dealt with: the secret leaves the sheet.
fn finish_unprotected(state: &mut State) {
    if let Some(pending) = state.pending.take() {
        drop(state.out.take());
        state.finished = Some(Finished::Unprotected {
            names: pending.names,
            old_stays: pending.old_stays,
        });
    }
}
