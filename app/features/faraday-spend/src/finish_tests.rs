//! Who signs, Collect and Finish as drawn: a row per key with where it stands, the count, the
//! ways to the other signatures (Collect's pick of held copies, Scan a copy), and Finish's
//! results with Remove, Make again, Decode it and the take-away's Write, each refused where a
//! nonce hold or an owed Review keeps the spend in.

use faraday_app_test::TestView;
use faraday_kernel::session::FileKind;
use faraday_kernel::shared::AnyChange;
use faraday_kernel::shared::session::Change;
use faraday_kernel::{FileId, FlowFx, StepFlow, route};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::{FlowPress, ShowFlow, TakeState, WriteState};
use faraday_strings::EN;
use faraday_testkit::{kits, spend, test_seeds};

use crate::review_tests::{at_review, drawn_lines};
use crate::sign_tests::{offered_flow, tap_continue};
use crate::{Out, Own, Press, Spend, State, Step};

type P = FlowPress<Step, Press>;

/// Every press and text a frame of the flow draws at `size`.
fn frame(flow: &State, tv: &TestView, size: (u16, u16)) -> (Vec<P>, Vec<String>) {
    tv.showing(|v, s| {
        let model = <Spend as faraday_present::Present>::present(flow, v, s);
        let hits = faraday_app_test::hits_of(size, |ui| {
            <Spend as faraday_present::Page>::draw(&model, ui);
        });
        let texts = faraday_app_test::texts_of(size, |ui| {
            <Spend as faraday_present::Page>::draw(&model, ui);
        });
        (hits.into_iter().map(|h| h.press).collect(), texts)
    })
}

/// The Savings spend offered as "spend.psbt" and taken by its drawn Continues to Signers.
fn at_signers(tv: &TestView) -> State {
    let (unsigned, _) = spend().expect("the Savings spend");
    let mut flow = offered_flow(tv, unsigned);
    for _ in 0..8 {
        let at = flow.inner().at();
        if at == Step::Signers {
            return flow;
        }
        let drawn = tv.showing(|view, show| {
            faraday_present::onward_button(flow.inner(), view, show)
                .is_some_and(|b| matches!(b.offered, Offered::Yes(_)))
        });
        let lines = drawn_lines(flow.inner(), tv);
        assert!(drawn, "Continue is drawn at {at:?}: {lines:?}");
        tap_continue(&mut flow, tv);
    }
    panic!("Continue never reached Signers");
}

/// The drawn press `want`, sent through the flow's root; it must be drawn at `size`.
fn touch(flow: &mut State, tv: &TestView, size: (u16, u16), want: &P) -> FlowFx<Spend> {
    let (hits, _) = frame(flow, tv, size);
    assert!(hits.contains(want), "drawn at {size:?}");
    route::<Spend>(flow, want.clone().into(), &tv.ctx())
}

/// The trailing tags of the key rows the card draws.
fn tags(lines: &[(&'static str, String)]) -> Vec<String> {
    lines
        .iter()
        .filter(|(k, _)| *k == "row")
        .map(|(_, t)| t.rsplit(" | ").next().unwrap_or_default().to_string())
        .collect()
}

/// Invariant: Signers lists every key of the wallet as a row, the key held here "Signs here" and each other "Not here", counts the signatures here in the warning tone with how many more are needed, and offers Collect a signature, whose touch opens Collect; on the small panel too.
/// Regression: Signers is one count fact: the person cannot see which keys are missing nor reach the other signatures from it.
/// Owner: app
#[test]
fn signers_lists_each_key_and_opens_collect() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[0].clone());
    for size in [(1600, 1100), (480, 640)] {
        let mut flow = at_signers(&tv);
        let lines = drawn_lines(flow.inner(), &tv);
        let tags = tags(&lines);
        assert_eq!(tags.len(), 3, "{lines:?}");
        assert_eq!(tags.iter().filter(|t| *t == EN.step_signs_here).count(), 1);
        assert_eq!(tags.iter().filter(|t| *t == EN.step_not_here).count(), 2);
        let count = Text::fill(EN.signers_count_of_signatures, &["1", "2", "1"]);
        assert!(
            lines
                .iter()
                .any(|(k, t)| *k == "caution" && t == count.as_str()),
            "{lines:?}"
        );
        let _ = touch(&mut flow, &tv, size, &FlowPress::Open(Step::Collect));
        assert_eq!(flow.inner().at(), Step::Collect, "{size:?}");
    }
}

/// Invariant: With a key that alone meets the threshold, Signers says the count here and "Can spend" and offers no way to other signatures.
/// Regression: Can spend is never said, or Collect a signature is offered when nothing more is needed.
/// Owner: app
#[test]
fn signers_says_can_spend_when_the_keys_here_are_enough() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_key(test_seeds()[1])
        .with_loaded_wallet(kits()[0].clone());
    let (unsigned, _) = spend().expect("the Savings spend");
    let mut s = at_review(&tv, unsigned);
    assert!(StepFlow::open(&mut s, Step::Signers));
    let lines = drawn_lines(&s, &tv);
    assert!(
        lines
            .iter()
            .any(|(k, t)| *k == "good" && t == EN.signers_count_can_spend)
    );
    let buttons = button_labels(&s, &tv);
    assert!(!buttons.iter().any(|b| b == EN.step_collect_a_signature));
}

/// Invariant: Collect's pick lists a held PSBT other than the spend's own file; its touch reads the file and merges it, and the key whose signature it carries then reads Verified. With no such file the pick says no cosigner's copy is in Files and lists none; Scan a copy asks the camera for a PSBT either way. On the small panel, where the pick stands in the card, as on the wide one.
/// Regression: Collect has no way to a cosigner's copy, lists the spend's own file as one, or its pick is not drawn on the small panel.
/// Owner: app
#[test]
fn collect_picks_a_held_copy_and_merges_it() {
    let (_, cosigned) = spend().expect("the Savings spend");
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[0].clone())
        .with_inbox_file("spend.psbt", FileKind::Psbt)
        .with_inbox_file("cosigner.psbt", FileKind::Psbt);
    let alone = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[0].clone());
    for size in [(1600, 1100), (480, 640)] {
        let mut flow = at_signers(&tv);
        let _ = touch(&mut flow, &tv, size, &FlowPress::Open(Step::Collect));
        let (hits, texts) = frame(&flow, &tv, size);
        let own_file = FlowPress::Own(Press::CollectFile(FileId::minted(100)));
        assert!(!hits.contains(&own_file), "the spend's own file is no copy");
        assert!(
            !texts.iter().any(|t| t == EN.step_no_cosigner_s),
            "{size:?}"
        );
        let copy = FlowPress::Own(Press::CollectFile(FileId::minted(101)));
        let fx = touch(&mut flow, &tv, size, &copy);
        // The session's answer to the read: the cosigner's copy.
        let mut answered = 0;
        for change in faraday_app_test::seen(fx).changes {
            let (any, reply) = faraday_app_test::changed(change);
            assert!(matches!(any, AnyChange::Session(Change::TakeFile(_))));
            let (msg, _) = reply(faraday_kernel::shared::Done::Session(
                faraday_kernel::shared::session::Done::TakeFile(Ok(Bytes::new(cosigned.clone()))),
            ));
            let _ = route::<Spend>(&mut flow, msg, &tv.ctx());
            answered += 1;
        }
        assert_eq!(answered, 1);
        let tags = tags(&drawn_lines(flow.inner(), &tv));
        assert!(
            tags.iter().any(|t| t == EN.step_verified),
            "{size:?}: {tags:?}"
        );

        let mut flow = at_signers(&alone);
        let _ = touch(&mut flow, &alone, size, &FlowPress::Open(Step::Collect));
        let (hits, texts) = frame(&flow, &alone, size);
        assert!(
            texts.iter().any(|t| t == EN.step_no_cosigner_s),
            "{size:?}: {texts:?}"
        );
        assert!(
            !hits
                .iter()
                .any(|h| matches!(h, FlowPress::Own(Press::CollectFile(_))))
        );
        let fx = touch(&mut flow, &alone, size, &FlowPress::Own(Press::ScanCopy));
        assert!(matches!(
            faraday_app_test::seen(fx).outs.as_slice(),
            [Out::Scan(faraday_kernel::ScanFor::Psbt)]
        ));
    }
}

/// A finished, reviewed Savings spend from "pay-unsigned.psbt" open on Finish, its results under
/// the names they went out as.
fn finished(tv: &TestView) -> Spend {
    let (_, cosigned) = spend().expect("the Savings spend");
    let mut s = Spend::new();
    let _ = s.own(
        Own::Offer {
            name: Text::of("pay-unsigned.psbt"),
            bytes: Bytes::new(cosigned),
        },
        &tv.ctx(),
    );
    let o = s.open.as_mut().expect("opened");
    // Whether the copy is complete with the test session's keys is its own matter: the rule is
    // on what Finish draws of a spend that is.
    let tx = o.work.spend.psbt.unsigned_tx().clone();
    o.work.spend.finished = Some(crate::Finished::of(tx));
    for step in o.work.steps.clone() {
        o.work.done[step.index()] = true;
    }
    o.work.mark_reviewed();
    o.work.out_signed = true;
    o.work.out_tx = true;
    o.work.out_names.signed = Some(Text::of("pay-signed.psbt"));
    o.work.out_names.tx = Some(Text::of("pay-final.txn"));
    o.work.open = Some(Step::Finish);
    s
}

fn button_labels(s: &Spend, tv: &TestView) -> Vec<String> {
    buttons(s, tv).into_iter().map(|(l, _)| l).collect()
}

/// The card's buttons: each label and how it is offered.
fn buttons(s: &Spend, tv: &TestView) -> Vec<(String, Offered<P>)> {
    tv.showing(|view, show| {
        let mut out = Vec::new();
        for block in ShowFlow::card(s, view, show).0 {
            if let Block::Buttons(list) = block {
                out.extend(
                    list.into_iter()
                        .map(|b| (b.label.as_str().to_string(), b.offered)),
                );
            }
        }
        out
    })
}

/// Presses the card's button `label`, which must be drawn and offered.
fn press(s: &mut Spend, tv: &TestView, label: &str, nth: usize) -> FlowFx<Spend> {
    let found = buttons(s, tv)
        .into_iter()
        .filter(|(l, _)| l == label)
        .nth(nth);
    match found {
        Some((_, Offered::Yes(FlowPress::Own(p)))) => s.own(Own::Press(p), &tv.ctx()),
        other => panic!("{label} is not offered: {:?}", other.is_some()),
    }
}

/// The Outbox's handle of the file of `name`.
fn outbox_id(tv: &TestView, name: &str) -> FileId {
    tv.ctx()
        .view
        .session
        .outbox()
        .iter()
        .find(|f| f.name.as_str() == name)
        .map(|f| f.id)
        .expect("in the Outbox")
}

/// Invariant: Finish of a finished spend states its transaction's id and size; while its results wait in the Outbox each has Remove, which takes that file back, and the finished transaction has Decode it, which opens Decode on that file; a result no longer waiting has Make again and no Decode it.
/// Regression: Finish has only two Outbox buttons: no id, no way to take a result back or to see the finished transaction taken apart.
/// Owner: app
#[test]
fn finish_states_the_id_and_offers_remove_and_decode_while_the_results_wait() {
    let tv = TestView::device()
        .with_wallet(kits()[0].clone())
        .with_outbox_named("pay-signed.psbt")
        .with_outbox_named("pay-final.txn");
    let mut s = finished(&tv);
    let tx = s
        .open()
        .expect("open")
        .work
        .spend
        .finished
        .clone()
        .expect("finished")
        .tx;
    let id = Text::fill(
        EN.step_vb,
        &[&tx.compute_txid().to_string(), &tx.vsize().to_string()],
    );
    let lines = drawn_lines(&s, &tv);
    let fact = format!("{}: {}", EN.spend_panel_txid, id.as_str());
    assert!(
        lines.iter().any(|(k, t)| *k == "fact" && *t == fact),
        "{lines:?}"
    );
    let labels = button_labels(&s, &tv);
    assert_eq!(labels.iter().filter(|l| *l == EN.step_remove).count(), 2);
    let fx = faraday_app_test::seen(press(&mut s, &tv, EN.step_decode_button, 0));
    assert!(
        matches!(fx.outs.as_slice(), [Out::Decode(f)] if *f == outbox_id(&tv, "pay-final.txn"))
    );
    // The second Remove is the finished transaction's.
    let fx = faraday_app_test::seen(press(&mut s, &tv, EN.step_remove, 1));
    let removed: Vec<_> = fx
        .changes
        .into_iter()
        .filter_map(|c| match faraday_app_test::changed(c).0 {
            AnyChange::Session(Change::RemoveFile(f)) => Some(f.0),
            _ => None,
        })
        .collect();
    assert_eq!(removed, [outbox_id(&tv, "pay-final.txn")]);

    let gone = TestView::device().with_wallet(kits()[0].clone());
    let s = finished(&gone);
    let labels = button_labels(&s, &gone);
    assert_eq!(
        labels.iter().filter(|l| *l == EN.step_make_again).count(),
        2
    );
    assert!(!labels.iter().any(|l| l == EN.step_decode_button));
}

fn take_of(s: &Spend, tv: &TestView) -> Option<(Vec<(String, String)>, WriteState)> {
    tv.showing(|view, show| {
        let take = ShowFlow::take(s, view, show)?;
        let files = take
            .files
            .iter()
            .map(|f| {
                let tag = match &f.state {
                    TakeState::Waiting(t) | TakeState::Written(t) | TakeState::Refused(t) => {
                        t.as_str().to_string()
                    }
                };
                (f.name.as_str().to_string(), tag)
            })
            .collect();
        Some((files, take.write.as_ref().map(|w| w.state)?))
    })
}

fn a_stick() -> faraday_port::storage::StickInfo {
    faraday_port::storage::StickInfo {
        id: faraday_port::storage::StickId(Text::of("one")),
        label: Text::of("FIRST"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: Default::default(),
    }
}

/// Invariant: Finish's take-away lists the results waiting in the Outbox, the finished transaction first; with no stick in each row says it waits for one and Write is dimmed; with a stick in Write is ready and sends the finished transaction's file to the stick. With nothing waiting there is no take-away.
/// Regression: Finish never says to insert a stick, or its Write writes the signed PSBT while the transaction to broadcast stays behind.
/// Owner: app
#[test]
fn the_take_away_waits_for_a_stick_and_writes_the_transaction_first() {
    let tv = TestView::device()
        .with_wallet(kits()[0].clone())
        .with_outbox_named("pay-signed.psbt")
        .with_outbox_named("pay-final.txn");
    let s = finished(&tv);
    let (files, state) = take_of(&s, &tv).expect("a take-away");
    let waiting = Text::fill(EN.files_waiting_medium, &[EN.medium_a_stick_inline]);
    assert_eq!(
        files,
        [
            ("pay-final.txn".to_string(), waiting.as_str().to_string()),
            ("pay-signed.psbt".to_string(), waiting.as_str().to_string()),
        ]
    );
    assert!(state == WriteState::Off);

    let tv = tv.with_sticks(vec![a_stick()]);
    let mut s = finished(&tv);
    let (_, state) = take_of(&s, &tv).expect("a take-away");
    assert!(state == WriteState::Ready);
    let fx = faraday_app_test::seen(s.own(Own::Press(Press::Write), &tv.ctx()));
    assert!(matches!(fx.outs.as_slice(), [Out::Write(n)] if n.as_str() == "pay-final.txn"));

    let none = TestView::device()
        .with_wallet(kits()[0].clone())
        .with_sticks(vec![a_stick()]);
    assert!(take_of(&finished(&none), &none).is_none());
}

/// Invariant: Finish's Write stands Writing once pressed while the file it writes still waits, and a second press sends nothing; a file written (gone from the Outbox after its Write) stays as a Written row with neither Remove nor Make again, Write ready for the next; with both written Write says Written. A stick pulled while it writes leaves the file waiting, Write dimmed, and Ready again, nothing written, once a stick is in.
/// Regression: Write stays Ready while the visit writes and a second press writes the transaction again; written files vanish from the take-away and Finish offers Make again, which puts a written transaction back for the next stick; or Write stays Writing forever after the stick is pulled.
/// Owner: app
#[test]
fn the_take_aways_write_says_writing_then_written() {
    let base = TestView::device()
        .with_wallet(kits()[0].clone())
        .with_sticks(vec![a_stick()]);
    let both = TestView::device()
        .with_wallet(kits()[0].clone())
        .with_outbox_named("pay-signed.psbt")
        .with_outbox_named("pay-final.txn")
        .with_sticks(vec![a_stick()]);
    let mut s = finished(&both);
    assert!(take_of(&s, &both).is_some_and(|(_, w)| w == WriteState::Ready));
    let fx = faraday_app_test::seen(s.own(Own::Press(Press::Write), &both.ctx()));
    assert!(matches!(fx.outs.as_slice(), [Out::Write(n)] if n.as_str() == "pay-final.txn"));
    let (files, state) = take_of(&s, &both).expect("a take-away");
    assert!(state == WriteState::Writing);
    assert!(files.iter().all(|(_, tag)| tag.is_empty()), "{files:?}");
    let again = faraday_app_test::seen(s.own(Own::Press(Press::Write), &both.ctx()));
    assert!(again.outs.is_empty(), "a second press writes nothing");

    // The transaction was written and left the Outbox.
    let signed_left = TestView::device()
        .with_wallet(kits()[0].clone())
        .with_outbox_named("pay-signed.psbt")
        .with_sticks(vec![a_stick()]);
    let (files, state) = take_of(&s, &signed_left).expect("a take-away");
    assert_eq!(
        files,
        [
            (
                "pay-final.txn".to_string(),
                EN.pull_line_written_checked.to_string()
            ),
            ("pay-signed.psbt".to_string(), String::new()),
        ]
    );
    assert!(state == WriteState::Ready);
    let labels = button_labels(&s, &signed_left);
    assert!(
        !labels.iter().any(|l| l == EN.step_make_again),
        "{labels:?}"
    );
    assert_eq!(labels.iter().filter(|l| *l == EN.step_remove).count(), 1);
    let fx = faraday_app_test::seen(s.own(Own::Press(Press::Write), &signed_left.ctx()));
    assert!(matches!(fx.outs.as_slice(), [Out::Write(n)] if n.as_str() == "pay-signed.psbt"));
    let (files, state) = take_of(&s, &base).expect("a take-away");
    assert!(state == WriteState::Written);
    assert!(
        files
            .iter()
            .all(|(_, tag)| tag == EN.pull_line_written_checked),
        "{files:?}"
    );
    let labels = button_labels(&s, &base);
    assert!(
        !labels
            .iter()
            .any(|l| l == EN.step_make_again || l == EN.step_remove),
        "{labels:?}"
    );

    // The stick pulled while the transaction is written.
    let mut s = finished(&both);
    let _ = s.own(Own::Press(Press::Write), &both.ctx());
    let pulled = TestView::device()
        .with_wallet(kits()[0].clone())
        .with_outbox_named("pay-signed.psbt")
        .with_outbox_named("pay-final.txn");
    let _ = StepFlow::notice(
        &mut s,
        &faraday_kernel::Notice::Facts(faraday_kernel::FactsChanged::Sticks),
        &pulled.ctx(),
    );
    let (files, state) = take_of(&s, &pulled).expect("a take-away");
    assert!(state == WriteState::Off);
    let waiting = Text::fill(EN.files_waiting_medium, &[EN.medium_a_stick_inline]);
    assert!(
        files.iter().all(|(_, tag)| tag == waiting.as_str()),
        "{files:?}"
    );
    let (files, state) = take_of(&s, &both).expect("a take-away");
    assert!(state == WriteState::Ready, "Ready again with a stick in");
    assert!(files.iter().all(|(_, tag)| tag.is_empty()), "{files:?}");
}

/// Invariant: Nothing of a finished spend leaves while its Review is owed: Write stands dimmed and Decode it is refused, saying which step to finish first. (A nonce hold leaves no finished transaction at all: `nonce_tests` holds that.)
/// Regression: An unreviewed transaction is written to a stick or taken apart as finished from Finish's buttons.
/// Owner: app
#[test]
fn an_owed_review_keeps_the_results_in() {
    let tv = TestView::device()
        .with_wallet(kits()[0].clone())
        .with_outbox_named("pay-signed.psbt")
        .with_outbox_named("pay-final.txn")
        .with_sticks(vec![a_stick()]);
    let refused = |s: &Spend, label: &str| {
        buttons(s, &tv)
            .into_iter()
            .find(|(l, _)| l == label)
            .is_some_and(|(_, o)| matches!(o, Offered::Refused(..)))
    };
    let mut owed = finished(&tv);
    owed.open.as_mut().expect("open").work.reviewed = None;
    assert!(refused(&owed, EN.step_decode_button));
    assert!(take_of(&owed, &tv).is_some_and(|(_, w)| w == WriteState::Off));
    let why = <Spend as StepFlow>::refuses(&owed, &Own::Press(Press::Write), &tv.ctx().view);
    assert!(matches!(why, Some(crate::Refusal::ReviewFirst(_))));
}
