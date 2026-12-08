//! Check a signer's Result, made once on the press that completes the second card, on Swap, and
//! when a key or a wallet comes or goes while a result is kept (`docs/SIGNER-CHECK.md` §8.2,
//! §11.4): the comparison, the fee bump where it applies and, where both sides are PSBTs, the
//! check and its nonce lines, kept in words so that drawing reads them and works nothing out.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::{Ctx, plain_at_lock};
use faraday_psbt::bump::{Bump, Outcome};
use faraday_psbt::signer::{Report, Verdict};
use faraday_psbt::{Context, Inspection, Level, OutputKind, Psbt};
use faraday_strings::{EN, Strings};
use faraday_text::{Text, text};

use super::side::{Seen, Side};
use super::words::{self, Fact};
use crate::tx::{self, Source};

/// A line's tone: the result line's `OK`, `WARN` or `ERR`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tone {
    Ok,
    Warn,
    Err,
}

/// The fee bump result in words (`docs/COMPARE.md` §3.4).
pub(crate) struct BumpMade {
    pub tone: Tone,
    pub result: &'static str,
    pub lines: Vec<Text>,
    pub facts: Vec<Fact>,
}

/// The Result card's words, in the order it draws them (`docs/SIGNER-CHECK.md` §11.5).
/// Invariant: it is the result for the two sides the flow keeps, against the keys and wallets
/// loaded; the flow replaces it whenever either side changes and whenever a key or a wallet comes
/// or goes.
pub(crate) struct Made {
    /// The fee bump, where `docs/COMPARE.md` §3.1 applies.
    pub bump: Option<BumpMade>,
    /// The verdict and its tone; `None` where a card holds a finished transaction ("The signer
    /// check needs two PSBTs").
    pub verdict: Option<(Text, Tone)>,
    /// The check's facts where it ran on one unsigned transaction, else the comparison's.
    pub facts: Vec<Fact>,
    /// Whether the Findings section is drawn: where the check ran and the two share an input.
    pub has_findings: bool,
    /// A line per finding, in the report's order, with its level.
    pub findings: Vec<(Level, Text)>,
    /// The lines stated, which are no finding.
    pub stated: Vec<Text>,
    /// A line per difference, or "No differences".
    pub differences: Vec<Text>,
    /// The place in `facts` of "Nonces recomputed", where the check ran and named a key.
    pub nonces_at: Option<usize>,
    /// The keys that signed whose seeds are not loaded: a row each under "Nonces recomputed",
    /// **Load the seed** (`docs/SIGNER-CHECK.md` §12).
    pub seeds: Vec<Fingerprint>,
    /// The keys only the fee bump names that are not loaded (`docs/COMPARE.md` §3.4, U2 and U3),
    /// none of `seeds`: **Load {fp}** each.
    pub keys: Vec<Fingerprint>,
}

plain_at_lock!(Made);

/// The verdict as words and its tone (`docs/SIGNER-CHECK.md` §5).
fn verdict_line(s: &Strings, report: &Report) -> (Text, Tone) {
    match report.verdict {
        Verdict::Clean { finalized, nonces } => {
            let line = if nonces {
                Text::of(s.signer_only_nonces)
            } else if finalized == 1 {
                Text::of(s.signer_only_one_finalized)
            } else if finalized > 1 {
                Text::fill(
                    s.signer_only_finalized,
                    &[Text::num(finalized as u64).as_str()],
                )
            } else {
                Text::of(s.signer_only_signatures)
            };
            (line, Tone::Ok)
        }
        Verdict::Findings { count, worst } => {
            let line = if count == 1 {
                Text::of(s.signer_one_finding)
            } else {
                Text::fill(s.signer_findings, &[Text::num(count as u64).as_str()])
            };
            let tone = if worst >= Level::Danger {
                Tone::Err
            } else {
                Tone::Warn
            };
            (line, tone)
        }
        Verdict::NotSameTransaction => (Text::of(s.signer_not_the_same), Tone::Err),
    }
}

fn one(label: &'static str, value: Text) -> Fact {
    Fact {
        label,
        values: vec![(None, value)],
    }
}

/// The facts of the check where the two are one unsigned transaction, with the Returned PSBT's
/// `inspection` for what it sends, its fee and its change (`docs/SIGNER-CHECK.md` §4).
fn check_facts(s: &Strings, report: &Report, side: &Side, inspection: &Inspection) -> Vec<Fact> {
    let f = &report.facts;
    let mut facts = vec![
        one(
            s.signer_transaction,
            faraday_organisms::grouped(text!("{}", side.txid).as_str()),
        ),
        one(
            s.signer_signatures_added,
            text!("{}", f.added.len() + f.partial_sigs_added),
        ),
    ];
    if !f.finalized.is_empty() {
        facts.push(one(
            s.signer_inputs_finalized,
            text!("{}", f.finalized.len()),
        ));
    }
    if let Some(r) = &f.recomputed
        && (r.of > 0 || !r.not_loaded.is_empty())
    {
        let label = s.signer_nonces_recomputed;
        if r.recomputed == 0 && !r.not_loaded.is_empty() {
            for fp in &r.not_loaded {
                facts.push(one(
                    label,
                    Text::fill(s.signer_nonces_none, &[text!("{fp}").as_str()]),
                ));
            }
        } else {
            let mut values = vec![(
                None,
                Text::fill(
                    s.signer_nonces_of,
                    &[
                        Text::num(r.recomputed as u64).as_str(),
                        Text::num(r.of as u64).as_str(),
                    ],
                ),
            )];
            for fp in &r.not_loaded {
                values.push((
                    None,
                    Text::fill(s.signer_nonces_not_loaded, &[text!("{fp}").as_str()]),
                ));
            }
            facts.push(Fact { label, values });
        }
    }
    facts.push(one(
        s.step_sends,
        crate::present::btc_text(s, inspection.amount_to_others.to_sat()),
    ));
    facts.push(one(
        s.step_fee,
        if inspection.fee_rate_sat_vb.is_some() {
            crate::present::btc_text(s, inspection.fee.to_sat())
        } else {
            Text::of(s.step_fee_not_known)
        },
    ));
    // Verified where an output is change on the change chain and none claims a key it could
    // not verify.
    let verified = inspection.outputs.iter().any(|o| {
        matches!(
            o.kind,
            OutputKind::Change { change: true, .. } | OutputKind::WalletChange { change: true, .. }
        )
    }) && !inspection
        .outputs
        .iter()
        .any(|o| matches!(o.kind, OutputKind::UnverifiedChange { .. }));
    facts.push(one(
        s.step_change,
        Text::of(if verified {
            s.signer_change_verified
        } else {
            s.signer_change_not_verified
        }),
    ));
    facts
}

fn bump_made(s: &Strings, b: &Bump) -> BumpMade {
    BumpMade {
        tone: match b.result {
            Outcome::OnlyFee => Tone::Ok,
            Outcome::MoreChanged => Tone::Err,
            Outcome::CannotTell => Tone::Warn,
        },
        result: words::result(s, b.result),
        lines: b.lines.iter().map(|l| words::line(s, l)).collect(),
        facts: words::bump_facts(s, b),
    }
}

/// A finished transaction as the PSBT it carries, its amounts filled from the PSBTs of Files of
/// the same unsigned transaction (none where two state different ones), then, for an input still
/// without one, from the other side where that is a PSBT (`docs/COMPARE.md` §2.2); `None` for a
/// PSBT, which is read as it is.
fn finished(side: &Side, other: &Side, files: &[Seen]) -> Option<Psbt> {
    if side.version.is_some() {
        return None;
    }
    let mut psbt = side.psbt.clone();
    let kept: Vec<(Source, &Psbt)> = files
        .iter()
        .filter_map(|f| Some((Source::File(f.name.duplicate()), f.psbt.as_ref()?)))
        .collect();
    let (prevouts, _) = tx::amounts_in(side.psbt.unsigned_tx(), &kept);
    for (input, out) in psbt.inner_mut().inputs.iter_mut().zip(prevouts) {
        if let Some(out) = out
            && input.witness_utxo.is_none()
            && input.non_witness_utxo.is_none()
        {
            input.witness_utxo = Some(out);
        }
    }
    if other.version.is_some() {
        faraday_psbt::bump::fill_amounts(&mut psbt, &other.psbt);
    }
    Some(psbt)
}

/// Costs an inspection of each side (a key derivation per key loaded, and a script derivation
/// per wallet an input or output claims), the comparison, the fee bump, and where both sides are
/// PSBTs what `faraday_psbt::signer::check` costs (a signature verification per signature, a
/// finalization per finalized input) and a recomputation of each added signature with the keys
/// loaded, through the session's keys (no key leaves them). The Result for `sent` and
/// `returned`, in words.
pub(crate) fn made(cx: &Ctx<'_>, sent: &Side, returned: &Side, files: &[Seen]) -> Made {
    let s: &Strings = &EN;
    let c = cx.compute;
    let keys = cx.view.session.keys();
    let refs = keys.key_refs(c);
    let policies: Vec<WalletPolicy> = cx
        .view
        .session
        .wallets()
        .iter()
        .map(|w| w.policy.clone())
        .collect();
    let network = keys.network();
    let ctx = Context {
        network,
        keys: &refs,
        wallets: &policies,
        musig_session: None,
    };
    let loaded: Vec<Fingerprint> = refs.iter().map(|r| r.fingerprint).collect();
    let (fa, fb) = (
        finished(sent, returned, files),
        finished(returned, sent, files),
    );
    let (pa, pb) = (
        fa.as_ref().unwrap_or(&sent.psbt),
        fb.as_ref().unwrap_or(&returned.psbt),
    );
    let (ia, ib) = (
        faraday_psbt::inspect(c, pa, &ctx),
        faraday_psbt::inspect(c, pb, &ctx),
    );
    let (da, db) = (
        faraday_psbt::diff::Side {
            psbt: pa,
            inspection: &ia,
            psbt_version: sent.version,
        },
        faraday_psbt::diff::Side {
            psbt: pb,
            inspection: &ib,
            psbt_version: returned.version,
        },
    );
    let d = faraday_psbt::diff::list(da, db);
    let bump = faraday_psbt::bump::judge(da, db, &loaded);
    // The signer check only where both are PSBTs (§11.1).
    let report = (sent.version.is_some() && returned.version.is_some()).then(|| {
        let report = faraday_psbt::signer::check(
            c,
            &sent.psbt,
            &returned.psbt,
            &sent.bytes,
            &returned.bytes,
            &ctx,
        );
        let view = faraday_psbt::signer::nonce_view(&sent.psbt, &returned.psbt);
        let found = keys.recompute_signatures_all(c, &view);
        faraday_psbt::signer::with_nonces(report, &found, &loaded)
    });
    let facts = match &report {
        Some(r) if d.same_transaction() => check_facts(s, r, returned, &ib),
        _ => words::compare_facts(s, &d),
    };
    // The seed step's rows stand under "Nonces recomputed", where the check's facts carry it.
    let nonces_at = facts
        .iter()
        .position(|f| f.label == s.signer_nonces_recomputed);
    let seeds: Vec<Fingerprint> = match (&report, nonces_at) {
        (Some(r), Some(_)) => r
            .facts
            .recomputed
            .as_ref()
            .map(|n| n.not_loaded.clone())
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    let mut keys: Vec<Fingerprint> = Vec::new();
    for line in bump.iter().flat_map(|b| &b.lines) {
        if let faraday_psbt::bump::Line::ChangeNotLoaded { key, .. }
        | faraday_psbt::bump::Line::InputNotLoaded { key, .. } = line
            && !seeds.contains(key)
            && !keys.contains(key)
        {
            keys.push(*key);
        }
    }
    let (mut findings, mut stated, mut has_findings) = (Vec::new(), Vec::new(), false);
    if let Some(r) = &report {
        findings = r
            .findings
            .iter()
            .map(|f| (f.level, words::finding(s, f, network)))
            .collect();
        stated = r.info.iter().map(|i| words::stated(s, i)).collect();
        has_findings = r.verdict != Verdict::NotSameTransaction;
    }
    Made {
        bump: bump.as_ref().map(|b| bump_made(s, b)),
        verdict: report.as_ref().map(|r| verdict_line(s, r)),
        facts,
        has_findings,
        findings,
        stated,
        differences: words::differences(s, &d),
        nonces_at,
        seeds,
        keys,
    }
}
