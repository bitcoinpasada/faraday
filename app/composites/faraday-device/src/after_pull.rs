//! A key's making or load asked for with a stick in: the Pull sheet asks for the stick to be
//! pulled, and the press carries on once it is (FLOWS, "A stick in the way of New key opens the
//! Pull sheet, not a toast"; Make a new wallet's "Where it opens"; BIP-85's Load as a key). Every
//! such press passes through here: New key from any page (`update::go`), a making on Make a new
//! wallet's Keys card (`faraday_create::begins_a_making`) and BIP-85's Load
//! (`faraday_keys_area::Msg::waits_for_the_stick`), so no feature keeps a gate of its own.

use faraday_kernel::{AtLock, Ctx, Effects, Holds};

use crate::{Msg, Out};

/// What waits for the stick to be pulled. It carries no entry: only the press that opens a
/// making.
pub(crate) enum AfterPull {
    /// New key, from Tools, a search or a page that offers it.
    NewKey,
    /// A making begun on Make a new wallet's Keys card.
    Wallets(faraday_wallets_area::Msg),
    /// A key loaded from a keys page: BIP-85's Load as a key.
    Keys(faraday_keys_area::Msg),
}

// It holds a press that opens a making, never a secret; a lock drops it (the `Option` that
// holds it goes to none).
impl AtLock for AfterPull {
    fn holds(&self) -> Holds {
        Holds::NONE
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {}

    // No passphrase field.
    fn stick_arrived(&mut self) {}
}

/// New key pressed: its page opens, or with a stick in the Pull sheet comes up and the page
/// opens once the stick is out.
pub(crate) fn new_key(state: &mut crate::State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if cx.view.facts.stick_in() {
        return pull(state, AfterPull::NewKey);
    }
    Effects::none().out(Out::Open(crate::Page::Keys(
        faraday_keys_area::Page::KeyGen,
    )))
}

/// A press that begins a making, held under the Pull sheet.
pub(crate) fn pull(state: &mut crate::State, then: AfterPull) -> Effects<Msg, Out> {
    state.after_pull = Some(then);
    Effects::none().then(Msg::Files(faraday_files_area::Msg::StickVisit(
        faraday_stick_visit::Msg::Pull,
    )))
}

/// The Pull sheet stood when the last stick went: what it held is sent again.
pub(crate) fn resume(state: &mut crate::State) -> Effects<Msg, Out> {
    match state.after_pull.take() {
        Some(AfterPull::NewKey) => Effects::none().then(Msg::NewKey),
        Some(AfterPull::Wallets(m)) => Effects::none().then(Msg::Wallets(m)),
        Some(AfterPull::Keys(m)) => Effects::none().then(Msg::Keys(m)),
        None => Effects::none(),
    }
}
