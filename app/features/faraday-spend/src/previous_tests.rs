//! The previous transactions (WALLETS 3.3): the card Review draws where an input's amount cannot
//! be checked without one, and what a press on a finished transaction of Files does to the spend.

use faraday_app_test::TestView;
use faraday_bip::bitcoin::{self, OutPoint, Transaction, TxIn, TxOut, absolute, transaction};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::shared::session::{Change, FileKind};
use faraday_kernel::{FlowFx, StepFlow};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::bytes::Bytes;
use faraday_present::{FlowPress, ShowFlow};
use faraday_psbt::WarningKind;
use faraday_strings::EN;
use faraday_testkit::{kits, test_seeds, unsigned};

use crate::review_tests::{at_review, drawn_lines, tweaked};
use crate::{Own, Press, Spend};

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
        .with_inbox_file("funding.tx", FileKind::Transaction)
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

/// The press the card's row for a previous transaction draws.
fn drawn_previous(s: &Spend, tv: &TestView) -> Option<Press> {
    tv.showing(|view, show| {
        ShowFlow::card(s, view, show)
            .0
            .into_iter()
            .filter_map(|b| match b {
                Block::Rows(rows) => Some(rows),
                _ => None,
            })
            .flatten()
            .find_map(|r| match r.offered {
                Offered::Yes(FlowPress::Own(p @ Press::Previous(_))) => Some(p),
                _ => None,
            })
    })
}

/// Presses the drawn row and answers the session's `TakeFile` with `bytes`.
fn add_previous(s: &mut Spend, tv: &TestView, bytes: &[u8]) {
    let press = drawn_previous(s, tv).expect("the card draws a row");
    let Press::Previous(id) = press else {
        unreachable!("drawn_previous finds only this press");
    };
    let fx: FlowFx<Spend> = s.own(Own::Press(press), &tv.ctx());
    let asked = faraday_app_test::seen(fx)
        .changes
        .into_iter()
        .any(|c| matches!(faraday_app_test::changed(c).0, AnyChange::Session(Change::TakeFile(t)) if t.0 == id));
    assert!(asked, "the press asks the session for the file");
    let _ = s.own(
        Own::TakenPrevious(id, Ok(Bytes::new(bytes.to_vec()))),
        &tv.ctx(),
    );
}

/// Invariant: Review draws the previous transactions where an input's amount cannot be checked, one row for each finished transaction of Files, and a press on it takes that transaction as the previous one of the inputs that spend it, so the amount is checked and the card goes.
/// Regression: A transaction of two inputs that state their amounts only as a witness_utxo was refused with no way to bring the previous transaction in from Files, so it could not be signed.
/// Owner: app
#[test]
fn a_finished_transaction_of_files_checks_the_amounts_it_funds() {
    let tv = view();
    let (psbt, previous) = two_inputs(None);
    let mut s = at_review(&tv, psbt);
    assert!(unverified(&s));
    let lines = drawn_lines(&s, &tv);
    assert!(
        lines
            .iter()
            .any(|(k, t)| *k == "plain" && t == EN.step_previous_head)
    );
    assert!(
        lines
            .iter()
            .any(|(k, t)| *k == "row" && t.starts_with("funding.tx | "))
    );
    add_previous(&mut s, &tv, &previous);
    assert!(!unverified(&s), "the amounts are checked");
    assert!(
        !drawn_lines(&s, &tv)
            .iter()
            .any(|(_, t)| t == EN.step_previous_head)
    );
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
