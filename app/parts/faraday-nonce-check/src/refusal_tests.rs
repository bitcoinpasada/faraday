//! A file that states a false output is refused by the check, never passed and never a panic
//! (`docs/FLOWS.md`, Nonce check: an input whose `witness_utxo` or previous transaction states
//! another output than it spends).

use faraday_app_test::{TestView, test_compute};
use faraday_bip::bitcoin::{Amount, TapSighashType};
use faraday_psbt::Psbt;
use faraday_psbt::verify::Verdict;
use faraday_testkit::{TestSeed, read_psbt, spend, spend_signed_over};

use crate::Headline;

use crate::check_here;

/// The key that signed [`TAPMULTI`] with the "zoo" key (`tools/vectors/psbt/README.md`).
const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// A taproot spend signed on its script path (`tools/vectors/psbt/`).
const TAPMULTI: &str = include_str!("../../../../tools/vectors/psbt/wallet-tapmulti-signed.psbt");

/// Invariant: A cosigned spend whose input states another amount than it spends is refused by the check (a signature over the stated amount reads wrong, or the stated output disagrees with its previous transaction); the same spend as signed is not.
/// Regression: An input whose `witness_utxo` stated a false output passed the nonce check (main 0bf2afb5b).
/// Owner: app
#[test]
fn a_false_stated_output_is_refused() {
    let (_, bytes) = spend().expect("the savings spend");
    let honest = Psbt::from(read_psbt(&bytes).expect("a psbt"));
    let tv = TestView::device();
    let cx = tv.ctx();
    assert!(!check_here(cx.compute, cx.view.session, &honest).refused(false));

    let mut forged = honest.clone();
    for input in &mut forged.inner_mut().inputs {
        let utxo = input
            .witness_utxo
            .as_mut()
            .expect("a segwit input states its output");
        utxo.value += Amount::from_sat(1);
    }
    assert!(check_here(cx.compute, cx.view.session, &forged).refused(false));
}

/// Invariant: A cosigner's signature made over a falsely raised `witness_utxo`, beside the true previous transaction of the spent txid, is checked over the previous transaction's output a node reads: it reads Invalid, the input counts as disagreeing, the headline says a signature is wrong and the check is refused.
/// Regression: A signature over the stated amount passed the nonce check beside the true previous transaction, the spent output being read from `witness_utxo` (main 0bf2afb5b).
/// Owner: app
#[test]
fn a_signature_over_a_falsely_stated_amount_is_refused() {
    let (_, bytes) = spend().expect("the savings spend");
    let honest = read_psbt(&bytes).expect("a psbt");
    // The signer is shown the raised amount alone; the true previous transaction goes back in
    // after it signed.
    let signed = spend_signed_over(|psbt| {
        for input in &mut psbt.inputs {
            if let Some(utxo) = input.witness_utxo.as_mut() {
                utxo.value += Amount::from_sat(1);
            }
            input.non_witness_utxo = None;
        }
    })
    .expect("the cosigner signs the raised amount");
    let mut forged = Psbt::from(read_psbt(&signed).expect("a psbt"));
    for (input, true_one) in forged.inner_mut().inputs.iter_mut().zip(&honest.inputs) {
        input.non_witness_utxo = true_one.non_witness_utxo.clone();
    }
    let tv = TestView::device();
    let cx = tv.ctx();
    let check = check_here(cx.compute, cx.view.session, &forged);
    assert!(!check.rows.is_empty(), "the cosigner's signature is read");
    assert!(
        check.rows.iter().all(|r| r.verdict == Verdict::Invalid),
        "a signature over the stated amount is wrong against the previous transaction"
    );
    assert_eq!(check.disagree, 1);
    assert_eq!(check.headline(), Headline::Wrong);
    assert!(check.refused(false));
}

/// Invariant: A taproot signature under ANYONECANPAY on an input whose previous transaction is of another txid, with its signer's key loaded so the signature is made again here, is checked without a panic and refused: its output cannot be read.
/// Regression: A taproot ANYONECANPAY input with a false spent output panicked the nonce check (main 033f05918).
/// Owner: app
#[test]
fn a_taproot_anyonecanpay_signature_over_a_false_output_is_refused() {
    let mut psbt = Psbt::parse_base64(test_compute(), TAPMULTI.trim()).expect("a psbt");
    let other = psbt.unsigned_tx().clone();
    let mut signed = 0;
    for input in &mut psbt.inner_mut().inputs {
        for sig in input.tap_script_sigs.values_mut() {
            sig.sighash_type = TapSighashType::AllPlusAnyoneCanPay;
            signed += 1;
        }
        if let Some(sig) = input.tap_key_sig.as_mut() {
            sig.sighash_type = TapSighashType::AllPlusAnyoneCanPay;
            signed += 1;
        }
        input.non_witness_utxo = Some(other.clone());
    }
    assert!(signed > 0, "the vector carries a taproot signature");
    // The "abandon" key signed the vector: loaded, its fingerprint matches the key origins and the
    // signatures are made again here, which reads the spent output for each.
    let tv = TestView::device().with_key(TestSeed {
        name: "abandon",
        words: ABANDON,
    });
    let cx = tv.ctx();
    let check = check_here(cx.compute, cx.view.session, &psbt);
    assert!(!check.rows.is_empty(), "the signatures are read");
    assert!(check.unread > 0, "the false output reads as unread");
    assert!(!check.sound());
    assert!(check.refused(false));
}
