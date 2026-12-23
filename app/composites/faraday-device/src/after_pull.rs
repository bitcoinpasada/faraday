//! A key's making or load asked for with a stick in: the Pull sheet asks for the stick to be
//! pulled, and the press carries on once it is (FLOWS, "A stick in the way of New key opens the
//! Pull sheet, not a toast"; Make a new wallet's "Where it opens"; BIP-85's Load as a key; Back
//! up's copy scans and its Krux code's Make and Check, and a key's details' Scan my copy). Every such press passes through here: New key from any page
//! (`update::go`), a making on Make a new wallet's Keys card (`faraday_create::begins_a_making`),
//! BIP-85's Load (`faraday_keys_area::Msg::waits_for_the_stick`), Back up's presses
//! (`faraday_backup::waits_for_the_stick`) and the backup flow's **Make {vault}**
//! (`faraday_backup_flow::waits_for_the_stick`), so no feature keeps a gate of its own. A vault page's
//! press is held by the vault owner, which asks for the same sheet (`Top::PullAsked`).

use faraday_kernel::{Ctx, Effects};

use crate::{Msg, Out};

/// What waits for the stick to be pulled. It carries no entry: only the press that opens a
/// making.
pub(crate) enum AfterPull {
    /// New key, from Tools, a search or a page that offers it.
    NewKey,
    /// New key on Make SLIP-39 shares, from its own tile.
    NewShares,
    /// A making begun on Make a new wallet's Keys card, one of Back up's presses, or the
    /// backup flow's Make a new vault.
    Wallets(faraday_wallets_area::Msg),
    /// A key loaded from a keys page: BIP-85's Load as a key.
    Keys(faraday_keys_area::Msg),
    /// A seed taken on the Check page: the Seed card's Type the words or Scan a SeedQR.
    Checks(faraday_checks_area::Msg),
    /// A line of a file's menu in Files that takes the seed or key in the file.
    Offer(faraday_files_area::Offer),
    /// A key's details' Scan my copy.
    Session(faraday_present::SessionPress),
    /// A press on a vault page, which the vault owner holds (`faraday_vaults`).
    Vaults,
}

// It holds a press that opens a making, never a secret; a lock drops it (the `Option` that
// holds it goes to none).
faraday_kernel::plain_at_lock!(AfterPull);

/// New key pressed: its page opens, or with a stick in the Pull sheet comes up and the page
/// opens once the stick is out.
pub(crate) fn new_key(state: &mut crate::State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    opens(state, cx, AfterPull::NewKey, || {
        // A New key begun for a wallet's codex32 slot is not the one opened here.
        Effects::none()
            .then(Msg::Keys(faraday_keys_area::Msg::new_key_alone()))
            .out(Out::Open(crate::Page::Keys(
                faraday_keys_area::Page::KeyGen,
            )))
    })
}

/// The SLIP-39 shares tile pressed: New key opens on them, with the same wait for a stick.
pub(crate) fn new_shares(state: &mut crate::State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    opens(state, cx, AfterPull::NewShares, || {
        Effects::none().then(Msg::Keys(faraday_keys_area::Msg::NewShares))
    })
}

/// New key opened by `now`, or with a stick in held as `then` under the Pull sheet.
fn opens(
    state: &mut crate::State,
    cx: &Ctx<'_>,
    then: AfterPull,
    now: impl FnOnce() -> Effects<Msg, Out>,
) -> Effects<Msg, Out> {
    if cx.view.facts.stick_in() {
        return pull(state, then);
    }
    now()
}

/// Whether `msg`, pressed with a stick in, waits under the Pull sheet: a making begun on Make a
/// new wallet's Keys card, Back up's copy scans and its Krux code's Make and Check, the backup flow's
/// **Make {vault}**, BIP-85's Load as a key, a seed taken
/// on the Check page, or a file's offer in Files that takes its seed. The one
/// place a press asks for the stick to be pulled besides New key.
pub(crate) fn waits(state: &crate::State, msg: &Msg, cx: &Ctx<'_>) -> bool {
    cx.view.facts.stick_in()
        && match msg {
            Msg::Keys(m) => m.waits_for_the_stick(),
            Msg::Wallets(m) => m.begins_a_making() || state.wallets.waits_for_the_stick(m),
            Msg::Checks(m) => state.checks.waits_for_the_stick(m),
            Msg::Offered(offer) => offer.takes_a_secret(),
            Msg::Session(press) => matches!(press, faraday_present::SessionPress::ScanCopy(_)),
            _ => false,
        }
}

/// The press `msg` waits under, held for the Pull sheet. A message that waits for nothing is
/// held as none.
pub(crate) fn held(msg: Msg) -> Option<AfterPull> {
    match msg {
        Msg::Keys(m) => Some(AfterPull::Keys(m)),
        Msg::Wallets(m) => Some(AfterPull::Wallets(m)),
        Msg::Checks(m) => Some(AfterPull::Checks(m)),
        Msg::Offered(offer) => Some(AfterPull::Offer(offer)),
        _ => None,
    }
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
        Some(AfterPull::NewShares) => Effects::none().then(Msg::NewShares),
        Some(AfterPull::Wallets(m)) => Effects::none().then(Msg::Wallets(m)),
        Some(AfterPull::Keys(m)) => Effects::none().then(Msg::Keys(m)),
        Some(AfterPull::Checks(m)) => Effects::none().then(Msg::Checks(m)),
        Some(AfterPull::Offer(offer)) => Effects::none().then(Msg::Offered(offer)),
        Some(AfterPull::Session(press)) => Effects::none().then(Msg::Session(press)),
        Some(AfterPull::Vaults) => Effects::none().out(Out::Top(faraday_kernel::Top::StickOut)),
        None => Effects::none(),
    }
}
