//! Who signs, Collect and Finish as drawn: a row per key with where it stands, the count, the
//! ways to the other signatures (Collect's pick of held copies, Scan a copy), and Finish's
//! results with Remove, Make again, Decode it and the take-away's Write, each refused where a
//! nonce hold or an owed Review keeps the spend in.

use faraday_app_test::TestView;
use faraday_kernel::session::FileKind;
use faraday_kernel::shared::AnyChange;
use faraday_kernel::shared::session::Change;
use faraday_kernel::{CodeOf, FileId, FlowFx, StepFlow, route};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::{FlowPress, ShowFlow, TakeState, WriteState};
use faraday_strings::EN;
use faraday_testkit::{kits, spend, spend_complete, test_seeds};

use crate::review_tests::{at_review, drawn_lines};
use crate::sign_tests::{offered_flow, tap_continue};
use crate::{Out, Own, Press, Spend, State, Step};

pub(crate) type P = FlowPress<Step, Press>;

/// Every press and text a frame of the flow draws at `size`.
pub(crate) fn frame(flow: &State, tv: &TestView, size: (u16, u16)) -> (Vec<P>, Vec<String>) {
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
pub(crate) fn at_signers(tv: &TestView) -> State {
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
pub(crate) fn touch(flow: &mut State, tv: &TestView, size: (u16, u16), want: &P) -> FlowFx<Spend> {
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

/// Invariant: Signers short of a key offers Scan a key and Type the words: each asks for a key of the spend's wallet, by the camera or on that form, and the spend stays on Signers; while a stick is in they are drawn refused over the line that says to remove it, and a press asks nothing.
/// Regression: Signers had no way to bring a missing key, or opened Add a key while a stick was in, where no key loads, and did not say why.
/// Owner: app
#[test]
fn signers_asks_for_a_missing_key_and_waits_while_a_stick_is_in() {
    use faraday_ways_in::Press as W;
    let tv = || {
        TestView::demo()
            .with_selftest_passed()
            .with_key(test_seeds()[0])
            .with_loaded_wallet(kits()[0].clone())
    };
    let words = faraday_forms::Form::Words.code();
    let ways = [(W::Scan, None), (W::Form(words), Some(words))];
    for size in [(1600, 1100), (480, 640)] {
        for (way, wanted) in &ways {
            let press = FlowPress::Own(Press::Ways(way.clone()));
            let out = tv();
            let mut flow = at_signers(&out);
            let wallet = out.ctx().view.session.wallets()[0].id;
            let asked = faraday_app_test::seen(touch(&mut flow, &out, size, &press)).outs;
            assert!(
                matches!(asked.as_slice(), [Out::Key { wallet: w, form }] if *w == wallet && form == wanted),
                "{size:?}"
            );
            assert_eq!(flow.inner().at(), Step::Signers);

            let put_in = tv().with_stick_attached();
            let line = Text::fill(
                EN.step_remove_the_first,
                &[put_in
                    .showing(|v, s| Text::of(s.medium(v.facts.medium).noun()))
                    .as_str()],
            );
            let (_, texts) = frame(&flow, &put_in, size);
            assert!(texts.join(" ").contains(line.as_str()), "{texts:?}");
            let asked = faraday_app_test::seen(touch(&mut flow, &put_in, size, &press));
            assert!(
                asked.outs.is_empty() && asked.refused.len() == 1,
                "{size:?}"
            );
        }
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
    at_finish(&mut s);
    s
}

/// Takes the open spend to Finish as one that is finished and reviewed, its results under the
/// names they went out as.
pub(crate) fn at_finish(s: &mut Spend) {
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
}

fn button_labels(s: &Spend, tv: &TestView) -> Vec<String> {
    buttons(s, tv).into_iter().map(|(l, _)| l).collect()
}

/// The card's buttons: each label and how it is offered.
pub(crate) fn buttons(s: &Spend, tv: &TestView) -> Vec<(String, Offered<P>)> {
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
pub(crate) fn press(s: &mut Spend, tv: &TestView, label: &str, nth: usize) -> FlowFx<Spend> {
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

/// What Finish's filled button reads, where it is offered.
fn onward(s: &Spend, tv: &TestView) -> Option<String> {
    tv.showing(|view, show| {
        faraday_present::onward_button(s, view, show).and_then(|b| match b.offered {
            Offered::Yes(_) => Some(b.label.as_str().to_string()),
            _ => None,
        })
    })
}

/// Invariant: While a result of the finished spend waits for the stick, Finish's button reads Lock and write to the stick and asks for the lock with the names that wait; with none waiting it reads Sign another and opens Files. The spend stays open, and while its Review is owed the button is refused.
/// Regression: Finish's button read Done and left the page, so the files had to be locked and written by hand.
/// Owner: app
#[test]
fn finishs_button_locks_and_writes_what_waits_else_opens_files() {
    let wallet = || TestView::device().with_wallet(kits()[0].clone());
    let waits = wallet()
        .with_outbox_named("pay-signed.psbt")
        .with_outbox_named("pay-final.txn");
    let mut s = finished(&waits);
    let label = onward(&s, &waits).expect("offered");
    assert!(label.starts_with("Lock and write to the "), "{label}");
    let go = |s: &mut Spend, tv: &TestView| {
        let fx = s.forward(&tv.ctx()).expect("the button is taken");
        faraday_app_test::seen(fx).outs
    };
    let names = ["pay-final.txn", "pay-signed.psbt"].map(Text::of);
    assert!(matches!(
        go(&mut s, &waits).as_slice(),
        [Out::LockWrite(n, None)] if n[..] == names
    ));
    assert!(s.open().is_some());

    let none = wallet();
    assert_eq!(
        onward(&s, &none).as_deref(),
        Some(EN.spend_status_sign_another)
    );
    assert!(matches!(go(&mut s, &none).as_slice(), [Out::Files]));

    let o = s.open.as_mut().expect("open");
    o.work.reviewed = None;
    assert_eq!(onward(&s, &waits), None);
    assert!(s.forward(&waits.ctx()).is_err());
}

/// Invariant: Finish of a transaction that is not finished ends in Done, which leaves for the page the spend was opened from as a flow that is finished, and the spend stays open.
/// Regression: Finish had no way on and Back stops after a signature, so a spend signed from Spend from a backup could not come back to it.
/// Owner: app
#[test]
fn finish_ends_in_done_and_keeps_the_spend() {
    let tv = TestView::device().with_wallet(kits()[0].clone());
    let mut s = finished(&tv);
    s.open.as_mut().expect("open").work.spend.finished = None;
    assert_eq!(onward(&s, &tv).as_deref(), Some(EN.app_done));
    let Ok(fx) = s.forward(&tv.ctx()) else {
        panic!("Done is taken");
    };
    let outs = faraday_app_test::seen(fx).outs;
    assert!(matches!(
        outs.as_slice(),
        [Out::Leave(faraday_kernel::Ending::Finished)]
    ));
    assert!(s.open().is_some());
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
    assert!(
        matches!(fx.outs.as_slice(), [Out::Write(n)] if n.iter().map(|n| n.as_str()).eq(["pay-final.txn", "pay-signed.psbt"]))
    );

    let none = TestView::device()
        .with_wallet(kits()[0].clone())
        .with_sticks(vec![a_stick()]);
    assert!(take_of(&finished(&none), &none).is_none());
}

/// Invariant: Nothing of a finished spend leaves while its Review is owed: Write stands dimmed and Decode it is refused, saying which step to finish first. (A nonce hold leaves no finished transaction at all: `nonce_tests` holds that.)
/// Regression: An unreviewed transaction is written to a stick or taken apart as finished from Finish's buttons (main 9804f88c7).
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

/// Invariant: While Review is owed, Finish's Show as QR of the signed PSBT and of the finished transaction are both drawn refused and give no code, saying which step to finish first; once Review is gone through each gives its own result.
/// Regression: An unreviewed transaction, refused to the stick, was read off the screen as a code.
/// Owner: app
#[test]
fn an_owed_review_gives_no_code() {
    let tv = TestView::device()
        .with_wallet(kits()[0].clone())
        .with_outbox_named("pay-signed.psbt")
        .with_outbox_named("pay-final.txn");
    let codes = |s: &Spend| -> Vec<Offered<P>> {
        let all = buttons(s, &tv).into_iter();
        all.filter(|(l, _)| l == EN.show_as_qr)
            .map(|(_, o)| o)
            .collect()
    };
    let mut owed = finished(&tv);
    owed.open.as_mut().expect("open").work.reviewed = None;
    let drawn = codes(&owed);
    assert_eq!(drawn.len(), 2, "one for each result");
    for o in drawn {
        assert!(matches!(o, Offered::Refused(..)), "drawn refused");
    }
    for p in [Press::QrSigned, Press::QrTx] {
        let why = <Spend as StepFlow>::refuses(&owed, &Own::Press(p), &tv.ctx().view);
        assert!(matches!(why, Some(crate::Refusal::ReviewFirst(_))));
    }

    let mut s = finished(&tv);
    let mut given = Vec::new();
    for nth in 0..2 {
        let fx = faraday_app_test::seen(press(&mut s, &tv, EN.show_as_qr, nth));
        given.extend(fx.outs.into_iter().map(|o| match o {
            Out::Code(of, _) => of,
            _ => panic!("Show as QR gives a code"),
        }));
    }
    assert!(matches!(
        given.as_slice(),
        [CodeOf::SignedPsbt, CodeOf::FinishedTransaction]
    ));
}

/// What an effect asked of the session: the files it puts out, by name, and the wallets it marks
/// checked.
pub(crate) fn put_and_checked(fx: FlowFx<Spend>) -> (Vec<String>, usize) {
    let (mut puts, mut checks) = (Vec::new(), 0);
    for change in faraday_app_test::seen(fx).changes {
        match faraday_app_test::changed(change).0 {
            AnyChange::Session(Change::PutOutbox(put)) => puts.push(put.name.as_str().to_string()),
            AnyChange::Session(Change::MarkChecked(_)) => checks += 1,
            _ => {}
        }
    }
    (puts, checks)
}

fn on_continue(flow: &mut State, tv: &TestView) -> (Vec<String>, usize) {
    put_and_checked(route::<Spend>(
        flow,
        FlowPress::<Step, Press>::continue_hit().into(),
        &tv.ctx(),
    ))
}

/// Invariant: A complete PSBT's signed file and finished transaction go to the Outbox at the Continue that ends its review (Transaction, then the wallet's Check), and not before; Check's Continue also tells the session the wallet is checked.
/// Regression: Continue only moved the step, so a spend whose last signature came by a copy reached Finish with no file For the stick and nothing to lock and write, and each later spend of the wallet asked for its Check again.
/// Owner: app
#[test]
fn the_continue_that_ends_the_review_puts_a_complete_spends_files_out() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[0].clone());
    let mut flow = offered_flow(&tv, spend_complete().expect("the signed spend"));
    assert_eq!(flow.inner().at(), Step::Transaction);
    assert_eq!(on_continue(&mut flow, &tv), (Vec::new(), 0));
    assert_eq!(flow.inner().at(), Step::Check);
    let (puts, checks) = on_continue(&mut flow, &tv);
    assert_eq!(puts, ["spend-signed.psbt", "spend-final.txn"]);
    assert_eq!(checks, 1);
}

/// Invariant: Finish of a transaction with every signature its wallet needs that still cannot be finished says that its script is not satisfied, and one short of signatures how many it needs.
/// Regression: Finish said "Needs 1 more signature" whatever kept the transaction from being finished, so the person looked for a signature that would not help.
/// Owner: app
#[test]
fn finish_says_why_a_signed_transaction_is_not_finished() {
    let (_, cosigned) = spend().expect("the Savings spend");
    let cautions = |tv: &TestView| -> Vec<String> {
        let mut flow = offered_flow(tv, cosigned.clone());
        let _ = touch(&mut flow, tv, (1600, 1100), &FlowPress::Open(Step::Finish));
        assert_eq!(flow.inner().at(), Step::Finish);
        let lines = drawn_lines(flow.inner(), tv).into_iter();
        lines
            .filter(|(k, _)| *k == "caution")
            .map(|(_, t)| t)
            .collect()
    };
    let loaded = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[0].clone());
    let more = format!(" {}", EN.step_more);
    let short = Text::fill(EN.step_needs, &["1", &more, EN.step_signature]);
    assert_eq!(cautions(&loaded), [short.as_str()]);
    // With no wallet here to say it needs two, the one signature in it is all that is asked, and
    // the script still wants another.
    assert_eq!(cautions(&TestView::demo()), [EN.wallet_script_unsatisfied]);
}

/// Invariant: A copy that completes a spend already reviewed owes the review again, and none of its files goes out before it: the Continue that ends that review puts them out and opens the next step.
/// Regression: The review of the unsigned PSBT vouched for whatever a copy brought, so files nobody read went to the stick.
/// Owner: app
#[test]
fn a_copy_that_completes_a_reviewed_spend_waits_for_its_review() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[0].clone());
    let mut flow = at_signers(&tv);
    let copy = Own::Collect {
        name: Text::of("cosigner.psbt"),
        bytes: Bytes::new(spend_complete().expect("the signed spend")),
    };
    let fx = route::<Spend>(&mut flow, faraday_kernel::FlowMsg::Own(copy), &tv.ctx());
    assert_eq!(put_and_checked(fx).0, Vec::<String>::new());
    assert_eq!(flow.inner().at(), Step::Transaction);
    let (puts, _) = on_continue(&mut flow, &tv);
    assert_eq!(puts, ["spend-signed.psbt", "spend-final.txn"]);
}
