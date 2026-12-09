//! Check a payment: whether a transaction pays the page's silent payments key (`main`'s
//! `silent::check` and `SilentState::answer`).
//!
//! Nothing here is a secret: the transaction, its previous outputs and the answer are public. The
//! receiver that scans holds the scan private key and is dropped with the call.

use faraday_bip::bitcoin::Transaction;
use faraday_bip::silent::Payment;
use faraday_kernel::Public;
use faraday_kernel::session::FileKind;
use faraday_keys::silent::Receiver;
use faraday_port::Text;
use faraday_psbt::transaction::{Spending, is_signed};

/// One output of a checked transaction that pays this key.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Paid {
    /// Which output of the transaction it is.
    pub vout: u32,
    /// What it pays, in satoshis.
    pub sats: u64,
    /// The label it was paid to, and none for the address itself.
    pub label: Option<u32>,
}

/// What a check of one transaction came to.
#[derive(Public, PartialEq, Eq)]
pub enum Checked {
    /// The outputs that pay this key.
    Paid(Vec<Paid>),
    /// The transaction was read in full and pays nothing here.
    NotPaid,
    /// The transaction spends nothing BIP-352 derives a shared secret from.
    NoInputs,
    /// An input's public key is not in the transaction: it has not been signed.
    Unsigned,
    /// The key the page is of is not loaded, so the scan key cannot be derived.
    KeyNotLoaded,
}

/// The transaction checked, by the file it came from, and how far its check got.
#[derive(Public)]
pub struct Verdict {
    /// The file's name.
    pub name: Text,
    /// The answer once every previous output is known; none while one is missing.
    pub checked: Option<Checked>,
    /// While one is missing, the id of the transaction it is in.
    pub needs: Option<Text>,
}

/// Reads `bytes` as the transaction to check and takes from `others` every previous transaction
/// it spends from, a pass at a time until a pass takes none.
pub(crate) fn read_with<'a>(
    bytes: &[u8],
    others: impl Iterator<Item = &'a [u8]> + Clone,
) -> Option<Spending> {
    let mut spending = Spending::read(bytes)?;
    while spending.waiting_for().is_some() {
        if !others.clone().any(|o| spending.add_previous(o)) {
            break;
        }
    }
    Some(spending)
}

/// Costs a scan of the transaction's outputs. What the check of `spending` comes to by `receiver`
/// (none where the page's key is not loaded) with labels up to `labels_out`, or none while a
/// previous transaction is missing. An unsigned input is no answer, and the change label is
/// always looked for.
pub(crate) fn answer(
    spending: &Spending,
    receiver: Option<&Receiver>,
    labels_out: u32,
) -> Option<Checked> {
    let labels: Vec<u32> = (0..=labels_out).collect();
    answer_by(
        spending,
        receiver.map(|r| {
            move |tx: &Transaction, scripts: &[&[u8]], labels: &[u32]| {
                r.payments_in(tx, scripts, labels)
            }
        }),
        &labels,
    )
}

/// [`answer`] with the scan given as a function of the transaction, its inputs' scripts and the
/// labels, none where the key is not loaded: the check's own rules apart from the key that scans.
pub(crate) fn answer_by<F>(spending: &Spending, scan: Option<F>, labels: &[u32]) -> Option<Checked>
where
    F: FnOnce(&Transaction, &[&[u8]], &[u32]) -> Result<Vec<Payment>, faraday_bip::silent::Error>,
{
    let prevouts = spending.prevouts()?;
    let tx = spending.tx();
    for (input, prevout) in tx.input.iter().zip(&prevouts) {
        if faraday_bip::silent::needs_signature_data(prevout.as_bytes())
            && !is_signed(&input.script_sig, &input.witness)
        {
            return Some(Checked::Unsigned);
        }
    }
    let Some(scan) = scan else {
        return Some(Checked::KeyNotLoaded);
    };
    let scripts: Vec<&[u8]> = prevouts.iter().map(|s| s.as_bytes()).collect();
    Some(match scan(tx, &scripts, labels) {
        Err(_) => Checked::NoInputs,
        Ok(found) if found.is_empty() => Checked::NotPaid,
        Ok(found) => Checked::Paid(
            found
                .into_iter()
                .map(|p| Paid {
                    vout: p.vout,
                    sats: p.amount.to_sat(),
                    label: p.label,
                })
                .collect(),
        ),
    })
}

/// Whether a file of the Inbox may be, or hold, a transaction to check.
pub(crate) fn is_transaction(kind: FileKind) -> bool {
    matches!(kind, FileKind::Transaction | FileKind::Psbt)
}

/// The Inbox holds a transaction to check the key's address against: the Check step's pick lists
/// them.
pub(crate) fn holds_transaction(view: &faraday_kernel::View<'_>) -> bool {
    view.session
        .inbox()
        .iter()
        .any(|f| is_transaction(f.kind))
}
