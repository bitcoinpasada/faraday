//! The nonce check made from what the session worked out (`main`'s `Session::nonce_check`,
//! `wallet.rs`): the part holds the rules; the session's keys and wallets stay with the
//! caller, who passes what they say.

use faraday_bip::keys::Fingerprint;
use faraday_psbt::Psbt;
use faraday_psbt::verify::{
    self, Determinism, InputSignatures, SignaturePresent, StatedKey, Verdict,
};

use crate::check::{NonceCheck, NonceRow, Unmatched};
use crate::entry::entry_of_signature;
use faraday_kernel::vaults::History;

/// What the check is made from, all of it worked out by the caller.
pub struct Worked<'a> {
    /// The PSBT, or a finished transaction as one.
    pub psbt: &'a Psbt,
    /// `faraday_psbt::verify::verify_signatures` of `psbt` against the keys and wallets held.
    pub signatures: Vec<InputSignatures>,
    /// Every signature a key held here recomputed (`Keys::recompute_signatures`).
    pub made: &'a [Determinism],
}

/// A lookup per signature and per input, and what `proves` costs for each valid signature
/// that has a master fingerprint. Each signature of `work`, in input order, as a row with
/// the recompute that matched it; the nonces used twice under one key; the inputs whose
/// finalized fields do not match their output, that spend a script not evaluated or whose
/// spent output is not known.
///
/// A signature is entered in the history only when it is valid and `proves(fingerprint,
/// path, stated)` says the key is proved here: derived at its stated place by a registered
/// wallet's key or by a loaded master. A file could otherwise fill the history with keys of
/// its own, or cost a derivation with a signature that is false.
///
/// `proves` must be `main`'s proof, not `true` and not the fingerprint alone: a loaded
/// fingerprint a file states says nothing of its keys, and an entry the caller lets through
/// goes into the history, where the oldest transactions' entries are dropped at the cap
/// (F227). Nothing here can tell a weak proof from a sound one.
pub fn make(
    work: Worked<'_>,
    mut proves: impl FnMut(
        Fingerprint,
        &faraday_bip::bitcoin::bip32::DerivationPath,
        &StatedKey,
    ) -> bool,
) -> NonceCheck {
    let Worked {
        psbt,
        signatures,
        made,
    } = work;
    // The unsigned transaction's SHA-256, as `main`'s `memory::tx_hash`: it keys the vault's
    // record of this transaction's nonces, so it is never taken from the caller.
    let tx = faraday_crypto::sha256(&faraday_bip::bitcoin::consensus::encode::serialize(
        &psbt.inner().unsigned_tx,
    ));
    let reused = verify::repeated_nonces(psbt, &signatures);
    let mut rows = Vec::new();
    for input in signatures {
        for sig in input.signatures {
            let recomputed = recompute_of(made, input.index, &sig);
            let unmatched = unmatched_of(recomputed.is_some(), &sig);
            let entry = entry_of_signature(&sig).filter(|_| {
                sig.fingerprint.is_some_and(|fp| {
                    let Some(inner) = psbt.inner().inputs.get(input.index) else {
                        return false;
                    };
                    let Some((path, stated)) = verify::stated_place(inner, &sig) else {
                        return false;
                    };
                    proves(fp, &path, &stated)
                })
            });
            rows.push(NonceRow {
                input: input.index,
                name: sig.name(),
                entry,
                verdict: sig.verdict,
                preimage: sig.preimage,
                recomputed,
                unmatched,
            });
        }
    }
    let inner = psbt.inner();
    let inputs = 0..inner.inputs.len();
    let mismatched = inputs
        .clone()
        .filter(|i| verify::witness_mismatch(inner, *i))
        .collect();
    let fields_refused = inputs
        .clone()
        .filter(|i| {
            verify::witness_mismatch(inner, *i) && !verify::witness_shape_mismatch(inner, *i)
        })
        .collect();
    let not_evaluated = inputs
        .filter(|i| verify::not_evaluated(inner, *i))
        .collect();
    let (unread, disagree) = verify::unread_counts(inner);
    NonceCheck {
        not_evaluated,
        fields_refused,
        rows,
        mismatched,
        reused,
        unread,
        disagree,
        tx,
        partials: Vec::new(),
        used_before: Vec::new(),
        history: History::Off,
        history_gen: 0,
    }
}

/// The recompute that matched `sig`: the nonce rule that made it, or `None` inside when none
/// did. A row not checked, a leaf not run among them, gets no verdict from a recompute that
/// cannot match.
fn recompute_of(
    made: &[Determinism],
    input: usize,
    sig: &SignaturePresent,
) -> Option<Option<verify::NonceMode>> {
    made.iter()
        .find(|d| {
            d.input == input && d.key == sig.key && d.leaf == sig.leaf && d.signature == sig.bytes
        })
        .map(|d| d.mode)
        .filter(|mode| mode.is_some() || !matches!(sig.verdict, Verdict::Unchecked(_)))
}

/// Why a signature no recompute matched is not known to be another device's.
fn unmatched_of(recomputed: bool, sig: &SignaturePresent) -> Option<Unmatched> {
    match (recomputed, sig.fingerprint) {
        (true, _) => None,
        (false, None) if sig.origin_left_out => Some(Unmatched::NotRun),
        (false, None) => Some(Unmatched::NoOrigin),
        (false, Some(_)) if sig.ours && sig.finalized => Some(Unmatched::Finalized),
        (false, Some(_)) => None,
    }
}
