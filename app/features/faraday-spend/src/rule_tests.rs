//! Spend's rules on what a signature set is worth: the tally of a MuSig2 input's participants, a
//! file that lies about an input, the aggregate, and the part file the Outbox keeps for the next
//! signer.

use faraday_app_test::TestView;
use faraday_bip::bitcoin::{Amount, ScriptBuf, Transaction, TxOut};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::{FileId, StepFlow};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::shared::session::Change;
use faraday_port::bytes::Bytes;
use faraday_testkit::{kits, musig_unsigned, unsigned};

use crate::collect::file_lies;
use crate::spend::{Partial, Tally};
use crate::{Own, Spend};

fn fp(n: u8) -> Fingerprint {
    Fingerprint([n; 4])
}

/// Invariant: A master counts as signed only when every one of its keys has signed on every input; one whose partial is only the file's word is not counted, and one whose partial fails is still to sign.
/// Regression: A master with one key signed and another open, or whose partial does not verify, is counted as signed, so a transaction is shown complete that no node accepts.
/// Owner: app
#[test]
fn a_master_counts_only_as_far_as_its_worst_key() {
    let t = Tally::of(&[
        (fp(1), Partial::Here),
        (fp(1), Partial::Open),
        (fp(2), Partial::Aggregate),
        (fp(3), Partial::Word),
        (fp(4), Partial::Fails),
        (fp(4), Partial::Here),
    ]);
    assert_eq!(t.counted, [fp(2)]);
    assert_eq!(t.to_sign, [fp(1), fp(4)]);
    assert_eq!(t.in_file, [fp(3)]);
    assert_eq!(t.failed, [fp(4)]);
}

fn parsed(tv: &TestView, bytes: &[u8]) -> faraday_psbt::Psbt {
    faraday_psbt::Psbt::parse_bytes(tv.ctx().compute, bytes).expect("a PSBT")
}

/// Invariant: A file whose output for an input differs from the spend's is refused as lying, naming whether its statement was bare (neither side proved it) or false against a previous transaction the spend holds; a file that agrees is not refused.
/// Regression: A collected file states another amount for an input and its signatures are merged under it, so the person signs a fee they never saw.
/// Owner: app
#[test]
fn a_file_stating_another_output_for_an_input_is_refused() {
    let tv = TestView::device();
    let psbt = parsed(&tv, &unsigned(&kits()[0]).expect("a spend"));
    let mut own = psbt.inner().clone();
    let out = TxOut {
        value: Amount::from_sat(50_000),
        script_pubkey: ScriptBuf::new(),
    };
    own.inputs[0].non_witness_utxo = None;
    own.inputs[0].witness_utxo = Some(out.clone());
    let mut file = own.clone();
    assert_eq!(file_lies(&own, &file), None);
    // Neither side holds the previous transaction: the statements differ, and nothing proves one.
    file.inputs[0].witness_utxo = Some(TxOut {
        value: Amount::from_sat(60_000),
        ..out.clone()
    });
    assert_eq!(file_lies(&own, &file), Some((0, true)));
    // The spend holds the previous transaction its input names: the file's statement is false.
    let prev = Transaction {
        version: faraday_bip::bitcoin::transaction::Version::TWO,
        lock_time: faraday_bip::bitcoin::absolute::LockTime::ZERO,
        input: Vec::new(),
        output: vec![out],
    };
    own.unsigned_tx.input[0].previous_output.txid = prev.compute_txid();
    own.unsigned_tx.input[0].previous_output.vout = 0;
    own.inputs[0].non_witness_utxo = Some(prev);
    assert_eq!(file_lies(&own, &file), Some((0, false)));
}

/// Invariant: No aggregate signature is written for a MuSig2 input where a participant has no partial signature in the file.
/// Regression: The aggregate is made from the partials that are there, writes a signature that does not verify and the input reads as signed.
/// Owner: app
#[test]
fn no_aggregate_is_written_for_a_round_missing_a_partial() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let mut s = Spend::new();
    let _ = s.own(
        Own::Offer {
            name: faraday_port::Text::of("musig.psbt"),
            bytes: Bytes::new(musig_unsigned().expect("the MuSig2 spend")),
        },
        &cx,
    );
    let o = s.open.as_mut().expect("opened");
    let before = o.work.spend.psbt.clone();
    let inspection = o.work.inspection.clone();
    assert!(!o.work.spend.aggregate_musig(&cx, &inspection));
    assert_eq!(o.work.spend.psbt, before);
}

fn takes(fx: faraday_kernel::FlowFx<Spend>) -> (Vec<(u32, FileId)>, usize) {
    let seen = faraday_app_test::seen(fx);
    let mut reads = Vec::new();
    let mut puts = 0;
    for change in seen.changes {
        let (any, _) = faraday_app_test::changed(change);
        match any {
            AnyChange::Session(Change::TakeFile(t)) => reads.push((reads.len() as u32, t.0)),
            AnyChange::Session(Change::PutOutbox(_)) => puts += 1,
            _ => {}
        }
    }
    (reads, puts)
}

/// Invariant: The part file waiting in the Outbox is read, and what is done with it holds only while that same file still waits under the name; where it was replaced or taken meanwhile, the spend reads again and puts nothing on the old read.
/// Regression: The part file is put over (or beside) a file that is no longer the one that was read, so another spend's file is replaced or a name is taken twice.
/// Owner: app
#[test]
fn the_part_files_answer_is_dropped_when_the_waiting_file_changed() {
    let first = TestView::device().with_outbox_named("pay-part.psbt");
    let cx = first.ctx();
    let mut s = Spend::new();
    let _ = s.own(
        Own::Offer {
            name: faraday_port::Text::of("pay-unsigned.psbt"),
            bytes: Bytes::new(unsigned(&kits()[0]).expect("a spend")),
        },
        &cx,
    );
    // More signatures are needed, a file waits under the part name: it is read.
    let (reads, puts) = takes(s.part_out(&cx));
    assert_eq!((reads.len(), puts), (1, 0));
    let ticket = s.ticket;
    let waiting = || Bytes::new(b"not a psbt".to_vec());
    // The file was replaced meanwhile (another handle under the same name): read again, no put.
    let later = TestView::device()
        .with_outbox_named("other.psbt")
        .with_outbox_named("pay-part.psbt");
    let (reads, puts) = takes(s.waiting_answered(ticket, Ok(waiting()), &later.ctx()));
    assert_eq!((reads.len(), puts), (1, 0));
    // The file read again is the one that waits: it is a file of another transaction, and the
    // part goes beside it.
    let ticket = s.ticket;
    let (reads, puts) = takes(s.waiting_answered(ticket, Ok(waiting()), &later.ctx()));
    assert_eq!((reads.len(), puts), (0, 1));
}
