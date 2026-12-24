//! The table of a spend's inputs and outputs on Review (`main`'s `review_table`, and the rows of
//! `step_body` that say change): worked out from the inspection when it is made, and only read
//! while drawing.

use faraday_present::psbt_words::PaidTo;
use faraday_psbt::{Inspection, OutputKind};

/// What an output is to the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    /// Paid to another: a recipient, an unverified claim of change, or a transfer to another
    /// wallet of the person's.
    Others,
    /// Verified as the wallet's own: change on the change chain, or an address that receives.
    Own {
        /// Whether the output is on the change chain.
        change: bool,
        /// The output's index on its chain.
        index: u32,
    },
}

/// The wallet of the person's an output pays into (`main`'s `own_wallet_name`), as facts: `present`
/// words it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pays {
    /// A loaded wallet, by its name.
    Wallet(String),
    /// A loaded key's single-key account no wallet is loaded for: the key, and the purpose its
    /// path starts with.
    Account { key: String, purpose: Option<u32> },
}

/// An input: the outpoint it spends (the transaction's id cut short) and its value, if known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InRow {
    /// The transaction id of the spent output, cut short, and its index.
    pub outpoint: String,
    /// The input's value in satoshis, if known.
    pub sat: Option<u64>,
}

/// An output: where it pays, its value and whose it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutRow {
    /// The address paid, or the script where it has no address form.
    pub to: PaidTo,
    /// The value in satoshis.
    pub sat: u64,
    /// Whose the output is.
    pub whose: Whose,
    /// The wallet it pays into, where it pays one of the person's own.
    pub pays: Option<Pays>,
}

/// The inputs and outputs, and the fee (not known where the rate cannot be worked out).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    /// The transaction's inputs, one row each.
    pub inputs: Vec<InRow>,
    /// The transaction's outputs, one row each.
    pub outputs: Vec<OutRow>,
    /// The fee in satoshis, if it can be worked out.
    pub fee: Option<u64>,
}

impl Table {
    /// Names the wallet each output pays into, one entry per output in order.
    pub(crate) fn name_outputs(&mut self, names: Vec<Option<Pays>>) {
        for (row, pays) in self.outputs.iter_mut().zip(names) {
            row.pays = pays;
        }
    }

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
                    to: PaidTo::of(o),
                    sat: o.amount.to_sat(),
                    pays: None,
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
