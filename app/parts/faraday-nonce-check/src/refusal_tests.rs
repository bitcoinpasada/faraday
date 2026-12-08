//! A file that states a false output is refused by the check, never passed and never a panic
//! (`docs/FLOWS.md`, Nonce check: an input whose `witness_utxo` or previous transaction states
//! another output than it spends).

use faraday_app_test::{TestView, test_compute};
use faraday_bip::bitcoin::{Amount, TapSighashType};
use faraday_psbt::Psbt;
use faraday_testkit::{read_psbt, spend};

use crate::check_here;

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

/// Invariant: A taproot signature under ANYONECANPAY on an input whose previous transaction is of another txid is checked without a panic and refused: its output cannot be read.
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
    let tv = TestView::device();
    let cx = tv.ctx();
    let check = check_here(cx.compute, cx.view.session, &psbt);
    assert!(check.unread > 0, "the false output reads as unread");
    assert!(check.refused(false));
}
