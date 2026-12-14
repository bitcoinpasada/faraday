//! Other transactions spending what the open PSBT spends, on Sign a transaction's review
//! (`main`'s `decode/check_others.rs`, `docs/COMPARE.md` §4): which files count, and each
//! one's fee bump result. The words of a result are the host feature's.

use faraday_bip::bitcoin::{OutPoint, Transaction, TxOut, Txid};
use faraday_bip::keys::Fingerprint;
use faraday_crypto::work::Compute;
use faraday_psbt::bump::{self, Bump, Outcome};
use faraday_psbt::diff::Side;
use faraday_psbt::{Inspection, Psbt};
use faraday_text::Text;

/// What a file is, as far as Compare is concerned. Only the kinds Compare reads carry their
/// bytes: any other file, a secret one among them, is `Other` and its bytes never reach
/// Compare.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind<'a> {
    /// A PSBT, with its bytes.
    Psbt(&'a [u8]),
    /// A finished transaction, with its bytes.
    Transaction(&'a [u8]),
    /// Anything else: never another transaction, and no bytes.
    Other,
}

impl Kind<'_> {
    fn label(&self) -> &'static str {
        match self {
            Kind::Psbt(_) => "Psbt",
            Kind::Transaction(_) => "Transaction",
            Kind::Other => "Other",
        }
    }
}

impl std::fmt::Debug for Kind<'_> {
    /// The kind only, never the bytes.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// One file of Files, as the caller states it: what Compare reads of it, borrowed for one
/// call. The caller takes the bytes of a PSBT or a finished transaction only; a secret file
/// is passed as `Kind::Other`.
#[derive(Clone, Copy)]
pub struct Held<'a> {
    /// The file's name.
    pub name: &'a str,
    /// What it is, with its bytes where Compare reads them.
    pub kind: Kind<'a>,
    /// The outpoints it spends, sorted: kept when the file came in.
    pub outpoints: &'a [OutPoint],
    /// Its unsigned transaction's id: kept when the file came in.
    pub unsigned_txid: Option<Txid>,
}

impl std::fmt::Debug for Held<'_> {
    /// Never prints bytes.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // not shown: the type's own name in a developer Debug
        f.debug_struct("Held")
            .field("name", &self.name)
            .field("kind", &self.kind)
            .field("outpoints", &self.outpoints.len())
            .field("unsigned_txid", &self.unsigned_txid)
            .finish()
    }
}

/// One other transaction's result on the review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Other {
    /// The original's place among the files given, in their order.
    pub index: usize,
    /// The original's file name.
    pub name: Text,
    /// The original's unsigned transaction id.
    pub txid: Txid,
    /// What the result came to.
    pub outcome: Outcome,
    /// The judgement: its lines, fees and facts, for the host to say.
    pub bump: Bump,
}

/// The files that count as another transaction spending the same inputs (§4.1): PSBTs and
/// finished transactions whose unsigned transaction is not `txid` and that spend at least
/// one of `outpoints` (sorted), with the files of one transaction taken once (the first PSBT
/// among them, else the first finished transaction), each with its unsigned transaction's id,
/// in the files' order. Reads no file again. Each is its place in `files` and its id.
#[must_use]
pub fn counting(files: &[Held<'_>], txid: Txid, outpoints: &[OutPoint]) -> Vec<(usize, Txid)> {
    let mut chosen: Vec<(usize, Txid)> = Vec::new();
    for (place, file) in files.iter().enumerate() {
        if matches!(file.kind, Kind::Other) || !shares(file.outpoints, outpoints) {
            continue;
        }
        let Some(id) = file.unsigned_txid else {
            continue;
        };
        if id == txid {
            continue;
        }
        match chosen.iter_mut().find(|(_, t)| *t == id) {
            None => chosen.push((place, id)),
            Some(slot) => {
                // A PSBT stands for the transaction over a finished one.
                if matches!(files[slot.0].kind, Kind::Transaction(_))
                    && matches!(file.kind, Kind::Psbt(_))
                {
                    *slot = (place, id);
                }
            }
        }
    }
    chosen.sort_by_key(|(place, _)| *place);
    chosen
}

/// What a file of Files spends, read once when it comes in (`docs/COMPARE.md` §4.1): its
/// unsigned transaction's id and the outpoints it spends, sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spends {
    /// Its unsigned transaction's id.
    pub txid: Txid,
    /// The outpoints it spends, sorted.
    pub outpoints: Vec<OutPoint>,
}

/// Costs a PSBT read, or a transaction read. What the file `kind` says spends: `None` where it
/// does not read as that kind, or is neither kind Compare reads.
#[must_use]
pub fn spends(c: &Compute, kind: Kind<'_>) -> Option<Spends> {
    let tx = match kind {
        Kind::Psbt(bytes) => Psbt::read_kept(c, bytes)?.0.unsigned_tx().clone(),
        Kind::Transaction(bytes) => faraday_psbt::transaction::read_raw(bytes)?,
        Kind::Other => return None,
    };
    let mut outpoints: Vec<OutPoint> = tx.input.iter().map(|i| i.previous_output).collect();
    outpoints.sort();
    Some(Spends {
        txid: tx.compute_txid(),
        outpoints,
    })
}

/// Whether two sorted lists of outpoints have one in common.
#[must_use]
pub fn shares(a: &[OutPoint], b: &[OutPoint]) -> bool {
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => return true,
        }
    }
    false
}

/// What is under review and what it is compared with.
#[derive(Clone, Copy)]
pub struct Review<'a> {
    /// The PSBT under review, the replacement.
    pub open: &'a Psbt,
    /// Whether it came as version 2.
    pub open_v2: bool,
    /// Its inspection.
    pub inspection: &'a Inspection,
    /// The files of Files, Inbox then Outbox, with the bytes of PSBTs and finished
    /// transactions only.
    pub files: &'a [Held<'a>],
    /// The fingerprints of the keys held.
    pub loaded: &'a [Fingerprint],
}

/// Costs a PSBT read and what `inspect` costs for each other file that counts, and, for a
/// finished transaction, what `amounts_in` costs. The review's results, one per other
/// transaction in `files`, each with the original taken from its file and the PSBT under
/// review (`open`, with its `inspection` and whether it came as version 2) as the
/// replacement. A file that does not read, or to which §3.1 gives no result, has none. Each
/// other file is inspected once. `loaded` is the fingerprints of the keys held; `inspect` is
/// the session's inspection; `amounts_in` gives the outputs a finished transaction spends,
/// where the session knows them.
pub fn judge_others(
    c: &Compute,
    review: &Review<'_>,
    mut inspect: impl FnMut(&Psbt) -> Inspection,
    mut amounts_in: impl FnMut(&Transaction) -> Vec<Option<TxOut>>,
) -> Vec<Other> {
    let Review {
        open,
        open_v2,
        inspection,
        files,
        loaded,
    } = *review;
    let txid = open.unsigned_tx().compute_txid();
    let mut spent: Vec<OutPoint> = open
        .unsigned_tx()
        .input
        .iter()
        .map(|i| i.previous_output)
        .collect();
    spent.sort();
    let replacement = Side {
        psbt: open,
        inspection,
        psbt_version: Some(if open_v2 { 2 } else { 0 }),
    };
    let mut out = Vec::new();
    for (index, id) in counting(files, txid, &spent) {
        let Some(file) = files.get(index) else {
            continue;
        };
        let Some((mut psbt, version)) = original_of(c, file, &mut amounts_in) else {
            continue;
        };
        if version.is_none() {
            bump::fill_amounts(&mut psbt, open);
        }
        let seen = inspect(&psbt);
        let original = Side {
            psbt: &psbt,
            inspection: &seen,
            psbt_version: version,
        };
        let Some(b) = bump::judge(original, replacement, loaded) else {
            continue;
        };
        out.push(Other {
            index,
            name: Text::of(file.name),
            txid: id,
            outcome: b.result,
            bump: b,
        });
    }
    out
}

/// Costs a PSBT read. The file as a PSBT, with its version (`None` for a finished
/// transaction).
fn original_of(
    c: &Compute,
    file: &Held<'_>,
    amounts_in: &mut impl FnMut(&Transaction) -> Vec<Option<TxOut>>,
) -> Option<(Psbt, Option<u8>)> {
    match file.kind {
        Kind::Psbt(bytes) => {
            let (psbt, v2) = Psbt::read_kept(c, bytes)?;
            Some((psbt, Some(if v2.is_some() { 2 } else { 0 })))
        }
        Kind::Transaction(bytes) => {
            let tx = faraday_psbt::transaction::read_raw(bytes)?;
            let prevouts = amounts_in(&tx);
            let psbt = raw_as_psbt(c, bytes, &prevouts)?;
            Some((psbt, None))
        }
        Kind::Other => None,
    }
}

/// Costs a PSBT parse. A raw transaction as a PSBT whose inputs are final with the
/// transaction's own `scriptSig`s and witnesses, each with the output it spends where
/// `prevouts` states it: what `faraday_psbt::verify` reads a finalized input from. `None`
/// where the bytes are no transaction.
pub fn raw_as_psbt(c: &Compute, bytes: &[u8], prevouts: &[Option<TxOut>]) -> Option<Psbt> {
    let tx = faraday_psbt::transaction::read_raw(bytes)?;
    let (wrapped, _) = faraday_psbt::transaction::wrap_raw(bytes)?;
    let mut psbt = Psbt::parse_bytes(c, &wrapped).ok()?;
    for (i, (input, txin)) in psbt
        .inner_mut()
        .inputs
        .iter_mut()
        .zip(&tx.input)
        .enumerate()
    {
        if !txin.script_sig.is_empty() {
            input.final_script_sig = Some(txin.script_sig.clone());
        }
        if !txin.witness.is_empty() {
            input.final_script_witness = Some(txin.witness.clone());
        }
        input.witness_utxo = prevouts.get(i).cloned().flatten();
    }
    Some(psbt)
}
