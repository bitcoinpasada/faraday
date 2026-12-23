//! A backup flow's **Unlock {vault}** (`docs/BACKUP-FLOW.md` §4.3): the vault file the flow
//! names, unlocked as the Files area's import unlocks one, and answered once, by the change's
//! id and for its file.

use faraday_kernel::feature::UnlockAnswer;
use faraday_kernel::vaults::{self, FlowUnlock};
use faraday_kernel::{ChangeId, Done};
use faraday_kernel::{Ctx, Effects, Feature, FileId};
use faraday_keys::vault::VaultId;

use crate::let_go::close_alone;
use crate::{Msg, Out, State, Vaults};

/// The flow's ask that is out: its change, the file it names and the vault it is to be.
#[derive(faraday_kernel::Public)]
pub(crate) struct Asked {
    id: ChangeId,
    file: FileId,
    known: Option<[u8; 32]>,
    others: Vec<[u8; 32]>,
}

impl Asked {
    /// An ask of the file `file` that is to be a vault no test makes.
    #[cfg(test)]
    pub(crate) fn of_another(file: u32) -> Asked {
        Asked {
            id: ChangeId {
                generation: 0,
                n: 1,
            },
            file: FileId::minted(file),
            known: Some([9; 32]),
            others: Vec::new(),
        }
    }

    /// Whether a vault known by `identifier` is another than the one asked for.
    fn is_another(&self, identifier: &[u8; 32]) -> bool {
        self.known.is_some_and(|known| known != *identifier) || self.others.contains(identifier)
    }
}

/// The flow's ask: a vault already open from the file is answered at once; otherwise the unlock
/// starts, and an ask still out is ended (`UnlockAnswer::Ended`), as a second ask of the import
/// replaces the first.
pub(crate) fn asked(
    state: &mut State,
    id: ChangeId,
    ask: FlowUnlock,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let FlowUnlock {
        file,
        name,
        passphrase,
        known,
        others,
    } = ask;
    let ended = match state.flow_unlock.take() {
        Some(earlier) if state.flow_live.live() => answer(earlier.id, Err(UnlockAnswer::Ended)),
        Some(_) | None => Effects::none(),
    };
    state.flow_live.forget();
    if let Some(open) = state.open.opened_from(file).map(|o| o.id) {
        if !others.is_empty() {
            let closed = close_alone(state, open, cx);
            return ended
                .and(closed)
                .and(answer(id, Err(UnlockAnswer::Another)));
        }
        return ended.and(answer(id, Ok(open)));
    }
    state.flow_unlock = Some(Asked {
        id,
        file,
        known,
        others,
    });
    let _ = state.flow_live.begin();
    ended.and(Vaults::update(
        state,
        Msg::Unlock(faraday_vault_unlock::Msg::Import(Box::new(
            faraday_vault_unlock::Import {
                open: faraday_vault_unlock::Open {
                    file,
                    name,
                    made: false,
                    parts: None,
                    waits: false,
                },
                passphrase,
            },
        ))),
        cx,
    ))
}

/// The unlock of `file` ended with the vault locked: the flow's ask of that file is told why.
pub(crate) fn not_opened(state: &mut State, file: FileId, why: UnlockAnswer) -> Effects<Msg, Out> {
    match taken(state, file) {
        Some(asked) => answer(asked.id, Err(why)),
        None => Effects::none(),
    }
}

/// The vault opened from `file` is kept: the flow's ask of that file is told which it is. One that
/// is another vault than the flow asked for is closed again, and it alone: this unlock has just
/// opened it, so only an edit of its own made since (a setup code that waited for it) keeps it
/// open. Signed amounts and nonce entries that wait for a seal are not in it, and go on waiting.
pub(crate) fn opened(state: &mut State, file: FileId, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(asked) = taken(state, file) else {
        return Effects::none();
    };
    let open = state.open.each().iter().find(|o| o.source == file);
    let Some(open) = open.map(|o| o.id) else {
        return answer(asked.id, Err(UnlockAnswer::Ended));
    };
    let identifier = state.open.store.vault_id(open);
    if !identifier.is_some_and(|i| asked.is_another(&i)) {
        return answer(asked.id, Ok(open));
    }
    let closed = if state.open.changed(open) {
        Effects::none()
    } else {
        close_alone(state, open, cx)
    };
    closed.and(answer(asked.id, Err(UnlockAnswer::Another)))
}

/// A backup flow's ask of `file` is out: its unlock ends on the flow's card.
pub(crate) fn asks(state: &State, file: FileId) -> bool {
    let asked = state.flow_unlock.as_ref();
    state.flow_live.live() && asked.is_some_and(|a| a.file == file)
}

/// The flow's live ask of `file`, taken: answered once.
fn taken(state: &mut State, file: FileId) -> Option<Asked> {
    if !asks(state, file) {
        return None;
    }
    state.flow_live.forget();
    state.flow_unlock.take()
}

/// The answer to the change.
fn answer(id: ChangeId, done: Result<VaultId, UnlockAnswer>) -> Effects<Msg, Out> {
    Effects::none().done(id, Done::Vaults(vaults::Done::FlowUnlock(done)))
}
