use faraday_kernel::vaults::{self, Change};
use faraday_kernel::{AnyChange, ChangeId, Done, Owner};
use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Public, Route, View, route};
use faraday_vault_list::VaultList;

use crate::{Msg, Out, State, Vaults};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {}

impl Feature for Vaults {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::start(carried, cx), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Given(id, change) => given(id, change),
            Msg::Press(press) => Self::update(state, press.into(), cx),
            Msg::List(m) => route::<VaultList>(&mut state.list, m, cx).lift(Msg::List, list_out),
            // The other children's messages are theirs to fill: unlocking, inside a vault, the
            // seal, one-time codes and GPG keys.
            Msg::Unlock(_) | Msg::Contents(_) | Msg::Seal(_) | Msg::Totp(_) | Msg::Gpg(_) => {
                Effects::none()
            }
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        VaultList::notice(&mut state.list, notice, cx).lift(Msg::List, list_out)
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        None
    }
}

/// The change given, answered once. No vault can be open yet, so the runtime's Close at a lock
/// has nothing to seal or close and is answered at once: without it the lock waits at the seal
/// and the session's keys stay (05 §7.2). The vault tickets replace this with sealing.
fn given(id: ChangeId, change: AnyChange) -> Effects<Msg, Out> {
    match change {
        AnyChange::Vaults(Change::Close(_)) => {
            Effects::none().done(id, Done::Vaults(vaults::Done::Close(())))
        }
        // No vault can be open yet: a record put in goes nowhere, and says so (03 §7.3).
        AnyChange::Vaults(Change::Put(_)) => Effects::none().done(
            id,
            Done::Vaults(vaults::Done::Put(Err(vaults::PutRefusal::NoVault))),
        ),
        // Another owner's change is not this one's to answer.
        _ => Effects::none(),
    }
}

impl Owner for Vaults {
    fn given(id: ChangeId, change: AnyChange) -> Msg {
        Msg::Given(id, change)
    }
}

/// What the list tells its parent: a made vault is unlocked once with its passphrase (F301),
/// which is Unlock's; Create left needs nothing here.
fn list_out(out: faraday_vault_list::Out) -> Route<Msg, Out> {
    match out {
        faraday_vault_list::Out::Made(_)
        | faraday_vault_list::Out::UseSample
        | faraday_vault_list::Out::Left => Route::Drop,
    }
}
