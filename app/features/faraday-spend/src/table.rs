//! The table of a spend's inputs and outputs on Review (`main`'s `review_table`, and the rows of
//! `step_body` that say change): worked out from the inspection when it is made, and only read
//! while drawing.

use faraday_psbt::{Inspection, OutputKind};

/// What an output is to the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    /// Paid to another: a recipient, an unverified claim of change, or a transfer to another
    /// wallet of the person's.
    Others,
    /// Verified as the wallet's own: change on the change chain, or an address that receives.
    Own { change: bool, index: u32 },
}

/// An input: the outpoint it spends (the transaction's id cut short) and its value, if known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InRow {
    pub outpoint: String,
    pub sat: Option<u64>,
}

/// An output: its address, its value and whose it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutRow {
    pub address: String,
    pub sat: u64,
    pub whose: Whose,
}

/// The inputs and outputs, and the fee (not known where the rate cannot be worked out).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    pub inputs: Vec<InRow>,
    pub outputs: Vec<OutRow>,
    pub fee: Option<u64>,
}

impl Table {
    /// Costs a pass over the inspection.
    #[must_use]
    pub fn of(i: &Inspection) -> Table {
        Table {
            inputs: i
                .inputs
                .iter()
                .map(|inp| {
                    let id = inp.txid.to_string();
                    InRow {
                        outpoint: format!("{}…{}:{}", &id[..8], &id[id.len() - 8..], inp.vout),
                        sat: inp.amount.map(|a| a.to_sat()),
                    }
                })
                .collect(),
            outputs: i
                .outputs
                .iter()
                .map(|o| OutRow {
                    address: o.address.clone(),
                    sat: o.amount.to_sat(),
                    whose: match o.kind {
                        OutputKind::Change { change, index, .. }
                        | OutputKind::WalletChange { change, index, .. } => {
                            Whose::Own { change, index }
                        }
                        OutputKind::Recipient
                        | OutputKind::UnverifiedChange { .. }
                        | OutputKind::Transfer { .. } => Whose::Others,
                    },
                })
                .collect(),
            fee: i.fee_rate_sat_vb.map(|_| i.fee.to_sat()),
        }
    }
}
