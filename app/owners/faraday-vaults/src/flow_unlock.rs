//! A backup flow's **Unlock {vault}** (`docs/BACKUP-FLOW.md` §4.3): the vault file the flow
//! names, unlocked as the Files area's import unlocks one, and answered once, by the change's
//! id and for its file.

use faraday_kernel::feature::UnlockAnswer;
use faraday_kernel::vaults::{self, FlowUnlock};
use faraday_kernel::{ChangeId, Done};
use faraday_kernel::{Ctx, Effects, Feature, FileId};
use faraday_keys::vault::VaultId;

use crate::{Msg, Out, State, Vaults};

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
    } = ask;
    let ended = match state.flow_unlock.take() {
        Some((earlier, _)) if state.flow_live.live() => answer(earlier, Err(UnlockAnswer::Ended)),
        Some(_) | None => Effects::none(),
    };
    state.flow_live.forget();
    if let Some(open) = state.open.each().iter().find(|o| o.source == file) {
        return ended.and(answer(id, Ok(open.id)));
    }
    state.flow_unlock = Some((id, file));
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
        Some(id) => answer(id, Err(why)),
        None => Effects::none(),
    }
}

/// The vault opened from `file` is kept: the flow's ask of that file is told which it is.
pub(crate) fn opened(state: &mut State, file: FileId) -> Effects<Msg, Out> {
    let open = state
        .open
        .each()
        .iter()
        .find(|o| o.source == file)
        .map(|o| o.id);
    match (open, taken(state, file)) {
        (Some(vault), Some(id)) => answer(id, Ok(vault)),
        (None, Some(id)) => answer(id, Err(UnlockAnswer::Ended)),
        (_, None) => Effects::none(),
    }
}

/// A backup flow's ask of `file` is out: its unlock ends on the flow's card.
pub(crate) fn asks(state: &State, file: FileId) -> bool {
    state
        .flow_unlock
        .filter(|_| state.flow_live.live())
        .is_some_and(|(_, asked)| asked == file)
}

/// The flow's live ask of `file`, taken: answered once.
fn taken(state: &mut State, file: FileId) -> Option<ChangeId> {
    match state.flow_unlock.filter(|_| state.flow_live.live()) {
        Some((id, asked)) if asked == file => {
            state.flow_unlock = None;
            state.flow_live.forget();
            Some(id)
        }
        Some(_) | None => None,
    }
}

/// The answer to the change.
fn answer(id: ChangeId, done: Result<VaultId, UnlockAnswer>) -> Effects<Msg, Out> {
    Effects::none().done(id, Done::Vaults(vaults::Done::FlowUnlock(done)))
}
