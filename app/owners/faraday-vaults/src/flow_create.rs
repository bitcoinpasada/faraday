//! A backup flow's **Make {vault}** (`docs/BACKUP-FLOW.md` §4.3; `main`'s `flow_create_start` and
//! `flow_vault_made`): Make a new vault on its own page, named for the plan's vault, then the
//! vault's one unlock with its passphrase (F301), and the page that asked again. The flow is
//! answered once, by the change's id.

use faraday_kernel::vaults::{self, FlowCreate, FlowMade};
use faraday_kernel::{ChangeId, Ctx, Done, Effects, Feature, FileId};
use faraday_text::Text;

use crate::{Msg, Out, State, Vaults};

/// The flow's ask that is out: its change, the name the form starts with, and the vault once it is
/// made, with its file.
#[derive(faraday_kernel::Public)]
pub(crate) struct Making {
    id: ChangeId,
    name: Text,
    made: Option<(FileId, FlowMade)>,
}

faraday_kernel::plain_at_lock!(Making);

/// The flow's ask: the app shows Vaults, keeping the page that asked, and then the form opens
/// (`begin`). An ask still out is ended.
pub(crate) fn asked(state: &mut State, id: ChangeId, ask: FlowCreate) -> Effects<Msg, Out> {
    let ended = end(state);
    state.flow_create = Some(Making {
        id,
        name: ask.name,
        made: None,
    });
    ended.out(Out::VaultCreate)
}

/// Vaults is shown for the ask: Make a new vault opens with its name.
pub(crate) fn begin(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(name) = state.flow_create.as_ref().map(|m| m.name.clone()) else {
        return Effects::none();
    };
    Vaults::update(
        state,
        Msg::List(faraday_vault_list::Msg::CreateNamed(name)),
        cx,
    )
}

/// Make a new vault made `file`: the flow's, where it asked for one. Its Unlock, which opens next,
/// goes back to the flow's page.
pub(crate) fn made(state: &mut State, file: FileId, name: &Text, id: [u8; 32]) {
    if let Some(making) = state.flow_create.as_mut() {
        let made = FlowMade {
            file: name.clone(),
            id,
            open: None,
        };
        making.made = Some((file, made));
        state.unlock_back = true;
    }
}

/// The vault opened from `file` is kept: where it is the one made for the flow, the flow has it.
pub(crate) fn opened(state: &mut State, file: FileId) -> Effects<Msg, Out> {
    let open = state.open.each().iter().find(|o| o.source == file);
    let open = open.map(|o| o.id);
    match state.flow_create.as_mut().and_then(|m| m.made.as_mut()) {
        Some((made, vault)) if *made == file => vault.open = open,
        _ => return Effects::none(),
    }
    end(state)
}

/// Make a new vault, or the made vault's Unlock, was left, or the vault pages were: the flow is
/// told what there is, a vault made and still locked included.
pub(crate) fn end(state: &mut State) -> Effects<Msg, Out> {
    match state.flow_create.take() {
        Some(Making { id, made, .. }) => {
            let made = made.map(|(_, vault)| vault);
            Effects::none().done(id, Done::Vaults(vaults::Done::FlowCreate(made)))
        }
        None => Effects::none(),
    }
}
