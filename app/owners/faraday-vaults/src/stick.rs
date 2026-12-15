//! The vault area's one gate for a stick in: a press that loads a key, opens a vault or a form of
//! secrets, or makes a key waits under the app's Pull sheet (`Top::PullAsked`) and carries on once
//! the stick is out (F357 point 2; `docs/KEYS.md`, "One stick gate, at the input route"). Each
//! owner names its own such presses (`waits_for_the_stick`); none of them refuses for the stick.

use faraday_kernel::{Effects, FlowMsg, View};

use crate::state::Asker;
use crate::{Msg, Out, State};

/// The press held while the Pull sheet stands: a press, never an entry.
pub(crate) struct Held(Box<Msg>);

// It holds a press alone, never a secret; a lock drops it (the `Option` that holds it goes to
// none).
faraday_kernel::plain_at_lock!(Held);

/// Whether a stick is in: the one place the area asks.
pub(crate) fn is_in(view: &View<'_>) -> bool {
    view.facts.stick_in()
}

/// Whether `msg` needs every stick out.
pub(crate) fn waits(state: &State, msg: &Msg, view: &View<'_>) -> bool {
    match msg {
        Msg::List(m) => faraday_vault_list::waits_for_the_stick(&state.list, m),
        Msg::Unlock(m) => faraday_vault_unlock::waits_for_the_stick(&state.unlock, m),
        Msg::Contents(m) => faraday_vault_contents::waits_for_the_stick(&state.contents, m),
        Msg::Gpg(m) => faraday_gpg::waits_for_the_stick(&state.gpg, m, view),
        // A setup code is scanned into the form Add an entry opens, which the codes screen's own
        // Add an entry opens too.
        Msg::ScanAsked(Asker::Totp, _)
        | Msg::Totp(faraday_totp::Msg::Press(faraday_totp::Press::Add)) => true,
        _ => false,
    }
}

/// `msg` held, and the Pull sheet asked for.
pub(crate) fn hold(state: &mut State, msg: Msg) -> Effects<Msg, Out> {
    // A roll is an entry: one on its way as the stick came is dropped, not made again.
    let entry = matches!(
        msg,
        Msg::List(faraday_vault_list::Msg::Flow(FlowMsg::Own(
            faraday_vault_list::Own::Pad(_)
        )))
    );
    state.held_press = (!entry).then(|| Held(Box::new(msg)));
    Effects::none().out(Out::PullAsked)
}

/// The stick is out: the press held is made again.
pub(crate) fn out(state: &mut State) -> Effects<Msg, Out> {
    match state.held_press.take() {
        Some(Held(msg)) => Effects::none().then(*msg),
        None => Effects::none(),
    }
}
