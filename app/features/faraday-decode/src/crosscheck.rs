//! Decode's view of a typed transaction for the crypto cross-check (`docs/CROSSCHECK.md` §10,
//! the tx area): what the Result card shows of it, its txid, its witness id and each output's
//! address. Turned on by `tools/crosscheck` only; nothing the app builds has it.

use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;

use crate::tx::{self, Read, Refused, Source};

/// What Decode shows of a transaction, as text.
pub struct Viewed {
    /// The transaction id, as the Result card shows it in groups of four, ungrouped.
    pub txid: String,
    /// The witness id, ungrouped.
    pub wtxid: String,
    /// Each output's address on the network, ungrouped; `None` where Decode shows the script's
    /// hex instead.
    pub addresses: Vec<Option<String>>,
}

/// Why the view is not there.
#[derive(Debug, PartialEq, Eq)]
pub enum NotViewed {
    /// The text is not a transaction (or is a PSBT).
    NotATransaction,
    /// Decode refuses it.
    Refused(Refused),
}

/// Costs what Decode's reading and taking apart cost. `typed` as typed into Decode's field, taken
/// apart on `network` with no wallet loaded and no PSBT beside it, as the Result card shows it.
pub fn view(c: &Compute, typed: &str, network: Network) -> Result<Viewed, NotViewed> {
    let Some(Read::Transaction(t)) = tx::read(c, typed.as_bytes(), true) else {
        return Err(NotViewed::NotATransaction);
    };
    let (prevouts, _) = tx::amounts_in(&t, &[]);
    let decoded =
        tx::decode(c, &t, &prevouts, &[], network, Source::Typed).map_err(NotViewed::Refused)?;
    let ungrouped = |s: &str| s.chars().filter(|c| *c != ' ').collect::<String>();
    let addresses = decoded
        .outputs
        .iter()
        .zip(&t.output)
        .map(|(shown, out)| {
            let head = ungrouped(shown.head.as_str());
            (head != faraday_crypto::hex::encode_string(out.script_pubkey.as_bytes()).as_str())
                .then_some(head)
        })
        .collect();
    Ok(Viewed {
        txid: decoded.txid.to_string(),
        wtxid: decoded.wtxid.to_string(),
        addresses,
    })
}
