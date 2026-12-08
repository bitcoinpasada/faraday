//! The fee bump result: whether a replacement only raises the fee.

use bitcoin::{Amount, Sequence, Witness};
use faraday_psbt::Psbt;
use faraday_psbt::bump::{self, Bump, Line, Outcome};
use faraday_psbt::diff::Which;

use super::common::builder::Build;
use super::common::pair::*;

fn judge(o: &Psbt, r: &Psbt, loaded: bool) -> Option<Bump> {
    let key = [fp()];
    let key: &[_] = if loaded { &key } else { &[] };
    sides(o, loaded, r, loaded, |a, b| bump::judge(a, b, key))
}

fn ids(b: &Bump) -> Vec<&'static str> {
    b.lines.iter().map(Line::id).collect()
}

fn more(o: &Psbt, r: &Psbt) -> Vec<&'static str> {
    let b = judge(o, r, true).expect("applies");
    assert_eq!(b.result, Outcome::MoreChanged);
    ids(&b)
}

fn with(f: impl FnOnce(&mut Build)) -> Psbt {
    let mut b = base();
    b.change = Some(48_000);
    f(&mut b);
    build(&b)
}

/// Invariant: A replacement that pays the same outputs from the same inputs with a higher fee is only a fee bump, with both fees stated, no inputs added and replacement signalled.
/// Regression: A plain fee bump is reported with lines or without its fees.
/// Owner: domain
#[test]
fn only_the_fee_is_raised() {
    let b = judge(&original(), &bumped(1_000), true).unwrap();
    assert_eq!(b.result, Outcome::OnlyFee);
    assert!(b.lines.is_empty());
    assert_eq!(b.original_fee.unwrap().sat, 1_000);
    assert_eq!(b.replacement_fee.unwrap().sat, 2_000);
    assert_eq!(b.added_inputs, 0);
    assert!(b.signalled);
}

/// Invariant: A replacement that pays a recipient one sat less or more than the original is more than a fee bump, with the line naming both amounts.
/// Regression: A changed payment amount is folded into the fee and the replacement called only a fee bump.
/// Owner: domain
#[test]
fn pay_less_and_pay_more() {
    let o = original();
    assert_eq!(more(&o, &with(|b| b.recipients[0].1 = 49_999)), ["B8"]);
    assert_eq!(more(&o, &with(|b| b.recipients[0].1 = 50_001)), ["B8"]);
    let b = judge(&o, &with(|b| b.recipients[0].1 = 49_999), true).unwrap();
    assert!(matches!(
        &b.lines[0],
        Line::PaysOther { original, replacement, .. }
            if *original == Amount::from_sat(50_000) && *replacement == Amount::from_sat(49_999)
    ));
}

/// Invariant: A replacement that pays a recipient's amount to another script, or adds a payment, is more than a fee bump, each change with its own line.
/// Regression: A payment moved to another script, or a new payment, is taken as change or fee.
/// Owner: domain
#[test]
fn other_script_and_payment_added() {
    let o = original();
    let r = with(|b| b.recipients[0].0 = other_payee());
    assert_eq!(more(&o, &r), ["B9", "B10"]);
    let r = with(|b| {
        b.recipients.push((other_payee(), 1_000));
        b.change = Some(47_000);
    });
    assert_eq!(more(&o, &r), ["B10"]);
}

/// Invariant: An added input of the loaded key is still only a fee bump, while an input dropped, one added under no key origin or one of a key not loaded is named, the last as one that cannot be told.
/// Regression: An added or dropped input passes unnamed, or a stranger's input is taken as the person's.
/// Owner: domain
#[test]
fn inputs_added_dropped_foreign() {
    let o = original();
    let extra = donor(60_000, super::common::ABANDON);
    let mut b = base();
    b.change = Some(108_000);
    let added = add_input(&build(&b), &extra);
    let ok = judge(&o, &added, true).unwrap();
    assert_eq!(ok.result, Outcome::OnlyFee);
    assert_eq!(ok.added_inputs, 1);

    // The original's input left out.
    let alone = with(|b| b.change = Some(47_000));
    let b = judge(&added, &alone, true).unwrap();
    assert_eq!(b.lines, vec![Line::InputDropped(outpoint(&extra, 0))]);

    // An input under no key origin.
    let foreign = edit(&added, |p| p.inputs[1].bip32_derivation.clear());
    let b = judge(&o, &foreign, true).unwrap();
    assert_eq!(b.result, Outcome::MoreChanged);
    assert_eq!(b.lines, vec![Line::InputAddedNotYours(outpoint(&extra, 0))]);

    // An input of a key that is not loaded can only be told when it is.
    let zoo = donor(60_000, super::common::ZOO);
    let theirs = add_input(&build(&b_with(108_000)), &zoo);
    let b = judge(&o, &theirs, true).unwrap();
    assert_eq!(b.result, Outcome::CannotTell);
    assert!(matches!(b.lines.as_slice(), [Line::InputNotLoaded { .. }]));
}

fn b_with(change: u64) -> Build {
    let mut b = base();
    b.change = Some(change);
    b
}

/// Invariant: A lock time that moves from height to height, or from none to a height, is only a fee bump as Bitcoin Core does it, while a height turned into a time or a time moved is another transaction.
/// Regression: Anti-fee-sniping's height bump is called a change, or a lock time moved into time passes as a fee bump.
/// Owner: domain
#[test]
fn locktime_rule() {
    let o = original();
    // Height to height moves (anti-fee-sniping), as Bitcoin Core does.
    let mut a = base();
    a.locktime = 800_000;
    let a = build(&a);
    let r = with(|b| b.locktime = 800_001);
    assert_eq!(judge(&a, &r, true).unwrap().result, Outcome::OnlyFee);
    // None to a height too.
    assert_eq!(
        judge(&o, &with(|b| b.locktime = 1), true).unwrap().result,
        Outcome::OnlyFee
    );
    // A height to a time, and a time moved, are another transaction.
    assert_eq!(more(&a, &with(|b| b.locktime = 600_000_000)), ["B7"]);
    let t1 = with(|b| b.locktime = 600_000_000);
    let t2 = with(|b| {
        b.locktime = 600_000_001;
        b.change = Some(47_000);
    });
    assert_eq!(more(&t1, &t2), ["B7"]);
}

/// Invariant: A replacement whose transaction version differs from the original's is more than a fee bump.
/// Regression: The version is not compared, so a replacement with other relative lock rules passes as a fee bump.
/// Owner: domain
#[test]
fn version_differs() {
    let r = edit(&bumped(1_000), |p| {
        p.unsigned_tx.version = bitcoin::transaction::Version::ONE
    });
    assert_eq!(more(&original(), &r), ["B6"]);
}

/// Invariant: A replacement whose input sequence sets a relative lock is more than a fee bump and names both sequences, while signalling turned off or on alone is no line.
/// Regression: Turning off replace-by-fee is called a change, or a relative lock added passes unnamed.
/// Owner: domain
#[test]
fn sequence_lock() {
    let o = original();
    assert_eq!(more(&o, &with(|b| b.sequence = 10)), ["B3"]);
    // Signalling off or on is no line.
    let r = with(|b| b.sequence = 0xffff_fffe);
    assert_eq!(judge(&o, &r, true).unwrap().result, Outcome::OnlyFee);
    let b = judge(&o, &with(|b| b.sequence = 10), true).unwrap();
    assert!(matches!(
        b.lines[0],
        Line::Sequence { original, replacement, .. }
            if original == Sequence(0xffff_fffd) && replacement == Sequence(10)
    ));
}

/// Invariant: A replacement that does not raise both the fee and the fee rate is more than a fee bump, with a line for each that does not rise.
/// Regression: A replacement with the same fee, or a higher fee at a lower rate, is called a fee bump though nodes refuse it.
/// Owner: domain
#[test]
fn fee_and_rate() {
    let o = original();
    // Same fee, another sequence so it is another transaction.
    let same = build(&{
        let mut b = base();
        b.sequence = 0xffff_fffe;
        b
    });
    assert_eq!(more(&o, &same), ["B11", "B12"]);
    // An input added for one sat more: the fee rises, the rate falls.
    let extra = donor(60_000, super::common::ABANDON);
    let r = add_input(&build(&b_with(108_999)), &extra);
    assert_eq!(more(&o, &r), ["B12"]);
    // The pair swapped.
    assert_eq!(more(&bumped(1_000), &o), ["B11", "B12"]);
}

/// Invariant: A fee bump whose change goes to a key that is not loaded cannot be told, with the line naming that key.
/// Regression: Change to an unloaded key is taken as the person's, so a payment away passes as change.
/// Owner: domain
#[test]
fn change_not_loaded() {
    let b = judge(&original(), &bumped(1_000), false).unwrap();
    assert_eq!(b.result, Outcome::CannotTell);
    assert_eq!(ids(&b), ["U2"]);
    assert!(matches!(&b.lines[0], Line::ChangeNotLoaded { key, .. } if *key == fp()));
}

/// Invariant: A fee bump whose inputs state no amount cannot be told, the input named and no fee given.
/// Regression: A fee is worked out from an amount nobody stated.
/// Owner: domain
#[test]
fn no_amount() {
    let strip = |p: &Psbt| {
        edit(p, |x| {
            for i in &mut x.inputs {
                i.witness_utxo = None;
                i.non_witness_utxo = None;
            }
        })
    };
    let b = judge(&strip(&original()), &strip(&bumped(1_000)), true).unwrap();
    assert_eq!(b.result, Outcome::CannotTell);
    assert_eq!(
        b.lines,
        vec![Line::AmountNotStated(outpoint(&original(), 0))]
    );
    assert_eq!(b.original_fee, None);
}

/// Invariant: A finished original with no amounts stated takes them from the replacement, so it is only a fee bump when the change stays on its script and cannot be told when the change is dropped.
/// Regression: A finished transaction compared with its replacement shows no fee, or a dropped change passes as a fee bump.
/// Owner: domain
#[test]
fn finished_original_gets_its_fee_from_the_replacement() {
    let finished = |keep_change_origin: bool| {
        edit(&original(), |x| {
            for i in &mut x.inputs {
                i.witness_utxo = None;
                i.non_witness_utxo = None;
                i.bip32_derivation.clear();
                i.final_script_witness = Some(Witness::from_slice(&[vec![1u8; 71], vec![2u8; 33]]));
            }
            if !keep_change_origin {
                for o in &mut x.outputs {
                    o.bip32_derivation.clear();
                }
            }
        })
    };
    let mut orig = finished(false);
    let r = bumped(1_000);
    bump::fill_amounts(&mut orig, &r);
    assert_eq!(
        orig.inner().inputs[0].witness_utxo,
        r.inner().inputs[0].witness_utxo
    );
    // The replacement keeps the change on the same script: the fee alone.
    let b = judge(&orig, &r, true).unwrap();
    assert_eq!(b.result, Outcome::OnlyFee);
    assert_eq!(b.original_fee.unwrap().sat, 1_000);

    // The replacement drops the change: not stated to be the person's.
    let dropped = with(|b| b.change = None);
    let b = judge(&orig, &dropped, true).unwrap();
    assert_eq!(b.result, Outcome::CannotTell);
    assert_eq!(ids(&b), ["U4"]);
}

/// A finished transaction of the original's payment: no amounts stated.
fn finished_original() -> Psbt {
    edit(&original(), |x| {
        for i in &mut x.inputs {
            i.witness_utxo = None;
            i.non_witness_utxo = None;
            i.bip32_derivation.clear();
            i.final_script_witness = Some(Witness::from_slice(&[vec![1u8; 71], vec![2u8; 33]]));
        }
        for o in &mut x.outputs {
            o.bip32_derivation.clear();
        }
    })
}

/// The replacement with a previous transaction that is not the one its
/// input spends (another txid, the same outputs), with or without the
/// `witness_utxo` beside it.
fn false_previous(keep_witness_utxo: bool) -> Psbt {
    edit(&bumped(1_000), |x| {
        for i in &mut x.inputs {
            if let Some(tx) = &mut i.non_witness_utxo {
                tx.lock_time = bitcoin::absolute::LockTime::from_consensus(7);
            }
            if !keep_witness_utxo {
                i.witness_utxo = None;
            }
        }
    })
}

/// Invariant: A replacement whose previous transaction is not the one its input spends gives the finished original no amount, so no fee is shown on either side, with or without a witness output beside it.
/// Regression: Compare and Check showed fees from an amount the previous transaction contradicts (main c3ab6eb33)
/// Owner: domain
#[test]
fn a_false_previous_transaction_gives_the_finished_original_no_fee() {
    for keep in [true, false] {
        let mut orig = finished_original();
        let r = false_previous(keep);
        bump::fill_amounts(&mut orig, &r);
        assert_eq!(orig.inner().inputs[0].witness_utxo, None);
        let b = judge(&orig, &r, true).unwrap();
        assert_eq!(b.result, Outcome::CannotTell);
        assert_eq!(
            b.lines,
            vec![Line::AmountNotStated(outpoint(&original(), 0))]
        );
        assert_eq!(b.original_fee, None);
        assert_eq!(b.replacement_fee, None);
    }
}

/// Invariant: A replacement whose previous transaction is the one its input spends still gives the finished original its amount and fee.
/// Regression: Checking the previous transaction's id refuses the right one too, so no finished original gets a fee.
/// Owner: domain
#[test]
fn a_right_previous_transaction_still_gives_the_finished_original_its_fee() {
    let mut orig = finished_original();
    let r = bumped(1_000);
    assert!(r.inner().inputs[0].non_witness_utxo.is_some());
    bump::fill_amounts(&mut orig, &r);
    let b = judge(&orig, &r, true).unwrap();
    assert_eq!(b.result, Outcome::OnlyFee);
    assert_eq!(b.original_fee.unwrap().sat, 1_000);
}

/// Invariant: Payments swapped between output positions, or reordered with change adjusted, are still only a fee bump.
/// Regression: Outputs are compared by position, so a reordering reads as a payment changed.
/// Owner: domain
#[test]
fn payments_swapped_between_positions_and_reordered() {
    let two = |a, b, change| {
        build(&{
            let mut x = base();
            x.recipients = vec![(payee(), a), (payee(), b)];
            x.change = Some(change);
            x
        })
    };
    let o = two(10_000, 20_000, 69_000);
    let r = two(20_000, 10_000, 68_000);
    assert_eq!(judge(&o, &r, true).unwrap().result, Outcome::OnlyFee);

    let ordered = |first_is_payee| {
        build(&{
            let mut x = base();
            x.recipients = if first_is_payee {
                vec![(payee(), 10_000), (other_payee(), 20_000)]
            } else {
                vec![(other_payee(), 20_000), (payee(), 10_000)]
            };
            x.change = Some(69_000 - u64::from(!first_is_payee) * 1_000);
            x
        })
    };
    assert_eq!(
        judge(&ordered(true), &ordered(false), true).unwrap().result,
        Outcome::OnlyFee
    );
}

/// Invariant: An input the two transactions share but state with different amounts is more than a fee bump.
/// Regression: One side's amount is taken for both, so a fee is shown from an amount the other contradicts.
/// Owner: domain
#[test]
fn shared_amount_stated_differently() {
    let state = |p: &Psbt, v: u64| {
        edit(p, |x| {
            x.inputs[0].non_witness_utxo = None;
            x.inputs[0].witness_utxo.as_mut().unwrap().value = Amount::from_sat(v);
        })
    };
    let o = state(&original(), 100_000);
    let r = state(&bumped(1_000), 100_500);
    assert_eq!(more(&o, &r), ["B4"]);
}

/// Invariant: A replacement that spends one outpoint twice is more than a fee bump, naming the outpoint and the side.
/// Regression: An input listed twice is counted twice, so the fee is wrong and the transaction invalid.
/// Owner: domain
#[test]
fn outpoint_spent_twice() {
    let r = edit(&bumped(1_000), |x| {
        x.unsigned_tx.input.push(x.unsigned_tx.input[0].clone());
        x.inputs.push(x.inputs[0].clone());
    });
    let b = judge(&original(), &r, true).unwrap();
    assert_eq!(b.result, Outcome::MoreChanged);
    assert_eq!(
        b.lines[0],
        Line::SpentTwice {
            outpoint: outpoint(&r, 0),
            side: Which::Second
        }
    );
}

/// Invariant: An output in the change's place paying another script is a payment, not change.
/// Regression: An output is taken as change by its position rather than its script and key origin.
/// Owner: domain
#[test]
fn spoofed_change_is_a_payment() {
    let r = edit(&bumped(1_000), |x| {
        x.unsigned_tx.output[1].script_pubkey = other_payee();
    });
    assert_eq!(more(&original(), &r), ["B10"]);
}

/// Invariant: A transaction compared with itself, or with one that spends none of its inputs, gives no fee bump result.
/// Regression: Two unrelated transactions, or the same one twice, are judged as a replacement.
/// Owner: domain
#[test]
fn no_result_for_one_transaction_or_unrelated_ones() {
    assert!(judge(&original(), &original(), true).is_none());
    let other = build(&{
        let mut b = base();
        b.input_value = 90_000;
        b.change = Some(39_000);
        b
    });
    assert!(judge(&original(), &other, true).is_none());
}

/// Invariant: Bitcoin Core's bumpfee replacement is only a fee bump, and its finished original, read as Decode reads it, gives the same fees.
/// Regression: Faraday's fee bump rules only work on the transactions its own builder makes.
/// Owner: domain
#[test]
fn bitcoin_cores_replacement_only_raises_the_fee() {
    let original = core_psbt("bump-core-original.psbt");
    let replacement = core_psbt("bump-core-replacement.psbt");
    // The change output carries its key origin, which is how it is known as
    // the key's own.
    assert!(!original.inner().outputs[1].bip32_derivation.is_empty());
    let b = judge(&original, &replacement, true).expect("applies");
    assert_eq!(b.result, Outcome::OnlyFee, "{:?}", b.lines);
    assert!(b.lines.is_empty());
    assert_eq!(b.added_inputs, 0);
    assert!(b.signalled);
    assert!(b.replacement_fee.unwrap().sat > b.original_fee.unwrap().sat);

    // The finished payment, read as Decode reads it, gets its amounts from
    // the replacement and gives the same result.
    let mut finished = core_finished();
    bump::fill_amounts(&mut finished, &replacement);
    let f = judge(&finished, &replacement, true).expect("applies");
    assert_eq!(f.result, Outcome::OnlyFee, "{:?}", f.lines);
    assert_eq!(f.original_fee, b.original_fee);
    assert_eq!(f.replacement_fee, b.replacement_fee);
}

/// Invariant: Bitcoin Core's bumpfee replacement that adds an input is only a fee bump with one input added, from the PSBT and from the finished original alike.
/// Regression: A Core replacement that adds an input is called more than a fee bump.
/// Owner: domain
#[test]
fn bitcoin_cores_replacement_with_an_added_input() {
    let original = core_psbt("bump-core-original.psbt");
    let added = core_psbt("bump-core-added.psbt");
    let b = judge(&original, &added, true).expect("applies");
    assert_eq!(b.result, Outcome::OnlyFee, "{:?}", b.lines);
    assert_eq!(b.added_inputs, 1);

    let mut finished = core_finished();
    bump::fill_amounts(&mut finished, &added);
    let f = judge(&finished, &added, true).expect("applies");
    assert_eq!(f.result, Outcome::OnlyFee, "{:?}", f.lines);
    assert_eq!(f.added_inputs, 1);
}

/// Invariant: Bitcoin Core's original and replacement cannot be told without the key loaded, with change not loaded among the lines.
/// Regression: Without the key, Core's change is taken as the person's and the pair called a fee bump.
/// Owner: domain
#[test]
fn bitcoin_cores_pair_cannot_be_told_without_the_key() {
    let original = core_psbt("bump-core-original.psbt");
    for name in ["bump-core-replacement.psbt", "bump-core-added.psbt"] {
        let b = judge(&original, &core_psbt(name), false).expect("applies");
        assert_eq!(b.result, Outcome::CannotTell, "{name}");
        assert!(ids(&b).contains(&"U2"), "{name}: {:?}", ids(&b));
    }
}

/// Invariant: A replacement that moves the change from the single-key account into a registered multisig of the person's is more than a fee bump.
/// Regression: Change into another wallet of the person's is taken as the spent wallet's own, so it passes as a fee bump.
/// Owner: domain
/// A replacement that moves the change from the single-key account into a
/// registered multisig of the person's takes the change out of the wallet
/// being spent, so it is not "only the fee is raised".
#[test]
fn change_moved_into_your_registered_multisig_is_more_than_a_fee_bump() {
    use super::common::builder::{multisig_policy, with_multisig_output};
    use super::common::{ABANDON, ZOO, master};
    use faraday_bip::keys::Network;
    use faraday_crypto::work::Compute;
    use faraday_psbt::diff::Side;
    use faraday_psbt::{Context, KeyRef, inspect};
    let net = Network::Regtest;
    let c = Compute::unchecked();
    let (abandon, zoo) = (master(ABANDON, net), master(ZOO, net));
    let wallets = [multisig_policy(&[&abandon, &zoo], 2, net)];
    let o = original();
    let mut b = base();
    b.change = None;
    let r = with_multisig_output(build(&b), &[&abandon, &zoo], 2, net, 48_000);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: net,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let (io, ir) = (inspect(&c, &o, &ctx), inspect(&c, &r, &ctx));
    let side = |psbt, inspection| Side {
        psbt,
        inspection,
        psbt_version: Some(0),
    };
    let judged = bump::judge(side(&o, &io), side(&r, &ir), &[fp()]).expect("a replacement");
    assert_ne!(judged.result, Outcome::OnlyFee, "lines {:?}", judged.lines);
}
