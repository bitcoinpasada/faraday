//! How two PSBTs differ, by outpoint and by script.

use bitcoin::{Amount, Sequence, Witness, ecdsa};
use faraday_psbt::Psbt;
use faraday_psbt::diff::{self, Difference as D, Differences, OutputRef, Which};

use super::common::pair::*;

fn run(a: &Psbt, b: &Psbt) -> Differences {
    sides(a, true, b, true, diff::list)
}

fn out(address: &str, p: &Psbt, i: usize) -> OutputRef {
    OutputRef {
        address: address.into(),
        script: p.inner().unsigned_tx.output[i].script_pubkey.clone(),
    }
}

fn change_ref(p: &Psbt) -> OutputRef {
    let o = &look(p, true).outputs[1];
    OutputRef {
        address: o.address.clone(),
        script: o.script_pubkey.clone(),
    }
}

/// Invariant: Two PSBTs of the same transaction list no difference, are told the same transaction and state their fee.
/// Regression: The comparison reports the transaction ids as a difference, or the same-transaction flag compares the PSBTs' bytes.
/// Owner: domain
#[test]
fn the_same_transaction_has_no_differences() {
    let d = run(&original(), &original());
    assert!(d.list.is_empty());
    assert!(d.same_transaction());
    assert_eq!(d.first.fee, Some(Amount::from_sat(1_000)));
}

/// Invariant: A change of the transaction's version or lock time, or of the PSBT version, is listed as that difference.
/// Regression: The version or lock time is left out of the comparison, or the PSBT version is compared when only one side is a PSBT.
/// Owner: domain
#[test]
fn transaction_level() {
    let o = original();
    let r = edit(&bumped(1_000), |x| {
        x.unsigned_tx.version = bitcoin::transaction::Version::ONE;
        x.unsigned_tx.lock_time = bitcoin::absolute::LockTime::from_consensus(5);
    });
    let d = run(&o, &r);
    assert!(matches!(
        d.list.as_slice(),
        [
            D::Version {
                first: 2,
                second: 1
            },
            D::Locktime { .. },
            D::OutputAmount { .. }
        ]
    ));
    // The PSBT version, where both are PSBTs of different versions.
    let (a, b) = (look(&o, true), look(&o, true));
    let side = |i, v| diff::Side {
        psbt: &o,
        inspection: i,
        psbt_version: v,
    };
    let d = diff::list(side(&a, Some(0)), side(&b, Some(2)));
    assert_eq!(
        d.list,
        vec![D::PsbtVersion {
            first: 0,
            second: 2
        }]
    );
    let d = diff::list(side(&a, Some(0)), side(&b, None));
    assert!(d.list.is_empty());
}

/// Invariant: Inputs are paired by the outpoint they spend, so one on one side only is listed, a reordering is no difference and a changed sequence is listed.
/// Regression: Inputs are paired by position, so a reordering is listed as every input changed.
/// Owner: domain
#[test]
fn inputs_by_outpoint() {
    let o = original();
    let extra = donor(60_000, super::common::ABANDON);
    let added = add_input(&bumped(1_000), &extra);
    let op = outpoint(&extra, 0);
    let d = run(&o, &added);
    assert!(d.list.contains(&D::InputOnly {
        outpoint: op,
        side: Which::Second
    }));
    let n = d.counts();
    assert_eq!(
        (n.inputs_both, n.inputs_first_only, n.inputs_second_only),
        (1, 0, 1)
    );
    // Reordered inputs are no difference.
    let swapped = edit(&added, |x| {
        x.unsigned_tx.input.swap(0, 1);
        x.inputs.swap(0, 1);
    });
    assert_eq!(run(&added, &swapped).list, vec![]);
    // Sequence, shared.
    let mut b = base();
    b.change = Some(48_000);
    b.sequence = 10;
    let d = run(&o, &build(&b));
    assert!(d.list.contains(&D::Sequence {
        outpoint: outpoint(&o, 0),
        first: Sequence(0xffff_fffd),
        second: Sequence(10)
    }));
}

/// Invariant: A changed spent amount, an amount stated on one side only, a change in signatures and a finalized input on one side are each listed as that difference.
/// Regression: A spent amount stated on one side only is read as zero on the other, or signatures are compared by count alone.
/// Owner: domain
#[test]
fn amounts_signatures_and_final() {
    let o = original();
    let op = outpoint(&o, 0);
    let state = |p: &Psbt, v: Option<u64>| {
        edit(p, |x| {
            x.inputs[0].non_witness_utxo = None;
            match v {
                Some(v) => x.inputs[0].witness_utxo.as_mut().unwrap().value = Amount::from_sat(v),
                None => x.inputs[0].witness_utxo = None,
            }
        })
    };
    let a = state(&o, Some(100_000));
    let d = run(&a, &state(&o, Some(100_500)));
    assert_eq!(
        d.list,
        vec![D::Spends {
            outpoint: op,
            first: Amount::from_sat(100_000),
            second: Amount::from_sat(100_500)
        }]
    );
    let d = run(&a, &state(&o, None));
    assert_eq!(
        d.list,
        vec![D::AmountStatedOnly {
            outpoint: op,
            side: Which::First
        }]
    );
    let d = run(&state(&o, None), &a);
    assert_eq!(
        d.list,
        vec![D::AmountStatedOnly {
            outpoint: op,
            side: Which::Second
        }]
    );
    assert_eq!(d.first.fee, None);

    let signed = edit(&o, |x| {
        let key = *x.inputs[0].bip32_derivation.keys().next().unwrap();
        let sig = ecdsa::Signature {
            signature: bitcoin::secp256k1::ecdsa::Signature::from_compact(&[1u8; 64]).unwrap(),
            sighash_type: bitcoin::EcdsaSighashType::All,
        };
        x.inputs[0]
            .partial_sigs
            .insert(bitcoin::PublicKey::new(key), sig);
    });
    assert_eq!(
        run(&o, &signed).list,
        vec![D::Signatures {
            outpoint: op,
            first: 0,
            second: 1
        }]
    );
    let finished = edit(&o, |x| {
        x.inputs[0].final_script_witness =
            Some(Witness::from_slice(&[vec![1u8; 71], vec![2u8; 33]]));
    });
    let d = run(&o, &finished);
    assert!(d.list.contains(&D::FinalOnly {
        outpoint: op,
        side: Which::Second
    }));
}

/// Invariant: An outpoint spent by two inputs of one side is listed as spent twice.
/// Regression: Pairing inputs by outpoint keeps the last input of a repeated outpoint and drops the first unseen.
/// Owner: domain
#[test]
fn one_outpoint_spent_twice() {
    let o = original();
    let twice = edit(&o, |x| {
        x.unsigned_tx.input.push(x.unsigned_tx.input[0].clone());
        x.inputs.push(x.inputs[0].clone());
    });
    let d = run(&o, &twice);
    assert!(d.list.contains(&D::SpentTwice {
        outpoint: outpoint(&o, 0),
        side: Which::Second
    }));
}

/// Invariant: Outputs are paired by script, so a changed amount is one difference, a moved output is none and an output on one side only is listed with its amount.
/// Regression: Outputs are paired by position, so a reordering lists every output changed.
/// Owner: domain
#[test]
fn outputs_by_script() {
    let o = original();
    // A changed amount is a pair; a position is no difference.
    let r = bumped(1_000);
    let d = run(&o, &r);
    assert_eq!(
        d.list,
        vec![D::OutputAmount {
            output: change_ref(&o),
            first: Amount::from_sat(49_000),
            second: Amount::from_sat(48_000)
        }]
    );
    let reordered = edit(&o, |x| {
        x.unsigned_tx.output.swap(0, 1);
        x.outputs.swap(0, 1);
    });
    assert_eq!(run(&o, &reordered).list, vec![]);
    // One output on one side only.
    let more = edit(&o, |x| {
        x.unsigned_tx.output.push(bitcoin::TxOut {
            value: Amount::from_sat(500),
            script_pubkey: other_payee(),
        });
        x.outputs.push(Default::default());
    });
    let d = run(&o, &more);
    assert!(matches!(
        d.list.as_slice(),
        [D::OutputOnly { amount, side: Which::Second, .. }] if *amount == Amount::from_sat(500)
    ));
    let _ = out;
}

/// Invariant: Outputs to the same script pair first by equal amount and then by position, and an extra one is listed on one side only.
/// Regression: Repeated scripts pair by position alone, so two payments swapped between positions are listed as two changed amounts.
/// Owner: domain
#[test]
fn repeated_scripts_pair_by_amount_then_by_position() {
    let two = |a, b| {
        build(&{
            let mut x = base();
            x.recipients = vec![(payee(), a), (payee(), b)];
            x.change = None;
            x
        })
    };
    // Swapped between positions: no difference.
    assert_eq!(run(&two(10_000, 20_000), &two(20_000, 10_000)).list, vec![]);
    // Three against two: one left on one side only.
    let three = build(&{
        let mut x = base();
        x.recipients = vec![(payee(), 1_000), (payee(), 2_000), (payee(), 3_000)];
        x.change = None;
        x
    });
    let d = run(&three, &two(1_000, 2_000));
    assert_eq!(d.counts().outputs_first_only, 1);
    assert_eq!(d.counts().outputs_both, 2);
}

/// Invariant: An output of a loaded key present on one side only is listed as the person's own.
/// Regression: The output's ownership is looked up on the other side, where it does not exist, and it is listed as a stranger's.
/// Owner: domain
#[test]
fn yours_on_one_side_only() {
    let o = original();
    let d = sides(&o, true, &o, false, diff::list);
    assert!(matches!(
        d.list.as_slice(),
        [D::YoursOnly {
            side: Which::First,
            ..
        }]
    ));
}

/// The PSBT's bytes with the pairs of each map written in reverse order.
fn maps_reversed(p: &Psbt) -> Psbt {
    fn compact(b: &[u8], at: &mut usize) -> usize {
        let size = match b[*at] {
            0xfd => 2,
            0xfe => 4,
            n => {
                *at += 1;
                return usize::from(n);
            }
        };
        *at += 1;
        let mut v = [0u8; 8];
        v[..size].copy_from_slice(&b[*at..*at + size]);
        *at += size;
        usize::try_from(u64::from_le_bytes(v)).unwrap()
    }
    let bytes = p.to_bytes();
    let mut at = 5;
    let mut out = b"psbt\xff".to_vec();
    while at < bytes.len() {
        let mut pairs: Vec<&[u8]> = Vec::new();
        loop {
            let start = at;
            let k = compact(&bytes, &mut at);
            if k == 0 {
                break;
            }
            at += k;
            let v = compact(&bytes, &mut at);
            at += v;
            pairs.push(&bytes[start..at]);
        }
        for pair in pairs.iter().rev() {
            out.extend_from_slice(pair);
        }
        out.push(0);
    }
    Psbt::parse_bytes(&faraday_crypto::work::Compute::unchecked(), &out).expect("reordered maps")
}

/// Invariant: Bitcoin Core's fee bump lists only the smaller change amount and nothing for the payment.
/// Regression: The output that changed is paired with the payment by position, so a bump is listed as a changed payment.
/// Owner: domain
#[test]
fn bitcoin_cores_pair_lists_the_change_amount_and_nothing_for_the_payment() {
    let o = core_psbt("bump-core-original.psbt");
    let r = core_psbt("bump-core-replacement.psbt");
    let d = run(&o, &r);
    let changes: Vec<_> = d
        .list
        .iter()
        .filter_map(|x| match x {
            D::OutputAmount {
                output,
                first,
                second,
            } => Some((output.script.clone(), *first, *second)),
            _ => None,
        })
        .collect();
    assert_eq!(changes.len(), 1, "{:?}", d.list);
    let (script, first, second) = &changes[0];
    assert!(second < first);
    // The payment is the other output, and the change the one this key owns.
    let own = &look(&o, true).outputs;
    let change = own.iter().find(|x| x.script_pubkey == *script).unwrap();
    assert!(
        own.iter()
            .filter(|x| x.script_pubkey != change.script_pubkey)
            .count()
            == 1
    );
    assert!(!d.list.iter().any(|x| matches!(x, D::OutputOnly { .. })));
}

/// Invariant: The same PSBT with each map's pairs written in another order lists no difference and gives the same comparison with another PSBT.
/// Regression: The comparison reads a map's pairs in file order, so a coordinator writing them otherwise shows differences.
/// Owner: domain
#[test]
fn maps_written_in_another_order_list_nothing() {
    let o = core_psbt("bump-core-original.psbt");
    assert_eq!(run(&o, &maps_reversed(&o)).list, vec![]);
    let r = core_psbt("bump-core-replacement.psbt");
    assert_eq!(run(&o, &r).list, run(&maps_reversed(&o), &r).list);
}
