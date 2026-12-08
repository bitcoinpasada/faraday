//! One side of Check a signer and the files its cards list (`docs/SIGNER-CHECK.md` §3, §11.1,
//! §11.3). Everything here is public data: a PSBT or a finished transaction, its id, the outpoints
//! it spends and how many signatures it carries.

use faraday_bip::bitcoin::{OutPoint, Txid};
use faraday_crypto::work::Compute;
use faraday_kernel::{FileId, Public, plain_at_lock};
use faraday_nonce_check::{Held, Kind as HeldKind, counting};
use faraday_psbt::Psbt;
use faraday_text::Text;

/// The two cards that take a PSBT or a finished transaction.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Slot {
    /// The PSBT that went to the device, or an original.
    Sent,
    /// The PSBT that came back, or a replacement.
    Returned,
}

/// Where a side came from: a file of Files, or a scan.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Origin {
    File,
    Scanned,
}

/// One side of the check: the file as the person has it, its version 0 form and its name.
pub(crate) struct Side {
    /// For a PSBT, its bytes as the person has them ([`raw_bytes`]: raw, base64 decoded where
    /// the file is text), which `signer::check` reads; for a finished transaction, as Files holds
    /// them (raw or hex), never through `raw_bytes`, since hex text can also decode as base64.
    pub bytes: Vec<u8>,
    /// Its version 0 form (a version 2 file through `PsbtV2::to_v0`; for a finished
    /// transaction, the PSBT form of what it carries).
    pub psbt: Psbt,
    /// The PSBT's own version, 0 or 2; `None` for a finished transaction.
    pub version: Option<u8>,
    /// The file's name, or "Scanned".
    pub name: Text,
    pub origin: Origin,
    /// Files holds no file of this name with these bytes any more: the copy and its result are
    /// kept, and Your choices says so. Worked out whenever Files changes (`SignerFlow::notice`).
    pub differs: bool,
    /// Its unsigned transaction.
    pub txid: Txid,
    /// The outpoints it spends, sorted.
    pub outpoints: Vec<OutPoint>,
}

/// Costs a PSBT read, or a transaction read and a PSBT parse. A file's bytes read as a PSBT of
/// version 0 or 2, raw or base64, or else as a finished transaction, raw or hex, with its
/// version (`None` for a finished transaction) and the bytes the check keeps. `None` where they
/// are neither (`compare_not_a_transaction`).
fn read(c: &Compute, bytes: &[u8]) -> Option<(Psbt, Option<u8>, Vec<u8>)> {
    if let Some((psbt, v2)) = Psbt::read_kept(c, bytes) {
        let version = Some(if v2.is_some() { 2 } else { 0 });
        return Some((psbt, version, raw_bytes(bytes)));
    }
    let psbt = faraday_nonce_check::raw_as_psbt(c, bytes, &[])?;
    Some((psbt, None, bytes.to_vec()))
}

/// The outpoints a PSBT's unsigned transaction spends, sorted.
fn spent(psbt: &Psbt) -> Vec<OutPoint> {
    let mut spent: Vec<OutPoint> = psbt
        .unsigned_tx()
        .input
        .iter()
        .map(|i| i.previous_output)
        .collect();
    spent.sort();
    spent
}

impl Side {
    /// Costs what [`read`] costs. The side `bytes` make, named `name`; `None` where they are no
    /// PSBT and no transaction.
    pub(crate) fn of(c: &Compute, bytes: &[u8], name: Text, origin: Origin) -> Option<Side> {
        let (psbt, version, kept) = read(c, bytes)?;
        Some(Side {
            outpoints: spent(&psbt),
            txid: psbt.unsigned_tx().compute_txid(),
            bytes: kept,
            psbt,
            version,
            name,
            origin,
            differs: false,
        })
    }

    /// Whether `file` is this side's file: the same name and the same bytes.
    pub(crate) fn is(&self, file: &Seen) -> bool {
        self.origin == Origin::File
            && file.name == self.name
            && same_bytes(&file.bytes, &self.bytes)
    }
}

/// A PSBT or a finished transaction in Files, as the cards list it: read once when the flow
/// opened or when the file came in, so drawing reads what it counts.
pub(crate) struct Seen {
    pub id: FileId,
    pub name: Text,
    /// The file's bytes as Files holds them.
    pub bytes: Vec<u8>,
    /// The signatures a PSBT carries (partial, taproot key and script, and final fields);
    /// `None` for a finished transaction.
    pub sigs: Option<usize>,
    /// Its unsigned transaction.
    pub txid: Txid,
    /// The outpoints it spends, sorted.
    pub outpoints: Vec<OutPoint>,
    /// The PSBT itself, kept for a finished transaction's amounts (`docs/COMPARE.md` §2.2);
    /// `None` for a finished transaction.
    pub psbt: Option<Psbt>,
}

impl Seen {
    /// Costs what [`read`] costs and a classification per input. The file as the lists read
    /// it; `None` where it is no PSBT and no transaction.
    pub(crate) fn of(c: &Compute, id: FileId, name: Text, bytes: &[u8]) -> Option<Seen> {
        let (psbt, version, _) = read(c, bytes)?;
        let sigs = version.map(|_| faraday_psbt::verify::count_signatures(&psbt));
        let txid = psbt.unsigned_tx().compute_txid();
        let outpoints = spent(&psbt);
        Some(Seen {
            id,
            name,
            bytes: bytes.to_vec(),
            sigs,
            txid,
            outpoints,
            psbt: version.map(|_| psbt),
        })
    }
}

// A PSBT or a transaction is public data; a lock drops each with the `Option` or `Vec` that holds
// it.
plain_at_lock!(Side, Seen);

/// Costs a base64 decode for a text file. The file's bytes as the person has them: raw, base64
/// decoded where the file is text.
pub(crate) fn raw_bytes(bytes: &[u8]) -> Vec<u8> {
    if bytes.starts_with(b"psbt\xff") {
        return bytes.to_vec();
    }
    core::str::from_utf8(bytes)
        .ok()
        .and_then(|t| faraday_bip::base64::decode(t.trim()).ok())
        .map_or_else(|| bytes.to_vec(), |b| b.to_vec())
}

/// Costs a base64 decode for a text file whose size allows the same. Whether a file's bytes
/// `held` are the `kept` bytes of [`raw_bytes`] (or the same bytes).
pub(crate) fn same_bytes(held: &[u8], kept: &[u8]) -> bool {
    if held == kept {
        return true;
    }
    if held.starts_with(b"psbt\xff") {
        return false;
    }
    // Base64 of n characters decodes to at most n / 4 * 3 bytes and at least two fewer.
    let n = held.trim_ascii().len();
    if kept.len() > n / 4 * 3 || kept.len() + 2 < n / 4 * 3 {
        return false;
    }
    raw_bytes(held) == kept
}

/// The default of `docs/SIGNER-CHECK.md` §3, "Which is which": exactly one unsigned transaction
/// in Files has more than one PSBT, it has exactly two, and their signature counts differ. The
/// places in `files` of Sent (fewer) and Returned.
pub(crate) fn default_pair(files: &[Seen]) -> Option<(usize, usize)> {
    let mut found: Option<(usize, usize)> = None;
    for (a, fa) in files.iter().enumerate() {
        if fa.sigs.is_none() {
            continue;
        }
        let group: Vec<usize> = (0..files.len())
            .filter(|n| files[*n].sigs.is_some() && files[*n].txid == fa.txid)
            .collect();
        if group.len() < 2 || group[0] != a {
            continue;
        }
        // A second transaction with several PSBTs, or three of one, leaves no default.
        if found.is_some() || group.len() != 2 {
            return None;
        }
        found = Some((group[0], group[1]));
    }
    let (a, b) = found?;
    match files[a].sigs.cmp(&files[b].sigs) {
        core::cmp::Ordering::Less => Some((a, b)),
        core::cmp::Ordering::Greater => Some((b, a)),
        core::cmp::Ordering::Equal => None,
    }
}

/// Sent for Files' ⋮ **Check a signer** on the file at `returned` (`docs/SIGNER-CHECK.md` §3,
/// From Files; §11.2): the one other PSBT of its unsigned transaction with fewer signatures,
/// else the one file of another unsigned transaction that spends an input of it, counted as
/// `docs/COMPARE.md` §4.1 counts; else none, and the Sent card is open.
pub(crate) fn sent_for(files: &[Seen], returned: usize) -> Option<usize> {
    let r = files.get(returned)?;
    let fewer: Vec<usize> = files
        .iter()
        .enumerate()
        .filter(|(n, f)| {
            *n != returned
                && f.txid == r.txid
                && matches!((f.sigs, r.sigs), (Some(a), Some(b)) if a < b)
        })
        .map(|(n, _)| n)
        .collect();
    if let [one] = fewer.as_slice() {
        return Some(*one);
    }
    let held: Vec<Held<'_>> = files
        .iter()
        .map(|f| Held {
            name: f.name.as_str(),
            kind: match f.sigs {
                Some(_) => HeldKind::Psbt(&f.bytes),
                None => HeldKind::Transaction(&f.bytes),
            },
            outpoints: &f.outpoints,
            unsigned_txid: Some(f.txid),
        })
        .collect();
    match counting(&held, r.txid, &r.outpoints).as_slice() {
        [(one, _)] => Some(*one),
        _ => None,
    }
}

/// The rows of the card for `slot`, as places in `files`: first the files that spend an input
/// of the other card's side, those of its own unsigned transaction first; then, under "Other
/// transactions", the rest. The other card's file is not listed. With no other side, every file
/// in the first list.
pub(crate) fn rows(files: &[Seen], other: Option<&Side>) -> (Vec<usize>, Vec<usize>) {
    let Some(s) = other else {
        return ((0..files.len()).collect(), Vec::new());
    };
    let (mut own, mut spends, mut rest) = (Vec::new(), Vec::new(), Vec::new());
    for (n, f) in files.iter().enumerate() {
        if s.is(f) {
            continue;
        }
        if f.txid == s.txid {
            own.push(n);
        } else if faraday_nonce_check::shares(&f.outpoints, &s.outpoints) {
            spends.push(n);
        } else {
            rest.push(n);
        }
    }
    own.extend(spends);
    (own, rest)
}
