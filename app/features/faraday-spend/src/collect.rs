//! Collecting another device's signatures into the spend, and the refusals of a file that states
//! something false (`main`'s `Spending::collect`, `file_lies`, `keep_own_over_file`, `settle_finals`,
//! `file_witness_refusal`, `refusal_of`).

use faraday_bip::bitcoin::Transaction;
use faraday_bip::bitcoin::consensus::encode::serialize_hex;
use faraday_bip::keys::Fingerprint;
use faraday_kernel::Ctx;
use faraday_port::Text;
use faraday_psbt::Psbt;

use crate::held::Held;
use crate::problem::Cause;
use crate::read::read_psbt;
use crate::spend::Spending;

impl Spending {
    /// Costs what [`Spending::collect`] costs. Takes a finished transaction as the previous
    /// transaction of every input that spends it (WALLETS 3.3): the bytes are made a copy of
    /// this spend's unsigned transaction that states only that previous transaction, and merged
    /// as any other file is, so a transaction of another id is kept by no input, one that
    /// contradicts a stated output is refused naming the input (`Cause::PrevDisagree`), and
    /// nothing is written but what the hash proves. The copy asks each input's own sighash, so
    /// the comparison of sighash fields holds. A transaction no input spends is refused.
    pub(crate) fn previous(
        &mut self,
        cx: &Ctx<'_>,
        held: &Held<'_>,
        bytes: &[u8],
        source: &str,
    ) -> Result<Vec<Fingerprint>, Cause> {
        let Some(previous) = faraday_psbt::transaction::read_raw(bytes) else {
            return Err(Cause::PreviousNotSpent(source.into()));
        };
        let txid = previous.compute_txid();
        let mut copy =
            faraday_bip::bitcoin::Psbt::from_unsigned_tx(self.psbt.inner().unsigned_tx.clone())
                .map_err(|e| Cause::CannotCombine(e.to_string()))?;
        let mut spent = false;
        for ((input, txin), own) in copy
            .inputs
            .iter_mut()
            .zip(&self.psbt.inner().unsigned_tx.input)
            .zip(&self.psbt.inner().inputs)
        {
            // The raw transaction states no sighash: the copy asks what the spend asks.
            input.sighash_type = own.sighash_type;
            if txin.previous_output.txid == txid
                && previous.output.len() > txin.previous_output.vout as usize
            {
                input.non_witness_utxo = Some(previous.clone());
                spent = true;
            }
        }
        if !spent {
            return Err(Cause::PreviousNotSpent(source.into()));
        }
        self.collect(cx, held, &copy.serialize(), source)
    }

    /// Costs what `read_psbt`, `signers` and `inspect` cost, what
    /// [`Spending::refused`] costs for the file read, and what
    /// `keep_own_over_file` costs per input. Adds the
    /// signatures another device put on a copy of this transaction. A PSBT
    /// for any other transaction is refused, never merged, and so is one
    /// that asks another sighash of an input, or carries a signature made
    /// under a sighash other than the one the input asks for: a good
    /// signature that answers another question. Returns the fingerprints
    /// it added.
    pub(crate) fn collect(
        &mut self,
        cx: &Ctx<'_>,
        held: &Held<'_>,
        bytes: &[u8],
        source: &str,
    ) -> Result<Vec<Fingerprint>, Cause> {
        let other = (read_psbt(cx, bytes)).ok_or(Cause::NotAPsbt)?;
        if other.unsigned_tx().compute_txid() != self.txid {
            return Err(Cause::OtherTransaction(source.into()));
        }
        // An input's sighash field: none written, SIGHASH_ALL and taproot's
        // DEFAULT ask the same.
        let asked = |t: Option<faraday_bip::bitcoin::psbt::PsbtSighashType>| {
            t.map(|t| t.to_u32()).filter(|&n| n > 1)
        };
        let asks_other = other
            .inner()
            .inputs
            .iter()
            .zip(&self.psbt.inner().inputs)
            .any(|(o, s)| asked(o.sighash_type) != asked(s.sighash_type));
        if asks_other {
            return Err(Cause::SighashFieldOther(source.into()));
        }
        // The incoming file on its own, so a failing witness in it, and
        // none in the spend's own PSBT, is what it is blamed for.
        if let Some(why) = file_witness_refusal(other.inner(), source) {
            return Err(why);
        }
        // An own input still unread is left to the merged PSBT below: the
        // file may state the output it spends.
        if let Some(i) = (0..self.psbt.inner().inputs.len())
            .find(|i| faraday_psbt::verify::witness_shape_mismatch(self.psbt.inner(), *i))
        {
            return Err(Cause::WitnessMismatch(i));
        }
        // A file that lies is refused and named, whatever the spend's own
        // copy holds: an input of it that states something false on its
        // own, or a `witness_utxo` that differs from the output of a
        // previous transaction of the right txid the spend holds. The
        // spend's own PSBT stays as it was.
        if let Some((i, bare)) = file_lies(self.psbt.inner(), other.inner()) {
            let source = String::from(source);
            return Err(if bare {
                Cause::OutputsDiffer(source, i)
            } else {
                Cause::FileStatesFalse(source, i)
            });
        }
        let before = self.counted(cx, held, None);
        let mut merged = self.psbt.inner().clone();
        let incoming = other.into_inner();
        let file_inputs = incoming.inputs.clone();
        // `Input::combine` drops one of `non_witness_utxo` and
        // `witness_utxo` where it takes the other, which would let a file
        // replace the previous transaction by an amount of its own, or
        // hide a disagreement. Both are kept, own first, except that a
        // previous transaction of the right txid beats one of another txid
        // from either side, its hash proving it; a bare `witness_utxo`
        // proves nothing and repairs nothing. An input that then states
        // something false is refused below.
        let stated: Vec<_> = merged
            .inputs
            .iter()
            .zip(&incoming.inputs)
            .zip(&merged.unsigned_tx.input)
            .map(|((own, file), txin)| {
                let right = |t: &&Transaction| t.compute_txid() == txin.previous_output.txid;
                let prev = match (&own.non_witness_utxo, &file.non_witness_utxo) {
                    (Some(a), _) if right(&a) => Some(a.clone()),
                    (_, Some(b)) if right(&b) => Some(b.clone()),
                    (a, b) => a.clone().or_else(|| b.clone()),
                };
                (
                    prev,
                    own.witness_utxo
                        .clone()
                        .or_else(|| file.witness_utxo.clone()),
                )
            })
            .collect();
        let own_false: Vec<bool> = (0..merged.inputs.len())
            .map(|i| faraday_psbt::verify::states_false(&merged, i))
            .collect();
        // The spend's own inputs as they were: what a file brings for a
        // script not run must not replace what the spend holds.
        let own_inputs = merged.inputs.clone();
        merged
            .combine(incoming)
            .map_err(|e| Cause::CannotCombine(e.to_string()))?;
        for (input, (prev, witness)) in merged.inputs.iter_mut().zip(stated) {
            input.non_witness_utxo = prev;
            input.witness_utxo = witness;
        }
        keep_own_over_file(&mut merged, &own_inputs, &file_inputs)
            .map_err(|c| c.refusal(source))?;
        // What is left of a false statement after the merge is the spend's
        // own: a file that lies was refused above, so this is an amount
        // of the spend's own that the honest file's previous transaction
        // contradicts. The reason is the spend's, naming no file, and the
        // spend's own PSBT stays as it was.
        if let Some(i) = (0..merged.inputs.len())
            .find(|&i| !own_false[i] && faraday_psbt::verify::states_false(&merged, i))
        {
            return Err(Cause::PrevDisagree(i));
        }
        // `combine` keeps the fields it has no type for, MuSig2's among them.
        let merged = Psbt::from(merged);
        // A final input that cannot stand, rows or none, is no signing: the
        // spend's own PSBT holding one blames no file.
        match refusal_of(merged.inner()) {
            Some(FinalRefusal::Signature(_)) => return Err(Cause::BadSignature(source.into())),
            Some(FinalRefusal::Other(why)) => return Err(why),
            None => {}
        }
        let inspection = held.inspect(cx, &merged);
        if inspection
            .present_signatures()
            .any(|s| s.verdict.is_invalid())
        {
            return Err(Cause::BadSignature(source.into()));
        }
        if inspection
            .warnings
            .iter()
            .any(|w| matches!(w.kind, faraday_psbt::WarningKind::SighashMismatch { .. }))
        {
            return Err(Cause::SighashOther(source.into()));
        }
        self.psbt = merged;
        let added: Vec<Fingerprint> = (self.counted(cx, held, Some(&inspection)))
            .into_iter()
            .filter(|fp| !before.contains(fp))
            .collect();
        for fp in &added {
            self.collected.push((*fp, Text::of(source)));
        }
        Ok(added)
    }

    /// Costs a classify per input, final or not, a tweak per final taproot
    /// witness and, per final input, the interpreter's signature checks
    /// (a taproot leaf's over the annex-aware message) and up to 201
    /// signature verifications, each against the keys of its script
    /// (`faraday_psbt::verify::final_invalid`; an input over consensus's
    /// limits verifies none). Why no transaction is finished from `psbt`: its
    /// first input whose finalized `scriptSig` or witness does not match
    /// its output, that
    /// states an output its previous transaction does not, that is final
    /// with an output that cannot be read, or whose previous transaction
    /// is not the one it spends or lacks the output, final or not. A PSBT
    /// read with one reaches `finish` without `collect`. Drawing reads
    /// `SpendState::refused`, kept from this, and not this.
    pub fn refused(&self) -> Option<Cause> {
        refusal_of(self.psbt.inner()).map(FinalRefusal::cause)
    }

    /// Costs what [`Spending::refused`] costs, and a finalize of a copy.
    /// Finishes the transaction when it has enough signatures.
    pub fn finish(&mut self) -> Result<(), Cause> {
        if self.nonce_hold {
            return Err(Cause::NonceHeld);
        }
        if let Some(why) = self.refused() {
            return Err(why);
        }
        let mut copy = self.psbt.clone();
        match faraday_psbt::finalize(&mut copy) {
            Ok(Some(tx)) => {
                self.finished = Some(crate::spend::Finished::of(tx));
                Ok(())
            }
            Ok(None) => Err(Cause::NotEnoughSignatures),
            Err(e) => Err(Cause::Sign(e)),
        }
    }

    /// Why the transaction cannot be finished yet, when it cannot.
    /// `refused` is what [`Spending::refused`] said for this PSBT, kept where
    /// the spend changes (`SpendState::refused`): a lookup, and costly
    /// work of the finalize of a copy.
    pub fn finish_reason(&self, refused: Option<&Cause>) -> Option<Cause> {
        if self.nonce_hold {
            return Some(Cause::NonceHeld);
        }
        if let Some(why) = refused {
            return Some(why.clone());
        }
        let mut copy = self.psbt.clone();
        match faraday_psbt::finalize(&mut copy) {
            Ok(Some(_)) => None,
            Ok(None) => Some(Cause::ScriptUnsatisfied),
            Err(e) => Some(Cause::Sign(e)),
        }
    }

    /// The finished transaction as hex.
    pub fn finished_hex(&self) -> Option<Text> {
        self.finished
            .as_ref()
            .map(|f| Text::of(&serialize_hex(&f.tx)))
    }
}

/// Costs a classify per input. The first input of `file` that lies to the
/// spend `own`, whatever `own` holds there, and whether it is a bare
/// `witness_utxo` that differs (`true`): it states something false on
/// its own, or its `witness_utxo` differs from the output of a previous
/// transaction of the right txid that `own` holds, or from the
/// `witness_utxo` `own` states where neither side holds a previous
/// transaction of the right txid (a bare one proves nothing: the spend
/// keeps its value and the file is refused, neither proven).
pub(crate) fn file_lies(
    own: &faraday_bip::bitcoin::Psbt,
    file: &faraday_bip::bitcoin::Psbt,
) -> Option<(usize, bool)> {
    (0..file.inputs.len().min(own.inputs.len())).find_map(|i| {
        let txin = &own.unsigned_tx.input[i];
        // A previous transaction of the right txid proves the output.
        let proven = |p: &faraday_bip::bitcoin::Psbt| {
            p.inputs[i]
                .non_witness_utxo
                .as_ref()
                .is_some_and(|t| t.compute_txid() == txin.previous_output.txid)
        };
        let own_output = own.inputs[i]
            .non_witness_utxo
            .as_ref()
            .filter(|t| t.compute_txid() == txin.previous_output.txid)
            .and_then(|t| t.output.get(txin.previous_output.vout as usize));
        if faraday_psbt::verify::states_false(file, i)
            || matches!(
                (own_output, &file.inputs[i].witness_utxo),
                (Some(o), Some(w)) if o != w
            )
        {
            return Some((i, false));
        }
        (!proven(own)
            && !proven(file)
            && matches!(
                (&own.inputs[i].witness_utxo, &file.inputs[i].witness_utxo),
                (Some(o), Some(w)) if o != w
            ))
        .then_some((i, true))
    })
}

/// Where `keep_own_over_file` finds the spend and a file at odds with no
/// way to tell which is right: the input.
enum Conflict {
    /// Two different final witnesses, neither one the device can judge true.
    Finals(usize),
    /// A file's row for a key and leaf that the spend lacks or holds
    /// differently, with no output stated by either.
    Rows(usize),
    /// Two different scripts for one control block, with no output stated.
    Scripts(usize),
    /// The spend's own statement of the output is false (a previous
    /// transaction of another txid, or without the output): that is the
    /// reason, not that no output is stated.
    False(usize),
}

/// The refusal for input `i` where no output is read: the spend's own false
/// statement of one when it makes one, else `otherwise`.
fn no_output(merged: &faraday_bip::bitcoin::Psbt, i: usize, otherwise: Conflict) -> Conflict {
    if faraday_psbt::verify::states_false(merged, i) {
        Conflict::False(i)
    } else {
        otherwise
    }
}

/// Costs, per input, a comparison of the file's rows and entries with the
/// spend's; where the spend's rows differ from the merged file's and an
/// output is read, two `script_row_verdicts` (a copy of the file, a classify, a signature
/// check per row, a control block check per script entry, and per row a
/// read of its leaf's script); a `tap_entry_commits` (a control block
/// check) per differing script entry, each a classify of the whole PSBT;
/// and, for an input with a final, a `settle_finals` and a classify, a
/// finalize of a copy of the whole file. After a merge, what the spend keeps of its own over what a
/// file brought: a `tap_scripts` entry that commits to the output, over a
/// file's entry of the same control block that does not; an own partial
/// Schnorr row over the file's row for the same key and leaf where the
/// file's reads not checked and the own does not read wrong; a final
/// witness the output judges true (a run leaf, the key path), over one for a
/// script not run, whichever came first; and, on an input whose final
/// witness is for a script not run, no final witness at all where the rows
/// the input holds finish it (from the spend or from any file, in any
/// order). A file's row that reads wrong is not saved here: it is refused
/// after. Where the two differ and the device cannot judge between them,
/// the merge is refused in either order: two different rows for one key and
/// leaf, or two different scripts for one control block, with no output
/// stated on either side; two different finals for scripts not run, or with
/// no output to read them against.
fn keep_own_over_file(
    merged: &mut faraday_bip::bitcoin::Psbt,
    own_inputs: &[faraday_bip::bitcoin::psbt::Input],
    file_inputs: &[faraday_bip::bitcoin::psbt::Input],
) -> Result<(), Conflict> {
    use faraday_psbt::verify::{
        Verdict, not_evaluated, script_row_verdicts, spent_output_of, tap_entry_commits,
    };
    for (i, own) in own_inputs.iter().enumerate() {
        let file = file_inputs.get(i);
        let output_read = spent_output_of(merged, i).is_some();
        for (control, entry) in &own.tap_scripts {
            if merged.inputs[i].tap_scripts.get(control) == Some(entry) {
                continue;
            }
            if !output_read {
                return Err(no_output(merged, i, Conflict::Scripts(i)));
            }
            let (script, version) = entry;
            let kept = tap_entry_commits(merged, i, control, script, *version);
            let replaced = merged.inputs[i]
                .tap_scripts
                .get(control)
                .is_some_and(|(s, v)| tap_entry_commits(merged, i, control, s, *v));
            if kept && !replaced {
                merged.inputs[i]
                    .tap_scripts
                    .insert(control.clone(), entry.clone());
            }
        }
        // With no output stated by either side a file's row cannot be
        // checked, and one the spend lacks or holds differently is refused;
        // a row equal to the spend's is no new row.
        if !output_read
            && file.is_some_and(|f| {
                f.tap_script_sigs
                    .iter()
                    .any(|(k, v)| own.tap_script_sigs.get(k) != Some(v))
            })
        {
            return Err(no_output(merged, i, Conflict::Rows(i)));
        }
        // The own rows the file's differ from, read together.
        let differ: Vec<_> = own
            .tap_script_sigs
            .iter()
            .filter(|(k, mine)| merged.inputs[i].tap_script_sigs.get(k) != Some(mine))
            .collect();
        if output_read && !differ.is_empty() {
            let theirs = script_row_verdicts(merged, i);
            let mut swapped = Vec::new();
            for (&(key, leaf), &mine) in differ {
                let unchecked = theirs
                    .iter()
                    .any(|(k, l, v)| *k == key && *l == leaf && matches!(v, Verdict::Unchecked(_)));
                if unchecked {
                    let file_row = merged.inputs[i].tap_script_sigs.insert((key, leaf), mine);
                    swapped.push(((key, leaf), file_row));
                }
            }
            if !swapped.is_empty() {
                let ours = script_row_verdicts(merged, i);
                for (k, file_row) in swapped {
                    let wrong = ours
                        .iter()
                        .any(|(key, leaf, v)| (*key, *leaf) == k && v.is_invalid());
                    if let Some(row) = file_row
                        && wrong
                    {
                        merged.inputs[i].tap_script_sigs.insert(k, row);
                    }
                }
            }
        }
        if let Some(file) = file {
            settle_finals(merged, own, file, i, output_read)?;
        }
        if has_final(&merged.inputs[i]) && not_evaluated(merged, i) {
            let sig = merged.inputs[i].final_script_sig.take();
            let witness = merged.inputs[i].final_script_witness.take();
            if !faraday_psbt::input_finishes(merged, i) {
                merged.inputs[i].final_script_sig = sig;
                merged.inputs[i].final_script_witness = witness;
            }
        }
    }
    Ok(())
}

/// Costs a classify of the input twice, and, where two scripts are not
/// run, a copy of the whole file and the finalizer's work on the input
/// (`input_finishes`). Where the spend
/// and a file hold different finals for input `i`: the one the output
/// judges true over one for a script not run; two scripts not run, or no
/// output to read them against, refused unless the rows finish.
fn settle_finals(
    merged: &mut faraday_bip::bitcoin::Psbt,
    own: &faraday_bip::bitcoin::psbt::Input,
    file: &faraday_bip::bitcoin::psbt::Input,
    i: usize,
    output_read: bool,
) -> Result<(), Conflict> {
    use faraday_psbt::verify::not_evaluated;
    if !(differ_final(&own.final_script_witness, &file.final_script_witness)
        || differ_final(&own.final_script_sig, &file.final_script_sig))
    {
        return Ok(());
    }
    if !output_read {
        return Err(no_output(merged, i, Conflict::Finals(i)));
    }
    // Each final as the input would read it with that one in place: put in
    // the input for the one read and taken out again.
    let mut with = |first: &faraday_bip::bitcoin::psbt::Input,
                    second: &faraday_bip::bitcoin::psbt::Input| {
        let held = (
            merged.inputs[i].final_script_sig.take(),
            merged.inputs[i].final_script_witness.take(),
        );
        let placed = (
            first
                .final_script_sig
                .clone()
                .or_else(|| second.final_script_sig.clone()),
            first
                .final_script_witness
                .clone()
                .or_else(|| second.final_script_witness.clone()),
        );
        merged.inputs[i].final_script_sig = placed.0;
        merged.inputs[i].final_script_witness = placed.1;
        let unread = not_evaluated(merged, i);
        let placed = (
            merged.inputs[i].final_script_sig.take(),
            merged.inputs[i].final_script_witness.take(),
        );
        merged.inputs[i].final_script_sig = held.0;
        merged.inputs[i].final_script_witness = held.1;
        (unread, placed)
    };
    let ((mine, _), (theirs, theirs_fields)) = (with(own, file), with(file, own));
    match (mine, theirs) {
        // The file's final is one the output judges: it stands over a
        // script not run.
        (true, false) => {
            merged.inputs[i].final_script_sig = theirs_fields.0;
            merged.inputs[i].final_script_witness = theirs_fields.1;
        }
        // Two scripts not run: rows that finish beat both, else neither
        // can be checked.
        (true, true) => {
            let held = (
                merged.inputs[i].final_script_sig.take(),
                merged.inputs[i].final_script_witness.take(),
            );
            let finishes = faraday_psbt::input_finishes(merged, i);
            merged.inputs[i].final_script_sig = held.0;
            merged.inputs[i].final_script_witness = held.1;
            if !finishes {
                return Err(Conflict::Finals(i));
            }
        }
        _ => {}
    }
    Ok(())
}

/// Whether the spend and a file each hold a value for one final field and
/// the two are not the same.
fn differ_final<T: PartialEq>(own: &Option<T>, file: &Option<T>) -> bool {
    matches!((own, file), (Some(a), Some(b)) if a != b)
}

impl Conflict {
    /// The refusal of the file `source`: the spend and it differ, and it is
    /// not said to be the one that is wrong.
    fn refusal(self, source: &str) -> Cause {
        let source = String::from(source);
        match self {
            Conflict::Finals(i) => Cause::FinalsDiffer(source, i),
            Conflict::Rows(i) => Cause::SignatureUnchecked(source, i),
            Conflict::Scripts(i) => Cause::ScriptsDiffer(source, i),
            Conflict::False(i) => Cause::PrevDisagree(i),
        }
    }
}

/// Whether an input holds a final scriptSig or witness.
fn has_final(input: &faraday_bip::bitcoin::psbt::Input) -> bool {
    input.final_script_sig.is_some() || input.final_script_witness.is_some()
}

/// Why a cosigner's file is refused for a final input that fails its
/// output: a signature the output refuses names the file as a bad
/// signature does; any other fault is the input's.
fn file_witness_refusal(file: &faraday_bip::bitcoin::Psbt, source: &str) -> Option<Cause> {
    use faraday_psbt::verify::{final_signature_wrong, witness_mismatch, witness_shape_mismatch};
    let i = (0..file.inputs.len()).find(|i| witness_mismatch(file, *i))?;
    if witness_shape_mismatch(file, i) {
        return Some(Cause::WitnessMismatch(i));
    }
    if final_signature_wrong(file, i) {
        return Some(Cause::BadSignature(source.into()));
    }
    Some(Cause::FinalSignatureRefused(i))
}

/// Costs a copy of the whole file for the signature checks of every input
/// (once), a few classifies per input and a tweak per final taproot
/// witness, and for each final input a signature check per row and the
/// interpreter's run. Why
/// nothing finished is made from `psbt`: the first input, in order, with
/// anything to say, and for that input the first of these: its finalized
/// `scriptSig` or witness does not match the output it spends, its `witness_utxo` and
/// previous transaction differ, it is final and its previous output does
/// not read, or its previous transaction is not the one it spends or lacks
/// the output, or one of its final signatures reads Invalid (an ECDSA or a
/// taproot key-path one, or the interpreter refuses a Tap miniscript leaf's)
/// ([`faraday_psbt::verify::final_invalid`]). There is no priority across inputs.
fn refusal_of(psbt: &faraday_bip::bitcoin::Psbt) -> Option<FinalRefusal> {
    // One copy of the file for the signature checks of every input.
    let mut pass: Option<faraday_psbt::verify::Pass> = None;
    (0..psbt.inputs.len()).find_map(|i| {
        let other = |cause: Cause| Some(FinalRefusal::Other(cause));
        // The script refuses the final fields: a signature of the file's
        // where one reads wrong, else the fields alone.
        let fields = |i: usize, pass: &mut Option<faraday_psbt::verify::Pass>| {
            let cause = Cause::FinalSignatureRefused(i);
            if pass
                .get_or_insert_with(|| faraday_psbt::verify::Pass::new(psbt))
                .final_signature_wrong(psbt, i)
            {
                Some(FinalRefusal::Signature(cause))
            } else {
                Some(FinalRefusal::Other(cause))
            }
        };
        if faraday_psbt::verify::witness_shape_mismatch(psbt, i) {
            other(Cause::WitnessMismatch(i))
        } else if faraday_psbt::verify::witness_mismatch(psbt, i) {
            fields(i, &mut pass)
        } else if faraday_psbt::verify::utxos_disagree(psbt, i) {
            other(Cause::PrevDisagree(i))
        } else if faraday_psbt::verify::final_unread(psbt, i) {
            other(Cause::PrevUnread(i))
        } else if faraday_psbt::verify::states_false(psbt, i) {
            other(Cause::PrevFalse(i))
        } else if pass
            .get_or_insert_with(|| faraday_psbt::verify::Pass::new(psbt))
            .final_invalid(psbt, i)
        {
            fields(i, &mut pass)
        } else {
            None
        }
    })
}

/// Why a PSBT's final input cannot stand: a signature the output refuses
/// (`collect` names the file that brings one), or another fault.
enum FinalRefusal {
    Signature(Cause),
    Other(Cause),
}

impl FinalRefusal {
    fn cause(self) -> Cause {
        match self {
            FinalRefusal::Signature(c) | FinalRefusal::Other(c) => c,
        }
    }
}
