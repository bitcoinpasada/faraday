//! A backup flow's **Make {vault}** (`docs/BACKUP-FLOW.md` §4.3, §15.8): Make a new vault for a
//! vault of the flow's plan, answered once, when the vault is made or its form is left. The page
//! that asked is shown again when the vault is open, as after its Unlock.

use faraday_kernel::vaults::{self, FlowCreate, FlowCreated};
use faraday_kernel::{ChangeId, Ctx, Done, Effects, Feature};

use crate::summaries::hex_id;
use crate::{Msg, Out, State, Vaults};

/// The flow's ask: a blank form under the plan's name for the vault. An ask still out is ended.
/// While a vault is being made the form takes no other, and the ask is answered at once.
pub(crate) fn asked(
    state: &mut State,
    id: ChangeId,
    ask: FlowCreate,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let ended = left(state).unwrap_or_else(Effects::none);
    let form = faraday_vault_list::Msg::CreateNamed(ask.name);
    if state.list.inner().busy() {
        let why = faraday_vault_list::VaultList::refuses(&state.list, &form, &cx.view);
        let fx = ended.and(answer(id, None));
        return match why {
            Some(why) => fx.note(why),
            None => fx,
        };
    }
    state.flow_create = Some(id);
    let form = Msg::List(form);
    ended
        .and(Vaults::update(state, form, cx))
        .out(Out::VaultsAndBack)
}

/// The vault asked for is made: the flow is told which it is, before its one unlock. `None` where
/// no flow waits.
pub(crate) fn made(
    state: &mut State,
    made: &faraday_vault_list::Made,
) -> Option<Effects<Msg, Out>> {
    let id = state.flow_create.take()?;
    let made = FlowCreated {
        id: hex_id(&made.id),
        file: made.name.clone(),
    };
    Some(answer(id, Some(made)))
}

/// The form, or the vault pages, left with no vault made: a flow that waits is told so. `None`
/// where none waits.
pub(crate) fn left(state: &mut State) -> Option<Effects<Msg, Out>> {
    let id = state.flow_create.take()?;
    Some(answer(id, None))
}

/// The answer to the change.
fn answer(id: ChangeId, made: Option<FlowCreated>) -> Effects<Msg, Out> {
    Effects::none().done(id, Done::Vaults(vaults::Done::FlowCreate(made)))
}
