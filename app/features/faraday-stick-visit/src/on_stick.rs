//! A vault file's bytes on a stick, told to the vault owner (`vaults::OnStick`): written there by
//! this visit or read from it into the Inbox, so that an open vault of those bytes reads "On
//! {label} · current" on the Power sheet (`docs/VAULT.md` §6; `main`'s receipt and `vault-from`).

use faraday_kernel::vaults::OnStick;
use faraday_kernel::{Ctx, Effects};
use faraday_port::storage::StickId;

use crate::Msg;
use crate::arrive::Fx;

/// Tells the vault owner the bytes `sha` are on `stick`, by the label the stick is listed with.
pub(crate) fn told(stick: &StickId, sha: [u8; 32], cx: &Ctx<'_>) -> Fx {
    let label = cx
        .view
        .facts
        .sticks
        .listed
        .iter()
        .find(|s| s.id == *stick)
        .map(|s| s.label.clone())
        .unwrap_or_default();
    Effects::none().change(OnStick { sha, label }, (), |(), _done| Msg::Marked)
}
