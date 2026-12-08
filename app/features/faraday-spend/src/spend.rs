//! The transaction being signed: the PSBT as it stands, what was signed here and what was
//! collected, and the tally of who signed it (`main`'s `wallet::Spending`, `Spending::signing`).

use faraday_bip::bitcoin::Transaction;
use faraday_bip::bitcoin::Txid;
use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::{Ctx, WalletId};
use faraday_port::Text;
use faraday_psbt::verify::Verdict;
use faraday_psbt::{Inspection, Psbt};

use crate::held::Held;
use crate::kind::Kind;

/// One transaction being signed, from the moment it is loaded.
#[derive(Clone)]
pub struct Spending {
    /// The PSBT as it stands: every signature collected so far.
    pub psbt: Psbt,
    /// The file it came from.
    pub source: Text,
    /// The unsigned transaction's id, which every collected copy must share.
    pub txid: Txid,
    /// Keys of this session that signed it here.
    pub signed_here: Vec<Fingerprint>,
    /// The MuSig2 public nonces this device's passes wrote in this
    /// session, for its own keys (round 1 draws and mends): a version 2
    /// file's older nonce for such a key on such an input is replaced by
    /// exactly that value (`PsbtV2::merge_signed_by`).
    pub nonces_written: Vec<faraday_psbt::NonceWritten>,
    /// The MuSig2 partial signatures this device wrote in this session: the
    /// only entries in the file it reads as its own (F220).
    pub wrote: Vec<Written>,
    /// Fingerprints whose signatures arrived from other devices, with the
    /// file each came in.
    pub collected: Vec<(Fingerprint, Text)>,
    /// The finished transaction, once there are enough signatures, with its id and size.
    pub finished: Option<Finished>,
    /// The nonce check refuses the transaction: a nonce used twice in it, or
    /// before on another message in an open vault. Nothing is finished,
    /// saved or shown as a code while it holds ([`Faraday::nonce_spend_sync`]).
    pub nonce_hold: bool,
    /// The PSBT as read when it came as version 2 (BIP-370), `psbt` its
    /// version 0 form (`wallet/v2.rs`). Set as the spend starts, never
    /// changed: `collect` keeps `psbt` of its transaction.
    pub v2: Option<faraday_psbt::v2::PsbtV2>,
    /// The id of the loaded wallet the transaction was last read as
    /// spending from, so that Check is owed again when another wallet
    /// takes its place (`SpendState::keep_fresh`).
    pub wallet_id: Option<WalletId>,
}

/// A finished transaction with its id and virtual size, worked out once where it is finished
/// and only read while drawing (SPEED §1).
#[derive(Clone)]
pub struct Finished {
    /// The transaction.
    pub tx: Transaction,
    /// Its id.
    pub txid: Txid,
    /// Its virtual size, in vbytes.
    pub vsize: usize,
}

impl Finished {
    /// Costs a serialization and a double SHA-256 of `tx`, and its weight. The transaction with
    /// its id and size.
    #[must_use]
    pub fn of(tx: Transaction) -> Finished {
        Finished {
            txid: tx.compute_txid(),
            vsize: tx.vsize(),
            tx,
        }
    }
}

/// A MuSig2 partial signature this device wrote: the input, the
/// participant's key and the partial's bytes, all public.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Written {
    /// The input it is on.
    pub input: usize,
    /// The participant it is for.
    pub participant: faraday_bip::bitcoin::secp256k1::PublicKey,
    /// The partial signature.
    pub partial: faraday_bip::musig::PartialSig,
}

/// What one participant of a MuSig2 wallet is on one open input
/// ([`Spending::signing`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Partial {
    /// The input carries the aggregate signature, verified under the
    /// output key: everyone's.
    Aggregate,
    /// This device wrote the partial signature, and it verifies.
    Here,
    /// A partial signature that verifies is in the file and this device
    /// cannot confirm it: the file's word.
    Word,
    /// A partial signature is in the file and does not verify.
    Fails,
    /// No partial signature is in the file, or this device holds the
    /// participant's secret nonce, which proves any entry false: still to
    /// sign.
    Open,
}

/// The masters of one input, from its participants' [`Partial`]s: a master
/// is only as far along as its worst key (two accounts of one master are
/// two participants).
#[derive(Debug, Clone, Default)]
pub(crate) struct Tally {
    pub(crate) counted: Vec<Fingerprint>,
    pub(crate) to_sign: Vec<Fingerprint>,
    pub(crate) in_file: Vec<Fingerprint>,
    pub(crate) failed: Vec<Fingerprint>,
}

impl Tally {
    pub(crate) fn of(states: &[(Fingerprint, Partial)]) -> Tally {
        let mut t = Tally::default();
        let mut seen: Vec<Fingerprint> = Vec::new();
        for (fp, _) in states {
            if seen.contains(fp) {
                continue;
            }
            seen.push(*fp);
            let own: Vec<Partial> = states
                .iter()
                .filter(|(f, _)| f == fp)
                .map(|(_, p)| *p)
                .collect();
            if own.contains(&Partial::Fails) {
                t.failed.push(*fp);
            }
            if own
                .iter()
                .any(|p| matches!(p, Partial::Open | Partial::Fails))
            {
                t.to_sign.push(*fp);
            } else if own.contains(&Partial::Word) {
                t.in_file.push(*fp);
            } else {
                t.counted.push(*fp);
            }
        }
        t
    }
}

/// What [`Spending::signing`] says of a spend.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Signing {
    /// The masters with a signature counted on every open input.
    pub signers: Vec<Fingerprint>,
    /// The masters still to sign.
    pub to_sign: Vec<Fingerprint>,
    /// The masters whose partial signature is in the file, verifies, and
    /// is not this device's own: the file's word, not counted.
    pub in_file: Vec<Fingerprint>,
    /// The masters, still to sign, with a partial signature in the file
    /// that does not verify.
    pub failed: Vec<Fingerprint>,
}

impl Spending {
    /// Starts a spend from a PSBT file.
    pub fn new(psbt: Psbt, source: &str) -> Spending {
        let txid = psbt.unsigned_tx().compute_txid();
        Spending {
            psbt,
            source: Text::of(source),
            txid,
            signed_here: Vec::new(),
            nonces_written: Vec::new(),
            wrote: Vec::new(),
            collected: Vec::new(),
            finished: None,
            nonce_hold: false,
            v2: None,
            wallet_id: None,
        }
    }

    /// Costs a scan of the inspection's signatures. Whether input `i` carries
    /// the aggregate signature of the MuSig2 wallet's key, verified under
    /// the input's own output key: every participant's.
    fn musig_verified(
        inner: &faraday_bip::bitcoin::Psbt,
        inspection: &Inspection,
        i: usize,
    ) -> bool {
        let output_key = faraday_psbt::verify::spent_output_of(inner, i)
            .filter(|o| o.script_pubkey.is_p2tr())
            .and_then(|o| {
                faraday_bip::bitcoin::secp256k1::XOnlyPublicKey::from_slice(
                    &o.script_pubkey.as_bytes()[2..],
                )
                .ok()
            })
            .map(faraday_psbt::verify::SigKey::Schnorr);
        inner.inputs[i].tap_key_sig.is_some()
            && output_key.is_some()
            && inspection.present_signatures().any(|s| {
                s.input == i
                    && Some(&s.key) == output_key.as_ref()
                    && s.leaf.is_none()
                    && !s.finalized
                    && s.kind == faraday_psbt::SigKind::Schnorr
                    && s.verdict == Verdict::Valid
            })
    }

    /// Costs a BIP-327 `PartialSigVerify` per partial signature of input
    /// `i` and its round's aggregate nonce once
    /// ([`faraday_psbt::musig::verified_partials`]), and a scan of the
    /// inspection's signatures; nothing where the input carries no partial
    /// signature. What each participant of the MuSig2 wallet `w` is on the
    /// open input `i`, by participant key ([`Partial`]): a partial in the
    /// file is the file's word, never proof, because the online side writes
    /// every nonce and so can build one that verifies. Three things prove a
    /// signature: the aggregate verifying, this device having written that
    /// very partial on that input (`wrote`), and this device holding the participant's
    /// secret nonce, which proves any entry for it false.
    fn musig_states(
        &self,
        cx: &Ctx<'_>,
        inspection: &Inspection,
        view: Option<&faraday_psbt::MusigSessionView>,
        policy: &WalletPolicy,
        i: usize,
    ) -> Vec<(Fingerprint, Partial)> {
        let c = cx.compute;
        let keys = policy
            .keys()
            .iter()
            .filter_map(|k| k.fingerprint().map(|fp| (fp, k.xpub().public_key)));
        let inner = self.psbt.inner();
        if Self::musig_verified(inner, inspection, i) {
            return keys.map(|(fp, _)| (fp, Partial::Aggregate)).collect();
        }
        let round = inspection.inputs.get(i).and_then(|x| x.musig.as_ref());
        // The entries the signer and the aggregation read: one per
        // participant, under the form of the aggregate key they prefer.
        let entries = match (inner.inputs.get(i), round) {
            (Some(x), Some(round)) => faraday_psbt::musig::picked_partials(x, round),
            _ => Vec::new(),
        };
        let verified = match round {
            Some(round) if !entries.is_empty() => {
                faraday_psbt::musig::verified_partials(c, &self.psbt, i, round)
            }
            _ => Vec::new(),
        };
        keys.map(|(fp, pk)| {
            let held = view.is_some_and(|v| v.holds(self.txid, i, &pk));
            let entry = entries.iter().find(|(p, _)| *p == pk).map(|(_, v)| *v);
            let state = if held {
                Partial::Open
            } else if verified.contains(&pk) {
                // Here only for the very entry this device wrote.
                let mine = entry.is_some_and(|v| {
                    self.wrote
                        .iter()
                        .any(|w| w.input == i && w.participant == pk && w.partial == v)
                });
                if mine { Partial::Here } else { Partial::Word }
            } else if entry.is_some() {
                Partial::Fails
            } else {
                Partial::Open
            };
            (fp, state)
        })
        .collect()
    }

    /// What a signing leaves on the spend: `psbt` is its PSBT, and the
    /// fingerprints that signed are noted, unless the pass only opened a
    /// MuSig2 round (`nonce_only`: a nonce and no signature). Notes the
    /// partial signatures first, which the signers' lists read.
    pub fn take_signed(
        &mut self,
        psbt: Psbt,
        fps: Vec<Fingerprint>,
        nonces: Vec<faraday_psbt::NonceWritten>,
        nonce_only: bool,
    ) {
        for n in nonces {
            self.nonces_written
                .retain(|w| (w.input, w.participant) != (n.input, n.participant));
            self.nonces_written.push(n);
        }
        if nonce_only {
            self.psbt = psbt;
            return;
        }
        self.note_written(&psbt);
        self.psbt = psbt;
        for fp in fps {
            if !self.signed_here.contains(&fp) {
                self.signed_here.push(fp);
            }
        }
    }

    /// Notes the MuSig2 partial signatures `now` holds that this spend's
    /// PSBT does not hold as they are: what a signing here is about to
    /// write. Call before `now` replaces the PSBT.
    pub(crate) fn note_written(&mut self, now: &Psbt) {
        for (i, input) in now.inner().inputs.iter().enumerate() {
            let old = self
                .psbt
                .inner()
                .inputs
                .get(i)
                .and_then(|x| faraday_psbt::musig::partial_sigs(x).ok())
                .unwrap_or_default();
            for e in faraday_psbt::musig::partial_sigs(input).unwrap_or_default() {
                let known = old.iter().any(|o| {
                    o.participant == e.participant
                        && o.aggregate == e.aggregate
                        && o.value == e.value
                });
                let w = Written {
                    input: i,
                    participant: e.participant,
                    partial: e.value,
                };
                if !known && !self.wrote.contains(&w) {
                    self.wrote.push(w);
                }
            }
        }
    }

    /// Costs what `signers_by` and `wallet_for` cost. Aggregates the
    /// partial signatures of every open input of a MuSig2 wallet that has
    /// one from every participant ([`faraday_psbt::musig::aggregate`]),
    /// whatever key this device holds: the signature is written only when
    /// it verifies under the input's output key. Whether any input gained
    /// its signature.
    pub fn aggregate_musig(&mut self, cx: &Ctx<'_>, inspection: &Inspection) -> bool {
        let c = cx.compute;
        let mut changed = false;
        for (i, x) in inspection.inputs.iter().enumerate() {
            let Some(round) = x.musig.as_ref() else {
                continue;
            };
            let Some(input) = self.psbt.inner().inputs.get(i) else {
                continue;
            };
            // A signature already there stops the aggregate only if it
            // verifies: a false one is replaced.
            if (input.tap_key_sig.is_some()
                && Self::musig_verified(self.psbt.inner(), inspection, i))
                || input.final_script_sig.is_some()
                || input.final_script_witness.is_some()
            {
                continue;
            }
            let entries = faraday_psbt::musig::partial_sigs(input).unwrap_or_default();
            if !round
                .participants
                .iter()
                .all(|p| entries.iter().any(|e| e.participant == *p))
            {
                continue;
            }
            if let Some(sig) = faraday_psbt::musig::aggregate(c, &self.psbt, i, round) {
                self.psbt.inner_mut().inputs[i].tap_key_sig = Some(sig);
                changed = true;
            }
        }
        changed
    }

    /// Costs what `derives` costs per signature row. Adds to `per_input` the
    /// master of each valid signature row on an open input that no MuSig2
    /// wallet holds, once it is proven (see [`Spending::signing`]).
    fn count_rows(
        &self,
        cx: &Ctx<'_>,
        held: &Held<'_>,
        inspection: &Inspection,
        open: &[usize],
        owners: &[Option<usize>],
        per_input: &mut [Vec<Fingerprint>],
    ) {
        let inner = self.psbt.inner();
        let is_musig = |w: usize| Kind::of(&held.wallets()[w].policy) == Kind::MuSig;
        for s in inspection
            .present_signatures()
            .filter(|s| s.verdict == Verdict::Valid)
        {
            let (Some(fp), Some(input)) = (s.fingerprint, inner.inputs.get(s.input)) else {
                continue;
            };
            // Only an open input of a wallet other than MuSig2's counts a row.
            if !open.contains(&s.input) || owners[s.input].is_some_and(is_musig) {
                continue;
            }
            if per_input[s.input].contains(&fp) {
                continue;
            }
            let Some((path, stated)) = faraday_psbt::verify::stated_place(input, s) else {
                continue;
            };
            let owner = owners[s.input].and_then(|w| held.wallets().get(w));
            let proven = match owner {
                Some(w) => derives(&w.policy, fp, &path, &stated),
                None => match held.keys().position(fp) {
                    Some(pos) => held
                        .keys()
                        .xpub_at(cx.compute, pos, &path)
                        .is_some_and(|x| stated.is(&x.public_key)),
                    // A master a loaded wallet names derives from the xpub
                    // that wallet holds; one none names stays word-only.
                    None => {
                        let mut named = held
                            .wallets()
                            .iter()
                            .filter_map(|w| master_proof(cx, &w.policy, fp, &path, &stated))
                            .peekable();
                        named.peek().is_none() || named.any(|ok| ok)
                    }
                },
            };
            if proven {
                per_input[s.input].push(fp);
            }
        }
    }

    /// Costs what [`Spending::signers_by`] costs, and what `musig_states`
    /// costs per open input of a MuSig2 wallet. The signers, and the masters
    /// still to sign: one the PSBT names on an input not yet final that
    /// has no signature counted there, per input (so two inputs of two
    /// owners leave neither owner "still to sign" once each has signed its
    /// own). A key whose origin is stated falsely has none counted.
    ///
    /// An origin is the online side's word, so a master counts only on
    /// proof: where a wallet holds the spent script, its key for the master
    /// derives to the key that signed ([`Wallet::derives`]); else, for a
    /// master this device holds, the held master derives it at the stated
    /// place. A cosigner's master with no wallet found stays word-only.
    ///
    /// On a MuSig2 input a master counts, per participant key, for the
    /// aggregate verifying or a partial this device wrote; one whose
    /// partial is only in the file is in `in_file`, and one whose partial
    /// does not verify is also `failed` and still to sign. `musig` is the
    /// round this device holds, if any: a participant whose secret nonce it
    /// holds is still to sign whatever the file carries for it.
    pub(crate) fn signing(
        &self,
        cx: &Ctx<'_>,
        held: &Held<'_>,
        inspection: Option<&Inspection>,
        musig: Option<&faraday_psbt::MusigSessionView>,
    ) -> Signing {
        let own;
        let inspection = match inspection {
            Some(i) => i,
            None => {
                own = held.inspect(cx, &self.psbt);
                &own
            }
        };
        let inner = self.psbt.inner();
        let open: Vec<usize> = (0..inner.inputs.len())
            .filter(|i| {
                let input = &inner.inputs[*i];
                input.final_script_sig.is_none() && input.final_script_witness.is_none()
            })
            .collect();
        // Each open input's own wallet: the one that holds the script it
        // spends, by the places its own origins state. An input of no
        // known owner has none.
        let owners: Vec<Option<usize>> = held.wallets_of_open_inputs(cx, inner);
        let is_musig = |w: usize| Kind::of(&held.wallets()[w].policy) == Kind::MuSig;
        let mut per_input: Vec<Vec<Fingerprint>> = vec![Vec::new(); inner.inputs.len()];
        let mut tallies: Vec<Option<Tally>> = vec![None; inner.inputs.len()];
        for i in &open {
            // An input of a MuSig2 wallet is signed by its participants,
            // each by its own key, never by a row's stated key.
            if let Some(w) = owners[*i].filter(|w| is_musig(*w)) {
                let t = Tally::of(&self.musig_states(
                    cx,
                    inspection,
                    musig,
                    &held.wallets()[w].policy,
                    *i,
                ));
                per_input[*i] = t.counted.clone();
                tallies[*i] = Some(t);
            }
        }
        self.count_rows(cx, held, inspection, &open, &owners, &mut per_input);
        let signers = match open.first() {
            Some(first) => per_input[*first]
                .iter()
                .filter(|fp| open.iter().all(|i| per_input[*i].contains(fp)))
                .copied()
                .collect(),
            None => Vec::new(),
        };
        let mut to_sign: Vec<Fingerprint> = Vec::new();
        let mut in_file: Vec<Fingerprint> = Vec::new();
        let mut failed: Vec<Fingerprint> = Vec::new();
        for i in &open {
            let input = &inner.inputs[*i];
            if let Some(t) = &tallies[*i] {
                // The wallet's participants, not the aggregate key's origin.
                for fp in &t.to_sign {
                    if !to_sign.contains(fp) {
                        to_sign.push(*fp);
                    }
                }
                for (from, into) in [(&t.in_file, &mut in_file), (&t.failed, &mut failed)] {
                    for fp in from {
                        if !into.contains(fp) {
                            into.push(*fp);
                        }
                    }
                }
                continue;
            }
            let named = input
                .bip32_derivation
                .values()
                .map(|(fp, _)| Fingerprint::from(*fp))
                .chain(
                    input
                        .tap_key_origins
                        .values()
                        .map(|(_, (fp, _))| Fingerprint::from(*fp)),
                );
            for fp in named {
                if !per_input[*i].contains(&fp) && !to_sign.contains(&fp) {
                    to_sign.push(fp);
                }
            }
        }
        // A master with a partial in the file on one input and still to
        // sign on another is still to sign, not "in the file".
        in_file.retain(|fp| !signers.contains(fp) && !to_sign.contains(fp));
        failed.retain(|fp| !signers.contains(fp));
        Signing {
            signers,
            to_sign,
            in_file,
            failed,
        }
    }

    /// Costs what [`Spending::signing`] costs. The masters with a signature
    /// counted or a partial in the file, which is what a file added.
    pub(crate) fn counted(
        &self,
        cx: &Ctx<'_>,
        held: &Held<'_>,
        inspection: Option<&Inspection>,
    ) -> Vec<Fingerprint> {
        let mut s = self.signing(cx, held, inspection, None);
        s.signers.extend(s.in_file);
        s.signers
    }
}

/// Costs a script derivation and a key derivation. Whether the key of `policy` for the master
/// `fp` derives, at `path`, to the key `stated` (`main`'s `Wallet::derives`): a path that is no
/// place of the wallet is not derived.
fn derives(
    policy: &WalletPolicy,
    fp: Fingerprint,
    path: &faraday_bip::bitcoin::bip32::DerivationPath,
    stated: &faraday_psbt::verify::StatedKey,
) -> bool {
    let Some((change, index)) = policy.leaf_of(fp, path) else {
        return false;
    };
    policy
        .keys_at(change, index)
        .iter()
        .any(|(f, k)| *f == fp && stated.is(&k.inner))
}

/// Costs a key derivation where the wallet names the master. `None` when no key of `policy`
/// names `fp`; else whether one of its keys for that master derives, over the rest of `path` past
/// its origin, to the key `stated` (`main`'s `Wallet::master_proof`).
fn master_proof(
    cx: &Ctx<'_>,
    policy: &WalletPolicy,
    fp: Fingerprint,
    path: &faraday_bip::bitcoin::bip32::DerivationPath,
    stated: &faraday_psbt::verify::StatedKey,
) -> Option<bool> {
    let keys = policy.derive_named(cx.compute, fp, path)?;
    Some(keys.iter().any(|k| stated.is(&k.inner)))
}
