//! Add key on the Electrum seed words form (`docs/KEY-FORMS.md` §8): the words typed on the grid
//! of the English list, read for their seed version before anything is sent, then the session
//! takes them with the extension typed in the passphrase field.

use faraday_bip::bip39::Language;
use faraday_bip::electrum;
use faraday_kernel::session::KeyInput;
use faraday_kernel::{Ctx, Effects};
use faraday_word_grid as grid;

use crate::add::{joined, send};
use crate::state::{Problem, State};
use crate::update::blocked;
use crate::{Msg, Out};

/// Costs an HMAC-SHA512 (the seed version), and where Restore's slot checks the key, a PBKDF2 and a
/// key derivation for each slot of its fingerprint. Words that are no Electrum seed Faraday reads are
/// refused here with their own line, and stay on the form with the extension; the session
/// stretches the rest. Restore's slot is checked first, inside the key boundary, as words are.
pub(crate) fn add(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.adding {
        return Effects::none();
    }
    if let Some(refusal) = blocked(state, &cx.view, false) {
        return Effects::none().note(refusal);
    }
    let idx = match state.ways.grid_mut().take_indices() {
        Ok(idx) => idx,
        Err(grid::Fault::NotInList { at, language }) => {
            state.problem = Some(Problem::NotInList { at, language });
            return Effects::none();
        }
    };
    let words = joined(Language::English, idx.as_slice());
    let counted = u8::try_from(idx.as_slice().len()).unwrap_or(u8::MAX);
    if !electrum::WORD_COUNTS.contains(&counted) {
        state.problem = Some(Problem::Electrum(electrum::Error::NotElectrum));
        return Effects::none();
    }
    if let Err(why) = electrum::seed_type(words.as_str()) {
        state.problem = Some(Problem::Electrum(why));
        return Effects::none();
    }
    // Restore's slot takes only a key it fills, refused before anything is sent.
    if let Some(problem) = crate::check::electrum(state, cx, words.as_str()) {
        state.problem = Some(problem);
        return Effects::none();
    }
    let extension = state.pass.job_copy();
    send(state, KeyInput::Electrum(words), Some(extension), false)
}
