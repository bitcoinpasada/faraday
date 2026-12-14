//! Show SeedQR on a key record's page (`docs/BACKUP-FLOW.md` §17.7): the record's words as a
//! SeedQR, behind the device check as its words are. The code is made from the record at the
//! answer, through `faraday-keys`' named reveal, held only while the reveal part is open, and drawn
//! by the kit's reveal (`faraday_present::reveal::code_block`); nothing is stored.

use faraday_codec::seedqr;
use faraday_kernel::reveal::Answer;
use faraday_kernel::{Ctx, Effects};
use faraday_keys::session::{Part, Reveal};

use crate::{Msg, Out, State};

/// Whether record `i` of the vault shown offers Show SeedQR: its words are 12 or 24 of the
/// English list, as found for this version of the vault. A lookup.
pub(crate) fn offered(state: &State, cx_version: u64, i: usize) -> bool {
    let Some(id) = state.current() else {
        return false;
    };
    state.place.found.vault == Some((id, cx_version)) && state.place.found.seedqr.contains(&i)
}

/// Show SeedQR: on show, it hides at once; otherwise it asks the device check, only on the
/// selected key record's own page and never while a form, a prompt or a sheet is up.
pub(crate) fn press(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let (Some(id), Some(i)) = (state.current(), state.place.item) else {
        return Effects::none();
    };
    if !state.secrets_allowed(i) || !offered(state, cx.view.vaults.open().version(id), i) {
        return Effects::none();
    }
    // A code: every other secret goes off the screen before it shows (F349).
    match state.secrets.seedqr.press_code((id, i)) {
        Some(gate) => Effects::none().out(Out::RevealPart(gate)),
        None => {
            state.secrets.code = None;
            Effects::none()
        }
    }
}

/// Costs a SeedQR encoding. The device check's answer: the part opens on the answer to its own ask
/// alone, and the code is made from the record's words now, if the page is still on that record.
pub(crate) fn answered(state: &mut State, answer: Answer, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(at) = state.secrets.seedqr.answer(answer) else {
        return Effects::none();
    };
    let (id, i) = at;
    let store = cx.view.vaults.open();
    let still = state.current() == Some(id) && state.secrets_allowed(i);
    let made = still
        .then(|| store.records(id).get(i))
        .flatten()
        .and_then(|r| store.words_of(cx.compute, r, Reveal::VaultEntry(Part::SeedQr)))
        .and_then(|m| seedqr::encode_seedqr(cx.compute, &m).ok());
    match made {
        Some(code) => state.secrets.code = Some((at, code)),
        None => {
            state.secrets.drop_all();
            state.secrets.seedqr.forget();
        }
    }
    Effects::none()
}
