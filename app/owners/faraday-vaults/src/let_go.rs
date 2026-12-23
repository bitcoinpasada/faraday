//! The vaults a backup flow's plan let go of after its key was made (`main`'s `flow_tidy`;
//! `docs/BACKUP-FLOW.md` §4, "Removing a place"): the key is taken out of each that is open, or
//! the vault is closed where it was the plan's own and holds nothing else.

use faraday_kernel::session::{FileKind, RemoveFile};
use faraday_kernel::vaults::{LetGo, LetGoVault};
use faraday_kernel::{Ctx, Effects, Feature};
use faraday_keys::vault::{RecordView, VaultId};
use faraday_vault::records::kind;
use faraday_vault_contents::EditDone;

use crate::put_every::known_by;
use crate::update::{forget_closed, put_told, told_closed};
use crate::{Msg, Out, State, Vaults, history, signed};

/// Costs a GPG key's public key worked out, for each GPG record of the vaults named. Nothing is
/// done while a seal runs, nor where `kept_in` does not hold the key: it is never taken out of
/// the last open vault that holds it. A vault that is locked or takes no change is left as it is.
pub(crate) fn let_go(state: &mut State, ask: LetGo, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let held = state
        .open
        .store
        .records(ask.kept_in)
        .get(ask.record)
        .and_then(|r| Some((r.kind(), known_by(r)?)));
    let Some(key) = held.filter(|_| !state.seal.sealing()) else {
        return Effects::none();
    };
    ask.vaults.into_iter().fold(Effects::none(), |fx, v| {
        fx.and(one(state, &v, ask.kept_in, &key, cx))
    })
}

/// One vault let go, known by `key`'s record kind and what that key is known by.
fn one(
    state: &mut State,
    let_go: &LetGoVault,
    kept_in: VaultId,
    key: &(u8, Vec<u8>),
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let store = &state.open.store;
    let Some(id) = store
        .ids()
        .find(|&id| id != kept_in && store.vault_id(id) == Some(let_go.id))
    else {
        return Effects::none();
    };
    let is_key = |r: RecordView<'_>| r.kind() == key.0 && known_by(r).as_ref() == Some(&key.1);
    let holds_only = store.records(id).iter().all(|(_, r)| {
        matches!(r.kind(), kind::SLOT_LABEL | kind::AMOUNTS | kind::NONCES) || is_key(r)
    });
    // An item moved into this vault is in no sealed file until its own: the vault is never closed
    // unsealed. Nor is one an item was moved out of, whose last sealed file still holds the item
    // (`docs/VAULT.md` §7.2).
    let moved = state.open.moved();
    if holds_only && !let_go.existing && !moved.iter().any(|&(o, t)| o == id || t == id) {
        return close(state, id, &let_go.id, cx);
    }
    // The key itself moved here by the person waits for this vault's seal: it stays.
    if state.open.moved_here(id, &key.1) || state.open.store.remove_where(id, is_key) == 0 {
        return Effects::none();
    }
    state.open.edited(id);
    let shown = Msg::Contents(faraday_vault_contents::Msg::Edited(
        id,
        Ok(EditDone::TakenOut),
    ));
    put_told(state, Some(id), cx).and(Vaults::update(state, shown, cx))
}

/// Open vault `id` is closed unsealed, and its files leave Files: each whose bytes are a copy of
/// the vault known by `identifier`.
fn close(state: &mut State, id: VaultId, identifier: &[u8; 32], cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let session = cx.view.session;
    let known = state.summaries.of(identifier);
    let copies: Vec<_> = session
        .outbox()
        .iter()
        .chain(session.inbox())
        .filter(|f| f.kind == FileKind::Vault)
        .filter(|f| {
            state
                .file_shas
                .of(f.id)
                .is_some_and(|sha| known.is_some_and(|s| s.copies.contains(&sha)))
        })
        .map(|f| f.id)
        .collect();
    let closed = close_alone(state, id, cx);
    // The vault's seal wrote no key file: one made for it goes, one chosen stays in Files.
    let files = state.open.settle_keys(false, |_| false);
    files.into_iter().chain(copies).fold(closed, |fx, file| {
        fx.change(RemoveFile(file), false, |_, _| Msg::Removed)
    })
}

/// Open vault `id` is closed unsealed, and every other stays open. Its files stay in Files.
pub(crate) fn close_alone(state: &mut State, id: VaultId, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    state.open.store.close(id);
    let gone = state.open.sync();
    let before = state.nonces.generation();
    history::closed(state);
    signed::closed(state);
    state.open.unread();
    history::told(state, before)
        .and(told_closed(state, gone, false))
        .and(forget_closed(state, cx))
}
