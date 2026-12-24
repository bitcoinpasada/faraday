//! Where a spend came from: the held file it was opened from and the stick Import and sign brought
//! that file in from, both the open spend's own.

use faraday_app_test::{TestView, changed, seen};
use faraday_kernel::session::{Changed, FileKind};
use faraday_kernel::shared::session::{Change, Done};
use faraday_kernel::shared::{AnyChange, Changed as Shared, Done as Reply};
use faraday_kernel::{
    Carried, Feature, FileId, FlowFx, FlowMsg, KeyId, Notice, StepFlow, WalletId, route,
};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::FlowPress;
use faraday_testkit::{kits, spend, spend_complete, test_seeds};

use crate::finish_tests::{frame, touch};
use crate::sign_tests::{continued, offered_flow, tap_continue};
use crate::{Msg, Out, Own, Press, Spend, State, Step};

/// Wide, where the page stands whole in the frame.
const WIDE: (u16, u16) = (1600, 1100);

/// `own` sent through the flow's root.
fn sent(flow: &mut State, tv: &TestView, own: Own) -> FlowFx<Spend> {
    route::<Spend>(flow, FlowMsg::Own(own), &tv.ctx())
}

/// The replies to the held files `fx` asks for.
fn reads(fx: FlowFx<Spend>) -> Vec<impl FnOnce(&[u8]) -> Msg> {
    let read = |change| {
        let (any, reply) = changed(change);
        matches!(any, AnyChange::Session(Change::TakeFile(_))).then(|| {
            move |bytes: &[u8]| {
                reply(Reply::Session(Done::TakeFile(Ok(Bytes::new(
                    bytes.to_vec(),
                )))))
                .0
            }
        })
    };
    seen(fx).changes.into_iter().filter_map(read).collect()
}

/// `own`, which asks for a held file, sent and its read answered with `bytes`: what that answer
/// asks for.
fn opened_by(flow: &mut State, tv: &TestView, own: Own, bytes: &[u8]) -> FlowFx<Spend> {
    let mut asked = reads(sent(flow, tv, own));
    assert_eq!(asked.len(), 1, "one file is read");
    let answer = asked.remove(0)(bytes);
    route::<Spend>(flow, answer, &tv.ctx())
}

/// The complete spend open in `flow` taken to Finish by its drawn Continues, each file it puts in
/// the Outbox taken there: their names.
fn continued_to_finish(flow: &mut State, tv: &TestView) -> Vec<String> {
    let mut names = Vec::new();
    for _ in 0..8 {
        if flow.inner().at() == Step::Finish {
            return names;
        }
        if flow.inner().at() == Step::Signers {
            // Nothing is left to sign: Finish is opened from Your choices.
            let _ = touch(flow, tv, WIDE, &FlowPress::Open(Step::Finish));
            continue;
        }
        for change in seen(continued(flow, tv)).changes {
            let (any, reply) = changed(change);
            if let AnyChange::Session(Change::PutOutbox(put)) = any {
                names.push(put.name.as_str().to_string());
                let id = FileId::minted(200 + u32::try_from(names.len()).unwrap_or(0));
                let (msg, _) = reply(Reply::Session(Done::PutOutbox(Ok(id))));
                let _ = route::<Spend>(flow, msg, &tv.ctx());
            }
        }
    }
    panic!("Continue never reached Finish");
}

/// The stick Finish's drawn button writes to with no stick in, which must be Lock and write.
fn writes_to(flow: &mut State, tv: &TestView) -> Option<String> {
    match seen(continued(flow, tv)).outs.as_slice() {
        [Out::LockWrite(_, stick)] => stick.as_ref().map(|s| s.as_str().to_string()),
        _ => panic!("Finish's button is Lock and write"),
    }
}

/// `view` with the files `names` waiting in the Outbox.
fn waiting(view: TestView, names: &[String]) -> TestView {
    names.iter().fold(view, |v, n| v.with_outbox_named(n))
}

/// Invariant: A file that does not open as a spend leaves the open one the stick it came from: Finish's Lock and write still names that stick.
/// Regression: The stick was noted when a file was asked for, not when it opened, so Import and sign of an unreadable file from another stick sent the open spend's results to that one.
/// Owner: app
#[test]
fn a_file_that_does_not_open_leaves_the_open_spend_its_stick() {
    let held = || {
        TestView::demo()
            .with_key(test_seeds()[0])
            .with_loaded_wallet(kits()[0].clone())
            .with_inbox_file("pay-unsigned.psbt", FileKind::Psbt)
            .with_inbox_file("other.psbt", FileKind::Psbt)
    };
    let tv = held();
    let (first, second) = (FileId::minted(100), FileId::minted(101));
    let mut flow = <Spend as Feature>::start(&mut Carried::empty(), &tv.ctx()).0;
    let from = Own::FileFrom(first, Text::of("id:a"));
    let complete = spend_complete().expect("the signed spend");
    let _ = opened_by(&mut flow, &tv, from, &complete);
    let names = continued_to_finish(&mut flow, &tv);
    let tv = waiting(held(), &names);
    assert_eq!(writes_to(&mut flow, &tv).as_deref(), Some("id:a"));
    for other in [Own::FileFrom(second, Text::of("id:b")), Own::File(second)] {
        let _ = opened_by(&mut flow, &tv, other, b"no psbt");
        assert_eq!(writes_to(&mut flow, &tv).as_deref(), Some("id:a"));
    }
}

/// Invariant: A PSBT Import and sign brought in from a stick, on another network than an empty session's, is opened again after the move with that stick: Finish's Lock and write names it.
/// Regression: Only the PSBT and its name crossed the move, so with the stick pulled Lock and write locked and wrote nothing.
/// Owner: app
#[test]
fn a_psbt_that_moves_the_network_keeps_its_stick() {
    use faraday_bip::keys::Network;
    use faraday_kernel::session::Followed;
    let before = TestView::device().with_inbox_file("pay.psbt", FileKind::Psbt);
    let mut flow = <Spend as Feature>::start(&mut Carried::empty(), &before.ctx()).0;
    let from = Own::FileFrom(FileId::minted(100), Text::of("id:a"));
    let complete = spend_complete().expect("the signed spend");
    for change in seen(opened_by(&mut flow, &before, from, &complete)).changes {
        let (any, reply) = changed(change);
        if matches!(any, AnyChange::Session(Change::Follow(_))) {
            let moves = Ok(Followed::Moves(Network::Testnet));
            let (msg, _) = reply(Reply::Session(Done::Follow(moves)));
            let _ = route::<Spend>(&mut flow, msg, &before.ctx());
        }
    }
    let mut carried = Carried::empty();
    <Spend as Feature>::carry(&mut flow, &mut carried);

    let empty = TestView::device_on(Network::Testnet);
    let mut flow = <Spend as Feature>::start(&mut carried, &empty.ctx()).0;
    // The wallet is loaded in the new build.
    let held = || {
        let mut tv = TestView::device_on(Network::Testnet).with_loaded_wallet(kits()[0].clone());
        tv.edit_session();
        tv
    };
    let tv = held();
    let came = Shared::Session(Changed::WalletCame(WalletId::minted(0)));
    let _ = <Spend as Feature>::notice(&mut flow, &Notice::Shared(&came), &tv.ctx());
    let names = continued_to_finish(&mut flow, &tv);
    let tv = waiting(held(), &names);
    assert_eq!(writes_to(&mut flow, &tv).as_deref(), Some("id:a"));
}

/// Invariant: Collect's pick leaves out the very file the spend was opened from, whatever it is called now, and offers another file that has its name.
/// Regression: The spend's own file was known by its name, so a cosigner's copy brought in under it once the first had left Files was missing from the pick, with no way to its signature.
/// Owner: app
#[test]
fn a_cosigners_copy_of_the_spends_own_name_is_offered() {
    let held = |first: &str, second: &str| {
        TestView::demo()
            .with_key(test_seeds()[0])
            .with_loaded_wallet(kits()[0].clone())
            .with_inbox_file(first, FileKind::Psbt)
            .with_inbox_file(second, FileKind::Psbt)
    };
    let tv = held("tx.psbt", "other.psbt");
    let (plain, _) = spend().expect("the Savings spend");
    let mut flow = offered_flow(&tv, plain.clone());
    let _ = opened_by(&mut flow, &tv, Own::File(FileId::minted(100)), &plain);
    while flow.inner().at() != Step::Signers {
        tap_continue(&mut flow, &tv);
    }
    // The first renamed in Files, and a cosigner's copy there under the name it had.
    let later = held("first.psbt", "tx.psbt");
    let _ = route::<Spend>(&mut flow, FlowMsg::Open(Step::Collect), &later.ctx());
    let (hits, _) = frame(&flow, &later, (1600, 1100));
    let offered = |n| hits.contains(&FlowPress::Own(Press::CollectFile(FileId::minted(n))));
    assert!(!offered(100), "the spend's own file");
    assert!(offered(101), "the cosigner's");
}

/// Invariant: Of two files asked for one after the other, only the later one's answer opens a spend; and a file whose spend was given up before its answer, by Cancel or by the last key leaving, opens none.
/// Regression: The answer of a file asked for earlier opens over the one the person asked for last, and they review and sign another transaction than the one they picked.
/// Owner: app
#[test]
fn only_the_file_asked_for_last_opens() {
    let tv = TestView::demo()
        .with_inbox_file("first.psbt", FileKind::Psbt)
        .with_inbox_file("second.psbt", FileKind::Psbt);
    let (_, bytes) = spend().expect("the Savings spend");
    let (first, second) = (FileId::minted(100), FileId::minted(101));
    let source = |flow: &State| flow.inner().spends().map(|o| o.source.as_str().to_string());
    let mut flow = <Spend as Feature>::start(&mut Carried::empty(), &tv.ctx()).0;
    // The same file asked for twice, then the other: only the last ask is awaited.
    let mut asked = Vec::new();
    for id in [second, first, second] {
        asked.extend(reads(sent(&mut flow, &tv, Own::File(id))));
    }
    let last = asked.pop().expect("the last ask");
    for earlier in asked {
        let _ = route::<Spend>(&mut flow, earlier(&bytes), &tv.ctx());
        assert_eq!(source(&flow), None, "an earlier ask");
    }
    let _ = route::<Spend>(&mut flow, last(&bytes), &tv.ctx());
    assert_eq!(source(&flow).as_deref(), Some("second.psbt"));

    let gone = Shared::Session(Changed::KeyGone(KeyId::minted(0)));
    for last_key in [false, true] {
        let asked = reads(sent(&mut flow, &tv, Own::File(first)));
        if last_key {
            let _ = <Spend as Feature>::notice(&mut flow, &Notice::Shared(&gone), &tv.ctx());
        } else {
            let _ = sent(&mut flow, &tv, Own::GivenUp);
        }
        for answer in asked {
            let _ = route::<Spend>(&mut flow, answer(&bytes), &tv.ctx());
        }
        assert_eq!(source(&flow), None, "last key: {last_key}");
        let _ = opened_by(&mut flow, &tv, Own::File(second), &bytes);
    }
}

/// `bytes` brought by Spend from a backup to the spend `s`: whether a note was posted.
fn brought(s: &mut Spend, tv: &TestView, bytes: &[u8]) -> bool {
    let mut asked = reads(s.own(Own::Brought(FileId::minted(100)), &tv.ctx()));
    assert_eq!(asked.len(), 1, "one file is read");
    let FlowMsg::Own(taken) = asked.remove(0)(bytes) else {
        panic!("the read answers the flow");
    };
    !seen(s.own(taken, &tv.ctx())).notes.is_empty()
}

/// Invariant: A PSBT Spend from a backup brings while a spend is under way never replaces it: a copy of its own transaction is collected into it, and another transaction is refused with a note, the signatures collected and the nonce round open both kept; with the spend finished, or none open, it opens as a new spend.
/// Regression: Every PSBT brought opened as a new spend, so a cosigner's copy was not added and another transaction took the place of what was signed or collected.
/// Owner: app
#[test]
fn a_psbt_brought_joins_the_spend_under_way_or_is_refused() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[0].clone())
        .with_inbox_file("brought.psbt", FileKind::Psbt);
    let (first, copy) = spend().expect("the Savings spend");
    let other = faraday_testkit::unsigned(&kits()[1]).expect("another spend");
    let txid = |s: &Spend| s.open().expect("a spend").work.spend.txid;
    let mut s = Spend::new();
    assert!(!brought(&mut s, &tv, &first), "none open: it opens");
    let own = txid(&s);

    // A round open: another transaction leaves it as it is.
    let o = s.open.as_mut().expect("a spend");
    let psbt = o.work.spend.psbt.clone();
    let round = faraday_psbt::MusigSession::new(own, &[1; 32]);
    assert!(o.keep_round(&psbt, Some(round)));
    assert!(brought(&mut s, &tv, &other), "it is refused with a note");
    assert_eq!(txid(&s), own);
    assert!(s.open().is_some_and(|o| o.round_held()));

    // A cosigner's copy joins; another transaction then leaves its signature in.
    assert!(!brought(&mut s, &tv, &copy));
    assert_eq!(txid(&s), own);
    let collected = |s: &Spend| s.open().expect("a spend").work.spend.collected.len();
    assert_eq!(collected(&s), 1);
    assert!(brought(&mut s, &tv, &other));
    assert_eq!((txid(&s), collected(&s)), (own, 1));

    // Finished, a new one starts.
    let mut s = Spend::new();
    let complete = spend_complete().expect("the signed spend");
    assert!(!brought(&mut s, &tv, &complete));
    assert!(s.finished(), "it came with every signature");
    assert!(!brought(&mut s, &tv, &other));
    assert_ne!(txid(&s), own);
}
