//! Spend's nonce check (`docs/FLOWS.md`, Nonce check and Nonce history; F227; 03 §7.5): made in
//! `update` against the session's keys and wallets, compared with the open vaults' history,
//! holding the spend where a nonce is used twice or was used before, and noted in the history
//! (`main`'s `nonce_spend_sync`). Drawing only reads what is kept here.

use faraday_kernel::vaults::NoteNonces;
use faraday_kernel::{Ctx, Edits, FlowFx, FlowMsg};
use faraday_nonce_check::{NonceCheck, check_here, partial_entries};
use faraday_psbt::Psbt;

use crate::{Own, Spend};

/// The check, and what it was made for.
pub(crate) struct Kept {
    /// The check, compared with the history at its generation.
    pub(crate) check: NonceCheck,
    /// The PSBT it was made of.
    psbt: Psbt,
    /// The session's keys and wallets it was made against.
    edits: Edits,
    /// How many entries of its transaction were last noted, so a note is sent once.
    noted: Option<([u8; 32], usize)>,
}

/// Whether `psbt` carries anything the check reads: a signature, final or partial, or a MuSig2
/// partial. A lookup per input.
fn signed_any(psbt: &Psbt) -> bool {
    psbt.inner().inputs.iter().any(|i| {
        !i.partial_sigs.is_empty()
            || i.tap_key_sig.is_some()
            || !i.tap_script_sigs.is_empty()
            || i.final_script_sig.is_some()
            || i.final_script_witness.is_some()
            || faraday_psbt::musig::partial_sigs(i).is_ok_and(|p| !p.is_empty())
    })
}

impl Spend {
    /// Costs what `check_here` and `partial_entries` cost when the PSBT or the session's keys and
    /// wallets changed since the check was made, else a map lookup per signature when the
    /// history moved, else a lookup. Keeps the open spend's nonce check in step: a key found to
    /// have used a nonce before stays found in every later check of this spend (F227), a check
    /// that holds the spend holds it until the spend is closed and takes its files back out of
    /// the Outbox, and the entries it found valid are noted in the history once per change.
    pub(crate) fn nonce_sync(&mut self, cx: &Ctx<'_>) -> FlowFx<Spend> {
        let none = FlowFx::<Spend>::none;
        let Some(o) = self.open.as_mut() else {
            return none();
        };
        let w = &mut o.work;
        let edits = cx.view.session.edits();
        let history = cx.view.vaults.nonces();
        let stale = w
            .nonce
            .as_ref()
            .is_none_or(|k| k.psbt != w.spend.psbt || k.edits != edits);
        if stale {
            // A spend with no signature yet, never held, waits for one.
            if !signed_any(&w.spend.psbt) && !w.spend.nonce_hold {
                w.nonce = None;
                return none();
            }
            let mut check = check_here(cx.compute, cx.view.session, &w.spend.psbt);
            check.partials = partial_entries(cx.compute, &w.spend.psbt, &w.inspection);
            let before = w.nonce.take();
            check.used_before = before
                .as_ref()
                .map(|k| k.check.used_before.clone())
                .unwrap_or_default();
            check.against(&history);
            w.nonce = Some(Kept {
                check,
                psbt: w.spend.psbt.clone(),
                edits,
                noted: before.and_then(|k| k.noted),
            });
        } else if let Some(k) = w.nonce.as_mut()
            && k.check.history_gen != history.generation()
        {
            k.check.against(&history);
        }
        let Some(k) = w.nonce.as_mut() else {
            return none();
        };
        let held = k.check.held_back();
        let entries = k.check.entries();
        let now = (k.check.tx, entries.len());
        // With the history off or no vault open nothing is noted; a vault opened later moves the
        // history, and the entries are noted then.
        let on = history.history() != faraday_kernel::vaults::History::Off;
        let note = (on && !entries.is_empty() && k.noted != Some(now)).then(|| {
            k.noted = Some(now);
            NoteNonces {
                tx: k.check.tx,
                entries,
            }
        });
        let taken_back = if held {
            w.hold_for_nonces()
        } else {
            Vec::new()
        };
        let fx = self.take_back(cx, &taken_back);
        match note {
            Some(note) => fx.change(note, (), |(), _| FlowMsg::Own(Own::NoncesNoted)),
            None => fx,
        }
    }
}
