//! The Krux read's rules: what Open asks, what a late answer does and what a lock leaves.

use faraday_app_test::test_compute;
use faraday_kernel::AtLock;
use faraday_port::bytes::Bytes;

use crate::read::{Go, Landing, OpenFailure, Read, Stage};
use crate::rules::Code;
use crate::{Krux, Out, Own, Press, Refusal, Slot, Step};
use faraday_app_test::{TestView, done, seen};
use faraday_kernel::session::{Done, FileKind};
use faraday_kernel::{Done as Answer, FlowMsg, Notice, StepFlow};
use faraday_pass_field::Msg as PassMsg;
use faraday_text::secret::SecretText;

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap_or(0))
        .collect()
}

/// Krux's own version 20 code of entropy 0x01..0x10 (`tools/vectors/kef/krux_codes.json`,
/// id "an id", count 10,000), and what it holds.
const CODE_20: &str =
    "05616e206964140000010b30557a9fc4e90e33587da2bce1cde64028e617b2d23a29538b47e56b2f7415";
const PLAIN_20: &str = "0102030405060708090a0b0c0d0e0f10";

fn read(count: u32) -> Read {
    Read::new(
        Code {
            version: 20,
            id: b"an id".to_vec(),
            count,
            wire: Vec::new(),
        },
        0,
    )
}

/// Invariant: A code made by Krux is read as one with its version, id and count from the header, and what it opens to, 16 bytes that are not text, goes the seed's way.
/// Regression: A Krux vector is read with another header or its entropy shown as a note.
/// Owner: app
#[test]
fn krux_s_own_code_is_read_and_its_entropy_is_a_seed() {
    let code = Code::of(&unhex(CODE_20)).expect("a Krux code");
    assert_eq!(
        (code.version, code.count, code.id.as_slice()),
        (20, 10_000, &b"an id"[..])
    );
    let mut r = Read::new(code, 0);
    let Go::Open(t) = r.open(&faraday_text::secret::SecretText::new()) else {
        panic!("open asks")
    };
    let got = r.opened(t, Ok(Bytes::new(unhex(PLAIN_20))), test_compute());
    assert!(matches!(got, Some((_, Some(Landing::Seed)))));
}

/// Invariant: A count above 550,000 needs a second Open, and nothing is asked before it.
/// Regression: One press starts a PBKDF2 of millions of rounds.
/// Owner: app
#[test]
fn a_count_above_what_krux_writes_needs_a_second_open() {
    let mut r = read(600_000);
    assert_eq!(
        r.open(&faraday_text::secret::SecretText::new()),
        Go::Nothing
    );
    assert_eq!(r.stage(), Stage::Ask);
    assert!(matches!(
        r.open(&faraday_text::secret::SecretText::new()),
        Go::Open(_)
    ));
}

/// Invariant: A stopped job's late answer is never applied, and a wrong passphrase form tries the next one.
/// Regression: A seal or open stopped by Cancel still shows its contents.
/// Owner: app
#[test]
fn a_stopped_opens_late_answer_is_dropped() {
    let mut r = read(10_000);
    let Go::Open(t) = r.open(&faraday_text::secret::SecretText::new()) else {
        panic!("open asks")
    };
    assert!(r.stop());
    let late = r.opened(t, Ok(Bytes::new(b"a note".to_vec())), test_compute());
    assert!(late.is_none());
    assert_eq!(r.stage(), Stage::Ask);
    assert!(r.shown.is_none());
    let Go::Open(t) = r.open(&faraday_text::secret::SecretText::new()) else {
        panic!("open asks")
    };
    let wrong = r.opened(t, Err(OpenFailure::Wrong), test_compute());
    assert!(matches!(wrong, Some((Go::Nothing, None))));
    assert!(r.failed);
}

/// Invariant: A lock leaves nothing of the read: the passphrase typed and the contents shown are gone.
/// Regression: A lock leaves the opened note or the typed passphrase in the state.
/// Owner: app
#[test]
fn a_lock_empties_the_passphrase_and_the_contents() {
    let mut r = read(10_000);
    let Go::Open(t) = r.open(&faraday_text::secret::SecretText::new()) else {
        panic!("open asks")
    };
    let _ = r.opened(t, Ok(Bytes::new(b"a plain note".to_vec())), test_compute());
    assert!(r.holds().typed);
    r.at_lock();
    assert!(!r.holds().typed);
    assert!(r.shown.is_none());
}

fn view() -> TestView {
    TestView::device()
        .with_selftest_passed()
        .with_inbox_file("code.kef", FileKind::KruxCode)
}

type Seen = faraday_app_test::Seen<FlowMsg<Step, Own>, Out>;

fn press(k: &mut Krux, v: &TestView, p: Press) -> Seen {
    seen(StepFlow::own(k, Own::from(p), &v.ctx()))
}

fn fill(k: &mut Krux, v: &TestView, slot: Slot, text: &str) {
    let _ = seen(StepFlow::own(
        k,
        Own::Pass(slot, PassMsg::FillFirst(SecretText::of(text))),
        &v.ctx(),
    ));
}

/// The answer of Files to the one ask `fx` holds.
fn answered(fx: Seen, bytes: Vec<u8>) -> Own {
    let change = fx.changes.into_iter().next().expect("a file is asked for");
    match done(
        change,
        Answer::Session(Done::TakeFile(Ok(Bytes::new(bytes)))),
    ) {
        FlowMsg::Own(own) => own,
        _ => panic!("an answer is the flow's own message"),
    }
}

/// Invariant: A Krux code taken from Files opens its read, bytes that are not a code say so, and an answer to an ask that a newer one replaced is dropped.
/// Regression: A late answer of an older press opens a read the person did not choose, or a file that is not a code opens one.
/// Owner: app
#[test]
fn a_file_is_read_under_its_ticket_and_a_late_answer_is_dropped() {
    let v = view();
    let mut k = Krux::new();
    let first = press(&mut k, &v, Press::File(0));
    let stale = answered(first, unhex(CODE_20));
    // A Back and a new ask: the first ticket is no longer the live one.
    k.file.forget();
    let second = press(&mut k, &v, Press::File(0));
    let _ = StepFlow::own(&mut k, stale, &v.ctx());
    assert!(k.read().is_none() && !k.not_code);
    let _ = StepFlow::own(&mut k, answered(second, b"not a code".to_vec()), &v.ctx());
    assert!(k.read().is_none() && k.not_code);
    let third = press(&mut k, &v, Press::File(0));
    let _ = StepFlow::own(&mut k, answered(third, unhex(CODE_20)), &v.ctx());
    assert!(k.read().is_some() && !k.not_code);
}

/// Invariant: Files is not read while a stick is in the way or the self-test has not passed, and Open is refused then.
/// Regression: A Krux file is read, or a passphrase tried, with a stick in the way.
/// Owner: app
#[test]
fn files_and_open_wait_for_the_stick_to_be_out() {
    let v = view().with_stick_attached();
    let mut k = Krux::new();
    let fx = press(&mut k, &v, Press::File(0));
    assert!(fx.changes.is_empty() && !k.running());
    assert!(matches!(
        StepFlow::refuses(&k, &Own::from(Press::Open), &v.ctx().view),
        Some(Refusal::Stick)
    ));
}

/// Invariant: A stick arriving closes the read and empties the passphrase, the text and the code's passphrase.
/// Regression: A typed secret or an opened code stays in the flow after a stick is plugged in.
/// Owner: app
#[test]
fn a_stick_arriving_empties_what_was_typed_and_closes_the_read() {
    let v = view();
    let mut k = Krux::new();
    let first = press(&mut k, &v, Press::File(0));
    let _ = StepFlow::own(&mut k, answered(first, unhex(CODE_20)), &v.ctx());
    fill(&mut k, &v, Slot::Read, "a passphrase");
    k.at = Step::Contents;
    fill(&mut k, &v, Slot::Text, "a text");
    k.at = Step::Make;
    fill(&mut k, &v, Slot::Make, "another");
    assert!(k.read_pass.holds_any() && k.text.holds_any() && k.make_pass.holds_any());
    let stuck = view().with_stick_attached();
    let _ = StepFlow::notice(
        &mut k,
        &Notice::Facts(faraday_kernel::FactsChanged::Sticks),
        &stuck.ctx(),
    );
    assert!(!k.read_pass.holds_any() && !k.text.holds_any() && !k.make_pass.holds_any());
    assert!(k.read().is_none());
}

/// Invariant: A lock leaves nothing the person typed or opened: the code's passphrase, the text to put in a code, the passphrase to make one under and the contents of a read.
/// Regression: A passphrase, the text or an opened note is still in the flow after a lock.
/// Owner: app
#[test]
fn a_lock_empties_every_secret_the_flow_holds() {
    let v = view();
    let mut k = Krux::new();
    let first = press(&mut k, &v, Press::File(0));
    let _ = StepFlow::own(&mut k, answered(first, unhex(CODE_20)), &v.ctx());
    fill(&mut k, &v, Slot::Read, "a passphrase");
    if let Some(r) = k.read.as_mut() {
        let Go::Open(t) = r.open(k.read_pass.secret()) else {
            panic!("open asks")
        };
        let _ = r.opened(t, Ok(Bytes::new(b"a plain note".to_vec())), test_compute());
    }
    k.at = Step::Contents;
    fill(&mut k, &v, Slot::Text, "a text");
    k.at = Step::Make;
    fill(&mut k, &v, Slot::Make, "another");
    assert!(k.holds().typed);
    k.at_lock();
    assert!(!k.holds().typed);
    assert!(k.read_pass.is_empty() && k.text.is_empty() && k.make_pass.is_empty());
    assert!(k.read().is_none_or(|r| r.shown.is_none()));
}

/// Invariant: Next on Contents is refused with nothing typed or more than a code holds, Next on Make with no passphrase or two that differ, and the version and id a press names must be ones the format has.
/// Regression: A code is made from nothing, from a passphrase typed once wrong, or under options the format refuses.
/// Owner: app
#[test]
fn next_is_refused_until_the_contents_and_the_passphrase_are_in_order() {
    let v = view();
    let mut k = Krux::new();
    assert!(StepFlow::forward(&mut k, &v.ctx()).is_ok());
    assert_eq!(k.at, Step::Contents);
    assert!(matches!(
        StepFlow::forward(&mut k, &v.ctx()),
        Err(Refusal::Empty)
    ));
    fill(
        &mut k,
        &v,
        Slot::Text,
        &"a".repeat(crate::update::TEXT_MAX + 1),
    );
    assert!(matches!(
        StepFlow::forward(&mut k, &v.ctx()),
        Err(Refusal::TooLong)
    ));
    fill(&mut k, &v, Slot::Text, "a text");
    assert!(StepFlow::forward(&mut k, &v.ctx()).is_ok());
    assert_eq!(k.at, Step::Make);
    assert!(matches!(
        StepFlow::forward(&mut k, &v.ctx()),
        Err(Refusal::Passphrase)
    ));
    let _ = seen(StepFlow::own(
        &mut k,
        Own::Pass(Slot::Make, PassMsg::Fill(SecretText::of("one"))),
        &v.ctx(),
    ));
    let _ = seen(StepFlow::own(
        &mut k,
        Own::Pass(Slot::Make, PassMsg::FillAgain(SecretText::of("two"))),
        &v.ctx(),
    ));
    assert!(matches!(
        StepFlow::forward(&mut k, &v.ctx()),
        Err(Refusal::Passphrase)
    ));
    for bad in [Press::Version(3), Press::Id(5)] {
        assert!(matches!(
            StepFlow::refuses(&k, &Own::from(bad), &v.ctx().view),
            Some(Refusal::Options(_))
        ));
    }
    assert!(!StepFlow::open(&mut k, Step::Code));
}

/// Invariant: Open on a code held starts nothing the session does not do, and Cancel while it waits stops it and asks again.
/// Regression: Cancel leaves the read working with its ticket live.
/// Owner: app
#[test]
fn cancel_on_a_working_read_stops_it() {
    let v = view();
    let mut k = Krux::new();
    let first = press(&mut k, &v, Press::File(0));
    let _ = StepFlow::own(&mut k, answered(first, unhex(CODE_20)), &v.ctx());
    let fx = press(&mut k, &v, Press::Open);
    assert!(fx.changes.is_empty() && k.running());
    assert!(!StepFlow::open(&mut k, Step::Contents));
    let _ = press(&mut k, &v, Press::CancelRead);
    assert!(!k.running() && k.read().is_some());
    let _ = press(&mut k, &v, Press::CancelRead);
    assert!(k.read().is_none());
}
