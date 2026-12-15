//! The notice of the secret files left on a stick (`main`'s `Unprotected`): what the boot import
//! read, what this visit wrote and what it copied in or would not copy in, each named once, by the
//! name the stick keeps it under. A file deleted from the stick, or written over by one that is
//! no secret, leaves the notice; a file renamed there is named by its new name.

use faraday_kernel::Ctx;
use faraday_port::storage::StickId;
use faraday_text::Text;

use crate::state::{State, Unprotected};

/// Adds `names` to the notice of `stick`, under the label it has now.
pub(crate) fn note(state: &mut State, stick: &StickId, label: Text, names: Vec<Text>) {
    match state.unprotected.iter_mut().find(|u| u.stick == *stick) {
        Some(u) => u.add(label, names),
        None => {
            let mut u = Unprotected {
                stick: stick.clone(),
                label: Text::new(),
                names: Vec::new(),
            };
            u.add(label, names);
            state.unprotected.push(u);
        }
    }
}

/// Adds the file `name` to the notice of `stick`, while the stick is listed (a stick that went
/// has no notice).
pub(crate) fn on(state: &mut State, cx: &Ctx<'_>, stick: &StickId, name: &Text) {
    let label = cx
        .view
        .facts
        .sticks
        .listed
        .iter()
        .find(|s| s.id == *stick)
        .map(|s| s.label.clone());
    if let Some(label) = label {
        note(state, stick, label, vec![name.clone()]);
    }
}

/// The file `name` of `stick` holds no secret now (deleted, or written over by a file that is
/// none): it leaves the notice, and a notice left with no name goes.
pub(crate) fn gone(state: &mut State, stick: &StickId, name: &str) {
    for u in state.unprotected.iter_mut().filter(|u| u.stick == *stick) {
        u.names.retain(|n| !faraday_fat::same_name(n, name));
    }
    state.unprotected.retain(|u| !u.names.is_empty());
}

/// The file `from` of `stick` was renamed `to`: the notice names it as the stick does now.
pub(crate) fn renamed(state: &mut State, stick: &StickId, from: &str, to: &Text) {
    for u in state.unprotected.iter_mut().filter(|u| u.stick == *stick) {
        for n in u
            .names
            .iter_mut()
            .filter(|n| faraday_fat::same_name(n, from))
        {
            *n = to.clone();
        }
    }
}
