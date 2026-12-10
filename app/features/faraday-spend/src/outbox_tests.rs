//! What goes to the Outbox and what does not: no part file for a Collect that changed nothing, no
//! file of a spend the nonce check holds, and the wording of a Collect that merged.

use faraday_app_test::TestView;
use faraday_kernel::shared::AnyChange;
use faraday_kernel::shared::session::Change;
use faraday_kernel::{FlowFx, StepFlow, Ticket};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_testkit::{kits, spend, test_seeds, unsigned};

use crate::outbox::{OutWait, Piece};
use crate::review_tests::{at_review, tweaked};
use crate::sign_tests::reviewed;
use crate::{Own, Spend};

/// The kinds of change a press or answer asked of the session: `put` and `remove`.
fn asked(fx: FlowFx<Spend>) -> (usize, usize) {
    let (mut put, mut remove) = (0, 0);
    for c in faraday_app_test::seen(fx).changes {
        match faraday_app_test::changed(c).0 {
            AnyChange::Session(Change::PutOutbox(_)) => put += 1,
            AnyChange::Session(Change::RemoveFile(_)) => remove += 1,
            _ => {}
        }
    }
    (put, remove)
}

fn collect(s: &mut Spend, tv: &TestView, bytes: Vec<u8>) -> FlowFx<Spend> {
    s.own(
        Own::Collect {
            name: Text::of("other.psbt"),
            bytes: Bytes::new(bytes),
        },
        &tv.ctx(),
    )
}

/// Invariant: A Collect of a file for another transaction is refused and puts no part file in the Outbox.
/// Regression: Every Collect plans a part file, so a refused one leaves "-part.psbt" holding the unsigned PSBT that no signing made.
/// Owner: app
#[test]
fn a_refused_collect_puts_no_part_file() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let mut s = at_review(&tv, unsigned(&kits()[0]).expect("a spend"));
    let fx = collect(&mut s, &tv, unsigned(&kits()[1]).expect("another spend"));
    assert!(s.open().expect("opened").work.error.is_some());
    assert_eq!(asked(fx), (0, 0));
}

/// Invariant: A Collect of a file that carries something this copy lacks, though no signer is counted from it, is not said to have nothing this copy lacks.
/// Regression: A file that changed the PSBT is answered "has nothing this copy lacks", so the person drops a file that was merged.
/// Owner: app
#[test]
fn a_collect_that_merged_is_not_said_to_add_nothing() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let (plain, _) = spend().expect("the Savings spend");
    let mut s = at_review(&tv, plain.clone());
    let more = tweaked(&plain, |p| {
        p.unknown.insert(
            faraday_bip::bitcoin::psbt::raw::Key {
                type_value: 0xf0,
                key: vec![1],
            },
            vec![2],
        );
    });
    let before = s.open().expect("opened").work.spend.psbt.clone();
    let _ = collect(&mut s, &tv, more);
    let o = s.open().expect("opened");
    assert_ne!(o.work.spend.psbt, before, "the file merged");
    assert!(o.work.error.is_none());
}

fn waiting_for(s: &mut Spend, piece: Piece, bytes: &[u8]) -> Ticket {
    s.begin_out(OutWait {
        piece,
        name: Text::of("spend-signed.psbt"),
        bytes: Some(bytes.to_vec()),
        recorded: false,
        read: Some(faraday_kernel::FileId::minted(0)),
    })
}

/// Invariant: A file read that is answered after the nonce check held the spend puts nothing in the Outbox, though the spend is reviewed and the bytes are its own.
/// Regression: The signed PSBT of a held spend is put because its read was answered after the hold took the files back.
/// Owner: app
#[test]
fn a_waiting_answer_after_a_nonce_hold_puts_nothing() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_outbox_named("spend-signed.psbt");
    let mut s = reviewed(&tv, unsigned(&kits()[0]).expect("a spend"));
    let bytes = s
        .open()
        .expect("opened")
        .work
        .spend
        .out_bytes()
        .expect("the spend's bytes");
    let ticket = waiting_for(&mut s, Piece::Signed, &bytes);
    // Reviewed and the same bytes: only the hold is left to stop the put.
    assert!(
        s.open()
            .expect("opened")
            .work
            .current_for(Piece::Signed, &bytes)
    );
    if let Some(o) = s.open.as_mut() {
        o.work.spend.nonce_hold = true;
    }
    let fx = s.own(
        Own::Waiting {
            ticket,
            got: Ok(Bytes::new(b"another file".to_vec())),
        },
        &tv.ctx(),
    );
    assert_eq!(asked(fx), (0, 0));
}

/// Invariant: A put answered after the nonce check held the spend is taken back and not recorded as the spend's file.
/// Regression: A file put before the hold stays in the Outbox and is recorded, so the held spend has a signed file out.
/// Owner: app
#[test]
fn a_put_answered_after_a_nonce_hold_is_taken_back() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_outbox_named("spend-signed.psbt");
    let mut s = at_review(&tv, unsigned(&kits()[0]).expect("a spend"));
    let ticket = waiting_for(&mut s, Piece::Signed, b"signed bytes");
    if let Some(o) = s.open.as_mut() {
        o.work.spend.nonce_hold = true;
    }
    let fx = s.own(Own::Put { ticket, ok: true }, &tv.ctx());
    assert_eq!(asked(fx), (0, 1));
    assert!(s.open().expect("opened").work.out_names.signed.is_none());
}

/// Invariant: The signed file and the transaction file wait for the Outbox at once and each answer lands under its own ticket; asking the signed file again makes the first ask's answer land nowhere, and a cancel drops them all.
/// Regression: One counter served every file, so the second file's ask ended the first's wait, or a put asked again was recorded twice from its earlier answer.
/// Owner: app
#[test]
fn files_wait_at_once_and_a_later_ask_of_one_drops_only_its_earlier_answer() {
    use faraday_kernel::StepFlow;
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_outbox_named("spend-signed.psbt");
    let mut s = at_review(&tv, unsigned(&kits()[0]).expect("a spend"));
    let first = waiting_for(&mut s, Piece::Signed, b"signed bytes");
    let tx = waiting_for(&mut s, Piece::Tx, b"tx bytes");
    let again = waiting_for(&mut s, Piece::Signed, b"signed bytes");
    let _ = s.own(
        Own::Put {
            ticket: first,
            ok: true,
        },
        &tv.ctx(),
    );
    assert!(s.open().expect("opened").work.out_names.signed.is_none());
    let _ = s.own(
        Own::Put {
            ticket: tx,
            ok: true,
        },
        &tv.ctx(),
    );
    assert!(s.open().expect("opened").work.out_names.tx.is_some());
    assert!(s.open().expect("opened").work.out_names.signed.is_none());
    let _ = s.own(
        Own::Put {
            ticket: again,
            ok: true,
        },
        &tv.ctx(),
    );
    assert!(s.open().expect("opened").work.out_names.signed.is_some());
    let late = waiting_for(&mut s, Piece::Part, b"part bytes");
    let _ = StepFlow::cancelled(&mut s);
    let _ = s.own(
        Own::Put {
            ticket: late,
            ok: true,
        },
        &tv.ctx(),
    );
    assert!(s.open().is_none());
}

/// Invariant: A new spend offered, or a cancel, forgets the files waiting for the spend before: an answer that comes later records nothing and puts nothing.
/// Regression: A file read for the spend before is answered after the next spend opened, and its name is recorded as the new spend's file.
/// Owner: app
#[test]
fn an_offer_and_a_cancel_forget_what_waited() {
    use faraday_kernel::StepFlow;
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_outbox_named("spend-signed.psbt");
    let mut s = at_review(&tv, unsigned(&kits()[0]).expect("a spend"));
    let _ = waiting_for(&mut s, Piece::Signed, b"signed bytes");
    let _ = s.own(
        Own::Offer {
            name: Text::of("another.psbt"),
            bytes: Bytes::new(unsigned(&kits()[1]).expect("another spend")),
        },
        &tv.ctx(),
    );
    assert!(s.outs.is_empty());
    let _ = waiting_for(&mut s, Piece::Signed, b"signed bytes");
    let _ = StepFlow::cancelled(&mut s);
    assert!(s.outs.is_empty());
}
