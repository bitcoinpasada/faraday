//! What Review may say of the transaction's id before it is signed (`main`'s `txid_known`):
//! worked out when the spend is read, and only read while drawing.

use faraday_bip::bitcoin::Txid;
use faraday_psbt::Psbt;

/// The transaction's id as the spend can state it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TxidSays {
    /// Fixed before signing: every input spends a native SegWit or Taproot output, so no
    /// signature lands in what the id is taken over, and signing leaves it as it is.
    Known(Txid),
    /// The finished transaction's id.
    Finished(Txid),
    /// Not known until the transaction is signed: an input's signature changes it.
    NotYet,
}

/// Costs a txid per input with a previous transaction, and the unsigned or the finished
/// transaction's txid. What the spend's id is before and after signing.
pub(crate) fn says(psbt: &Psbt, finished: Option<&faraday_bip::bitcoin::Transaction>) -> TxidSays {
    if let Some(tx) = finished {
        return TxidSays::Finished(tx.compute_txid());
    }
    let known = faraday_psbt::verify::spent_outputs(psbt.inner())
        .iter()
        .all(|out| {
            out.as_ref().is_some_and(|o| {
                let s = &o.script_pubkey;
                s.is_p2wpkh() || s.is_p2wsh() || s.is_p2tr()
            })
        });
    if known {
        TxidSays::Known(psbt.unsigned_tx().compute_txid())
    } else {
        TxidSays::NotYet
    }
}
