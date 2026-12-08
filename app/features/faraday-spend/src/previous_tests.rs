//! The previous transactions (WALLETS 3.3): what taking a finished transaction as the previous one of an input does to the spend.

use faraday_app_test::TestView;
use faraday_bip::bitcoin::{self, OutPoint, Transaction, TxIn, TxOut, absolute, transaction};
use faraday_kernel::StepFlow;
use faraday_port::bytes::Bytes;
use faraday_psbt::WarningKind;
use faraday_strings::EN;
use faraday_testkit::{kits, test_seeds, unsigned};

use crate::problem::Cause;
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

/// Invariant: A previous transaction does not replace an amount the spend states differently: it is refused, naming the input whose stated output it contradicts, and the amount is still unchecked.
/// Regression: A previous transaction written over a stated witness_utxo hid a false amount behind a hash that proves only the other output.
/// Owner: app
#[test]
fn a_previous_transaction_that_contradicts_a_stated_amount_is_refused() {
    let tv = view();
    let (psbt, previous) = two_inputs(Some(1));
    let mut s = at_review(&tv, psbt);
    add_previous(&mut s, &tv, &previous);
    assert!(unverified(&s));
    let named = Cause::PrevDisagree(0).words(&EN);
    assert!(
        drawn_lines(&s, &tv)
            .iter()
            .any(|(k, t)| *k == "refused" && t == named.as_str()),
        "{:?}",
        drawn_lines(&s, &tv)
    );
}

/// The spend of `two_inputs(None)` with each input asking `ALL|ANYONECANPAY`.
fn anyone_can_pay() -> (Vec<u8>, Vec<u8>) {
    let (psbt, previous) = two_inputs(None);
    let psbt = tweaked(&psbt, |p| {
        for input in &mut p.inputs {
            input.sighash_type = Some(bitcoin::psbt::PsbtSighashType::from_u32(0x81));
        }
    });
    (psbt, previous)
}

/// Invariant: A previous transaction checks the amounts of a spend whose inputs ask `ALL|ANYONECANPAY`, which signs with a caution: the copy it is merged as asks what the spend asks, so no sighash field is said to differ.
/// Regression: Every previous transaction of such a spend was refused as asking another sighash, so the amounts stayed unchecked and the spend could not be signed.
/// Owner: app
#[test]
fn a_previous_transaction_checks_a_spend_that_asks_anyone_can_pay() {
    let tv = view();
    let (psbt, previous) = anyone_can_pay();
    let mut s = at_review(&tv, psbt);
    assert!(unverified(&s));
    add_previous(&mut s, &tv, &previous);
    assert!(!unverified(&s), "{:?}", drawn_lines(&s, &tv));
    assert!(!drawn_lines(&s, &tv).iter().any(|(k, _)| *k == "refused"));
}

/// Invariant: A file that asks another sighash of an input than the spend asks is refused and named, a spend asking `ALL|ANYONECANPAY` included.
/// Regression: The comparison of sighash fields was loosened so that a previous transaction could pass it, and a file answering another question merged.
/// Owner: app
#[test]
fn a_file_asking_another_sighash_is_refused() {
    let tv = view();
    let (psbt, _) = anyone_can_pay();
    let mut s = at_review(&tv, psbt.clone());
    let before = s.open().expect("opened").work.spend.psbt.clone();
    let other = tweaked(&psbt, |p| {
        p.inputs[0].sighash_type = Some(bitcoin::psbt::PsbtSighashType::from_u32(0x01));
    });
    let _ = s.own(
        Own::Collect {
            name: faraday_port::Text::of("cosigner.psbt"),
            bytes: Bytes::new(other),
        },
        &tv.ctx(),
    );
    assert_eq!(s.open().expect("opened").work.spend.psbt, before);
    let named = EN.wallet_sighash_field_other.replace("{}", "cosigner.psbt");
    assert!(
        drawn_lines(&s, &tv)
            .iter()
            .any(|(k, t)| *k == "refused" && *t == named),
        "{:?}",
        drawn_lines(&s, &tv)
    );
}

/// Invariant: The same previous transaction added again changes nothing and is not refused: the card says the file has nothing the spend lacks.
/// Regression: A second add of a transaction already taken was refused as contradicting the output it had itself stated.
/// Owner: app
#[test]
fn the_same_previous_transaction_added_twice_changes_nothing() {
    let tv = view();
    let (psbt, previous) = two_inputs(None);
    let mut s = at_review(&tv, psbt);
    add_previous(&mut s, &tv, &previous);
    let once = s.open().expect("opened").work.spend.psbt.clone();
    add_previous(&mut s, &tv, &previous);
    assert_eq!(s.open().expect("opened").work.spend.psbt, once);
    assert!(!unverified(&s));
    let lines = drawn_lines(&s, &tv);
    let nothing = EN.collect_has_nothing.replace("{}", "funding.tx");
    assert!(lines.iter().any(|(_, t)| *t == nothing), "{lines:?}");
    assert!(
        !lines
            .iter()
            .any(|(_, t)| *t == Cause::PrevDisagree(0).words(&EN).as_str()
                || *t == Cause::PrevDisagree(1).words(&EN).as_str()),
        "{lines:?}"
    );
}
