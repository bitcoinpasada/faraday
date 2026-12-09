//! MuSig2's first round as the Nonces step states it (WALLETS §4.2, `main`'s `musig_nonces`):
//! each participant of the wallet with whether its public nonce is on the transaction, and
//! whether a nonce of this device's there is one no secret nonce of this session stands behind,
//! made before a lock, so the round starts again. Facts only, worked out in `refresh`; `present`
//! words them.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_psbt::{Inspection, MusigSessionView, Psbt};

/// Where one participant's nonce stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NonceIs {
    /// Its public nonce is on the transaction.
    In,
    /// None is there yet.
    Waiting,
    /// A public nonce of a key held here is there, and this session holds no secret nonce for
    /// it and no signature of it stands: made in an earlier session, before a lock. It can never
    /// sign; a new one is shared and the round starts again.
    Stale,
}

/// One participant of the MuSig2 wallet on the round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonceRow {
    /// Its place in the wallet's key list, from 1.
    pub slot: usize,
    /// Its master's fingerprint.
    pub fingerprint: Fingerprint,
    /// Whether this device holds the key.
    pub here: bool,
    /// Where its nonce stands.
    pub is: NonceIs,
}

/// Costs a scan of one input's nonce entries. The participants of `policy` on the first MuSig2
/// input of the transaction, in the wallet's key order; none where no input is MuSig2's.
/// `still_to_sign` names the masters the signing tally says are still to sign (F220): a master
/// whose partial stands in the file has spent its nonce, which is no stale one.
pub(crate) fn nonce_rows(
    policy: &WalletPolicy,
    inspection: &Inspection,
    psbt: &Psbt,
    round: Option<&MusigSessionView>,
    still_to_sign: &[Fingerprint],
) -> Vec<NonceRow> {
    let Some((index, musig)) = inspection
        .inputs
        .iter()
        .enumerate()
        .find_map(|(i, x)| x.musig.as_ref().map(|m| (i, m)))
    else {
        return Vec::new();
    };
    let Some(input) = psbt.inner().inputs.get(index) else {
        return Vec::new();
    };
    let nonces = faraday_psbt::musig::picked_nonces(input, musig);
    let txid = psbt.unsigned_tx().compute_txid();
    policy
        .keys()
        .iter()
        .enumerate()
        .filter_map(|(k, key)| {
            let fingerprint = key.fingerprint()?;
            let pk = key.xpub().public_key;
            let here = musig.ours.iter().any(|p| p.key == pk);
            let has = nonces.iter().any(|(p, _)| *p == pk);
            let held = round.is_some_and(|r| r.holds(txid, index, &pk));
            let is = if !has {
                NonceIs::Waiting
            } else if here && !held && still_to_sign.contains(&fingerprint) {
                NonceIs::Stale
            } else {
                NonceIs::In
            };
            Some(NonceRow {
                slot: k + 1,
                fingerprint,
                here,
                is,
            })
        })
        .collect()
}
