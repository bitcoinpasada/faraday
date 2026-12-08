//! The previous transactions (WALLETS 3.3): what taking a finished transaction as the previous one of an input does to the spend.

use faraday_app_test::TestView;
use faraday_bip::bitcoin::{self, OutPoint, Transaction, TxIn, TxOut, absolute, transaction};
use faraday_kernel::StepFlow;
use faraday_port::bytes::Bytes;
use faraday_psbt::WarningKind;
use faraday_strings::EN;
use faraday_testkit::{kits, test_seeds, unsigned};

use crate::review_tests::{at_review, drawn_lines, tweaked};
use crate::{Own, Spend};

/// A transaction with two outputs to `script`, large enough to fund the spend.
fn funding(script: bitcoin::ScriptBuf) -> Transaction {
    Transaction {
        version: transaction::Version::TWO,
        lock_time: absolute::LockTime::ZERO,
        input: vec![TxIn::default()],
        output: vec![
            TxOut {
                value: bitcoin::Amount::from_sat(100_000_000),
                script_pubkey: script.clone(),
            },
            TxOut {
                value: bitcoin::Amount::from_sat(100_000_000),
                script_pubkey: script,
            },
        ],
    }
}

/// A spend of two inputs, both of `previous`'s outputs and each stating its amount only as a
/// `witness_utxo` (`stated` for the first), with `previous` as its raw bytes.
fn two_inputs(stated: Option<u64>) -> (Vec<u8>, Vec<u8>) {
    let base = unsigned(&kits()[1]).expect("a spend");
    let script = faraday_psbt::Psbt::parse_bytes(faraday_app_test::test_compute(), &base)
        .expect("a PSBT")
        .inner()
        .inputs[0]
        .witness_utxo
        .as_ref()
        .expect("a stated output")
        .script_pubkey
        .clone();
    let previous = funding(script);
    let txid = previous.compute_txid();
    let bytes = tweaked(&base, |p| {
        let mut first = p.inputs[0].clone();
        first.non_witness_utxo = None;
        let mut second = first.clone();
        first.witness_utxo = Some(TxOut {
            value: bitcoin::Amount::from_sat(stated.unwrap_or(100_000_000)),
            script_pubkey: previous.output[0].script_pubkey.clone(),
        });
        second.witness_utxo = Some(previous.output[1].clone());
        let mut txin = p.unsigned_tx.input[0].clone();
        txin.previous_output = OutPoint::new(txid, 0);
        p.unsigned_tx.input = vec![txin.clone(), txin];
        p.unsigned_tx.input[1].previous_output = OutPoint::new(txid, 1);
        p.inputs = vec![first, second];
    });
    (bytes, bitcoin::consensus::encode::serialize(&previous))
}

fn view() -> TestView {
    TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[1].clone())
}

fn unverified(s: &Spend) -> bool {
    s.open()
        .expect("opened")
        .work
        .inspection
        .warnings
        .iter()
        .any(|w| w.kind == WarningKind::AmountUnverified)
}

/// Hands the spend the finished transaction `bytes` as `funding.tx`, as the Files area does.
fn add_previous(s: &mut Spend, tv: &TestView, bytes: &[u8]) {
    let _ = s.own(
        Own::Previous {
            name: faraday_port::Text::of("funding.tx"),
            bytes: Bytes::new(bytes.to_vec()),
        },
        &tv.ctx(),
    );
}

/// Invariant: A finished transaction taken as a previous transaction checks the amounts it funds: the inputs that spend it are no longer unchecked.
/// Regression: A transaction of two inputs that state their amounts only as a witness_utxo was refused with no way to bring the previous transaction in from Files, so it could not be signed.
/// Owner: app
#[test]
fn a_finished_transaction_of_files_checks_the_amounts_it_funds() {
    let tv = view();
    let (psbt, previous) = two_inputs(None);
    let mut s = at_review(&tv, psbt);
    assert!(unverified(&s));
    add_previous(&mut s, &tv, &previous);
    assert!(!unverified(&s), "the amounts are checked");
}

/// Invariant: A transaction no input spends is refused and named, and the spend stays as it was.
/// Regression: Any file taken as a previous transaction was kept without its hash being checked against the outpoints spent.
/// Owner: app
#[test]
fn a_transaction_no_input_spends_is_refused() {
    let tv = view();
    let (psbt, _) = two_inputs(None);
    let mut s = at_review(&tv, psbt);
    let other = funding(bitcoin::ScriptBuf::new());
    let mut other = other;
    other.lock_time = absolute::LockTime::from_height(7).expect("a height");
    add_previous(&mut s, &tv, &bitcoin::consensus::encode::serialize(&other));
    assert!(unverified(&s));
    let said = drawn_lines(&s, &tv).into_iter().any(|(k, t)| {
        k == "refused" && t == EN.step_previous_not_spent.replace("{}", "funding.tx")
    });
    assert!(said, "{:?}", drawn_lines(&s, &tv));
}

/// Invariant: A previous transaction does not replace an amount the spend states differently: the file is refused, named, and the amount is still unchecked.
/// Regression: A previous transaction written over a stated witness_utxo hid a false amount behind a hash that proves only the other output.
/// Owner: app
#[test]
fn a_previous_transaction_that_contradicts_a_stated_amount_is_refused() {
    let tv = view();
    let (psbt, previous) = two_inputs(Some(1));
    let mut s = at_review(&tv, psbt);
    add_previous(&mut s, &tv, &previous);
    assert!(unverified(&s));
    assert!(
        drawn_lines(&s, &tv).iter().any(|(k, _)| *k == "refused"),
        "{:?}",
        drawn_lines(&s, &tv)
    );
}
