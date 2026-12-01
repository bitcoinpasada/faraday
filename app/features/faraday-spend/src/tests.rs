//! Spend's rules: what opens as a spend, what a collected file is refused for, what finishing
//! needs, when Review is owed again, and what a lock or a leave does to the spend and its round.

use faraday_app_test::TestView;
use faraday_kernel::{AtLock, Ctx, Notice, StepFlow};
use faraday_port::bytes::Bytes;
use faraday_psbt::MusigSession;
use faraday_strings::EN;
use faraday_testkit::{kits, spend, unsigned};

use crate::{Cause, Own, Problem, Spend};

fn offered(cx: &Ctx<'_>, bytes: Vec<u8>) -> Spend {
    let mut s = Spend::new();
    let _ = s.own(
        Own::Offer {
            name: faraday_port::Text::of("spend.psbt"),
            bytes: Bytes::new(bytes),
        },
        cx,
    );
    s
}

/// Invariant: A file that is no PSBT opens no spend, and the reason said is "not a PSBT".
/// Regression: A garbled file is opened as a spend with an empty transaction and offered for signing.
/// Owner: app
#[test]
fn a_file_that_is_no_psbt_opens_no_spend() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let s = offered(&cx, b"not a psbt".to_vec());
    assert!(s.open().is_none());
    assert_eq!(
        Spend::why_not(&cx, b"not a psbt"),
        crate::NotOpened::NotAPsbt
    );
}

/// Invariant: A PSBT opens as a spend with Review owed, and its wallet step done.
/// Regression: A spend opens already reviewed, so its signed file could go out without Review.
/// Owner: app
#[test]
fn a_psbt_opens_with_review_owed() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let s = offered(&cx, unsigned(&kits()[0]).expect("a spend"));
    let open = s.open().expect("opened");
    assert!(open.work.review_owed().is_some());
    assert!(!open.work.reviewed_now());
}

/// Invariant: Review is owed again once the PSBT changes after it was gone through.
/// Regression: A Collect changes the PSBT after Review and the spend goes on reviewed, so signatures of a file nobody read reach the Outbox.
/// Owner: app
#[test]
fn review_is_owed_again_after_the_psbt_changes() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let (unsigned, cosigned) = spend().expect("the savings spend");
    let mut s = offered(&cx, unsigned);
    let open = s.open.as_mut().expect("opened");
    open.work.mark_reviewed();
    assert!(open.work.reviewed_now());
    let (other, _) = faraday_psbt::Psbt::parse_bytes(cx.compute, &cosigned)
        .map(|p| (p, ()))
        .expect("a PSBT");
    open.work.spend.psbt = other;
    open.work.review_lapse();
    assert!(!open.work.reviewed_now());
}

/// Invariant: A file for another transaction is refused and the spend stays as it was.
/// Regression: Another transaction's PSBT is merged and its signatures read as this transaction's.
/// Owner: app
#[test]
fn a_file_for_another_transaction_is_refused() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let kits = kits();
    let mut s = offered(&cx, unsigned(&kits[0]).expect("a spend"));
    let other = unsigned(&kits[1]).expect("another spend");
    let _ = s.own(
        Own::Collect {
            name: faraday_port::Text::of("other.psbt"),
            bytes: Bytes::new(other),
        },
        &cx,
    );
    let open = s.open().expect("opened");
    assert_eq!(
        open.work.error,
        Some(Problem::Refused(Cause::OtherTransaction("other.psbt".into())))
    );
    assert!(
        open.work
            .error
            .as_ref()
            .is_some_and(|e| e.words().contains("other.psbt"))
    );
    assert!(open.work.spend.collected.is_empty());
}

/// Invariant: A spend with no signature is not finished, and says it lacks signatures.
/// Regression: Finish makes a transaction of a PSBT that carries too few signatures.
/// Owner: app
#[test]
fn an_unsigned_spend_is_not_finished() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let mut s = offered(&cx, unsigned(&kits()[0]).expect("a spend"));
    let open = s.open.as_mut().expect("opened");
    let why = open.work.spend.finish().expect_err("not finished");
    assert_eq!(why, Cause::NotEnoughSignatures);
    assert_eq!(why.words().as_str(), EN.wallet_not_enough_signatures);
    assert!(open.work.spend.finished.is_none());
}

/// Invariant: Leaving the page keeps the spend and its MuSig2 round; a lock drops both and nothing is held after it.
/// Regression: The round's secret nonces outlive a lock in the spend's state, or the page left drops a round that is never made again.
/// Owner: app
#[test]
fn a_lock_drops_the_spend_and_its_round_but_leaving_keeps_them() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let mut s = offered(&cx, unsigned(&kits()[0]).expect("a spend"));
    let psbt = s.open().expect("opened").work.spend.psbt.clone();
    let txid = psbt.unsigned_tx().compute_txid();
    let open = s.open.as_mut().expect("opened");
    assert!(open.keep_round(&psbt, Some(MusigSession::new(txid, &[7; 32]))));
    let _ = StepFlow::notice(&mut s, &Notice::Left, &cx);
    assert!(s.open().is_some_and(|o| o.round_held()));
    assert!(s.holds().typed);
    s.at_lock();
    assert!(s.open().is_none());
    assert!(!s.holds().any());
}

/// Invariant: A signing's answer under another ticket than the one asked is dropped and leaves the spend as it was.
/// Regression: A stale answer replaces the PSBT or the round of a spend that moved on.
/// Owner: app
#[test]
fn an_answer_under_another_ticket_is_dropped() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let mut s = offered(&cx, unsigned(&kits()[0]).expect("a spend"));
    let psbt = s.open().expect("opened").work.spend.psbt.clone();
    s.pending = Some(crate::state::Pending {
        ticket: 2,
        from: psbt.clone(),
    });
    let _ = s.own(
        Own::Signed {
            ticket: 1,
            done: Ok(faraday_kernel::session::Signed {
                psbt: Bytes::new(psbt.to_bytes()),
                round: Some(MusigSession::new(
                    psbt.unsigned_tx().compute_txid(),
                    &[1; 32],
                )),
            }),
        },
        &cx,
    );
    assert!(s.pending.is_some());
    assert!(!s.open().is_some_and(|o| o.round_held()));
}

/// Invariant: A miniscript wallet whose only way to spend needs two seeds asks for two signatures, not one.
/// Regression: `needed` returns 1 for a miniscript wallet, so a spend counts as signed with one of two required seeds.
/// Owner: app
#[test]
fn a_miniscript_wallet_needs_the_seeds_of_its_fewest_way() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let kits = kits();
    let inheritance = kits.iter().find(|k| k.id == "inheritance").expect("the kit");
    let both = inheritance.descriptor.replacen("or_d(pk(", "and_v(v:pk(", 1);
    let policy = faraday_bip::policy::WalletPolicy::parse_any(cx.compute, &both).expect("parses");
    assert_eq!(crate::needed(&policy), 2);
    let policy = faraday_bip::policy::WalletPolicy::parse_any(cx.compute, &inheritance.descriptor)
        .expect("parses");
    assert_eq!(crate::needed(&policy), 1);
}

/// Invariant: A way of a wallet with a relative wait is open to a transaction only when its first input's sequence counts blocks and has reached the wait.
/// Regression: A spend whose input sequence is final or too low is shown as able to take the waiting way, and the person signs a transaction no node relays.
/// Owner: app
#[test]
fn a_way_with_a_wait_is_open_only_to_a_sequence_that_reaches_it() {
    let tv = TestView::device();
    let cx = tv.ctx();
    let kits = kits();
    let inheritance = kits.iter().find(|k| k.id == "inheritance").expect("the kit");
    let bytes = unsigned(inheritance).expect("a spend");
    let ways_at = |sequence: u32| {
        let (psbt, _) = faraday_psbt::Psbt::parse_bytes(cx.compute, &bytes)
            .map(|p| (p, ()))
            .expect("a PSBT");
        let mut inner = psbt.into_inner();
        inner.unsigned_tx.input[0].sequence = faraday_bip::bitcoin::Sequence(sequence);
        let held = crate::held::Held::of(&cx);
        let policy = faraday_bip::policy::WalletPolicy::parse_any(cx.compute, &inheritance.descriptor)
            .expect("parses");
        crate::paths::paths(&held, &policy, &faraday_psbt::Psbt::from(inner))
            .into_iter()
            .map(|p| (p.locks.is_empty(), p.sequence_ok))
            .collect::<Vec<_>>()
    };
    // The way with no wait is always open; the waiting one counts blocks of its sequence.
    let open = |ways: &[(bool, bool)]| ways.iter().filter(|(_, ok)| *ok).count();
    assert_eq!(open(&ways_at(0xffff_ffff)), 1);
    assert_eq!(open(&ways_at(52_559)), 1);
    assert_eq!(open(&ways_at(52_560)), 2);
    assert_eq!(open(&ways_at(52_560 | 1 << 22)), 1);
}
