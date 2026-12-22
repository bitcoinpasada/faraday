//! The receipt of the last write: one row for each file the write sent, kept for this process.

use faraday_kernel::Ctx;
use faraday_port::storage::Sha256;

use crate::state::{Ask, Receipt, Receipted, State, Why};

/// A write's answer for a file. The first answer of a write opens its receipt, which replaces the
/// last one; the rest add their rows. `by_flow` is whether a take-away's write sent it.
pub(crate) fn add(
    state: &mut State,
    ask: &Ask,
    sha: &Sha256,
    (by_flow, failed): (bool, Option<Why>),
    cx: &Ctx<'_>,
) {
    let fresh = state
        .receipt
        .as_ref()
        .is_none_or(|r| r.ticket != ask.ticket);
    if fresh {
        let label = cx
            .view
            .facts
            .sticks
            .listed
            .iter()
            .find(|s| s.id == ask.stick)
            .map(|s| s.label.clone())
            .unwrap_or_default();
        state.receipt = Some(Receipt {
            ticket: ask.ticket,
            label,
            at: cx.view.clock.checked(),
            files: Vec::new(),
            by_flow,
        });
    }
    if let Some(r) = state.receipt.as_mut() {
        r.files.retain(|f| f.name != ask.name);
        r.files.push(Receipted {
            name: ask.name.clone(),
            sha: *sha,
            failed,
        });
    }
}
