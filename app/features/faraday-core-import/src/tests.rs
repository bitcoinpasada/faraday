//! Reading a Bitcoin Core wallet file from Files: the two-hop read, the passphrase, the refusals
//! and what a lock leaves. The wallet files are the vectors Bitcoin Core wrote
//! (`tools/vectors/core-wallet/`).

use faraday_app_test::{Seen, TestView, changed, seen, work};
use faraday_bip::keys::Network;
use faraday_kernel::session::{self, AddRefusal, FileKind};
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::{
    AtLock, Carried, Ctx, Feature, FileId, FlowMsg, FlowRefusal, Notice, StepFlow, WalletId,
};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_present::{FlowPress, ShowFlow};
use faraday_strings::EN;

use crate::{CoreImport, Msg, Out, Own, Press, Refusal, State, Step, Verdict, WhyNotWhole};

/// A key of the computer's keyboard, as the field's route brings it.
fn hardware(key: Key) -> Typed {
    Typed {
        key,
        by: KeyBy::Hardware,
    }
}

mod file;
mod sheet_checksum;

const PLAIN: &[u8] = include_bytes!("../../../../tools/vectors/core-wallet/plain.dat");
const ENCRYPTED: &[u8] = include_bytes!("../../../../tools/vectors/core-wallet/encrypted.dat");
const MULTISIG: &[u8] = include_bytes!("../../../../tools/vectors/core-wallet/activemultisig.dat");

/// The one file Files holds in these tests.
fn file() -> FileId {
    FileId::minted(100)
}

fn view() -> TestView {
    TestView::device().with_inbox_file("plain-wallet.dat", FileKind::CoreWallet)
}

/// The device's context on the network the vectors were written on.
fn ctx(view: &TestView) -> Ctx<'_> {
    let mut cx = view.ctx();
    cx.view.mode.network = Network::Regtest;
    cx
}

fn started(cx: &Ctx<'_>) -> State {
    <CoreImport as Feature>::start(&mut Carried::empty(), cx).0
}

fn send(state: &mut State, cx: &Ctx<'_>, msg: Msg) -> Seen<Msg, Out> {
    seen(<CoreImport as Feature>::update(state, msg, cx))
}

fn press(state: &mut State, cx: &Ctx<'_>, p: Press) -> Seen<Msg, Out> {
    send(state, cx, FlowMsg::Own(Own::Press(p)))
}

fn type_in(state: &mut State, cx: &Ctx<'_>, text: &str) {
    for c in text.chars() {
        let _ = send(state, cx, FlowMsg::Own(Own::Key(hardware(Key::Char(c)))));
    }
}

/// The message the session's answer to the one file asked for makes: the bytes, or none.
fn answer_take(mut fx: Seen<Msg, Out>, bytes: Option<&[u8]>) -> Msg {
    let change = fx.changes.pop().expect("a file asked for");
    let (any, reply) = changed(change);
    let AnyChange::Session(session::Change::TakeFile(take)) = any else {
        panic!("a file taken");
    };
    assert_eq!(take.0, file());
    let got = bytes
        .map(|b| Bytes::new(b.to_vec()))
        .ok_or(faraday_keys::Refusal::NoSuchFile);
    reply(Done::Session(session::Done::TakeFile(got))).0
}

/// Read from the File card: the bytes asked for and answered, then the job run and answered.
fn read(state: &mut State, cx: &Ctx<'_>, bytes: &[u8]) {
    let fx = send(state, cx, FlowMsg::Forward);
    let msg = answer_take(fx, Some(bytes));
    let mut fx = send(state, cx, msg);
    let job = fx.jobs.pop().expect("a read job");
    let (kind, msg) = work(job);
    assert_eq!(kind, crate::update::READ);
    let _ = send(state, cx, msg);
}

/// Every control the card draws, by its label (the passphrase field's as "box" and "eye"): the
/// press it carries and whether it is offered or drawn refused.
fn drawn(state: &State, view: &TestView) -> Vec<(String, Press, bool)> {
    view.showing(|v, show| {
        let own = |p: FlowPress<Step, Press>| match p {
            FlowPress::Own(p) => Some(p),
            _ => None,
        };
        let mut out = Vec::new();
        let mut add = |label: String, o: Offered<FlowPress<Step, Press>>| match o {
            Offered::Yes(p) => out.extend(own(p).map(|p| (label, p, true))),
            Offered::Refused(p, _) => out.extend(own(p).map(|p| (label, p, false))),
            Offered::No => {}
        };
        for block in ShowFlow::card(state.inner(), v, show).0 {
            match block {
                Block::Buttons(buttons) => {
                    for b in buttons {
                        add(b.label.as_str().to_owned(), b.offered);
                    }
                }
                Block::Rows(rows) => {
                    for r in rows {
                        add(r.headline.as_str().to_owned(), r.offered);
                    }
                }
                Block::Choose(c) => {
                    // A file row is pressed as drawn: the flow refuses it, not the row.
                    for r in c.rows {
                        add(r.name.as_str().to_owned(), Offered::Yes(r.press));
                    }
                }
                Block::Pass(m) => {
                    add("box".to_owned(), m.press);
                    add("eye".to_owned(), m.eye);
                }
                _ => {}
            }
        }
        out
    })
}

/// What the flow says to a press: its refusal, if any.
fn refused(state: &State, view: &Ctx<'_>, p: Press) -> Option<FlowRefusal<Refusal>> {
    <CoreImport as Feature>::refuses(state, &Msg::Own(Own::Press(p)), &view.view)
}

/// A press as the person makes it, through the one gate: the line it is refused with, if it is.
fn refused_line(state: &mut State, cx: &Ctx<'_>, p: Press) -> Option<String> {
    let fx = seen(faraday_kernel::route::<CoreImport>(
        state,
        FlowMsg::Own(Own::Press(p)),
        cx,
    ));
    fx.refused.first().map(|n| {
        faraday_app_test::with_show(|show| match n.words(show) {
            faraday_kernel::Line::Fixed(t) => t.to_string(),
            faraday_kernel::Line::Filled(t) => t.as_str().to_string(),
        })
    })
}

/// What the open card says is wrong.
fn lost(state: &State, view: &TestView) -> Vec<String> {
    view.showing(|v, show| {
        let blocks = ShowFlow::card(state.inner(), v, show).0;
        let lost = blocks.iter().filter_map(|b| match b {
            Block::Lost(l) => Some(l.text.as_str().to_owned()),
            _ => None,
        });
        lost.collect()
    })
}

fn chosen(cx: &Ctx<'_>) -> State {
    let mut state = started(cx);
    let _ = press(&mut state, cx, Press::File(file()));
    state
}

/// Invariant: An encrypted wallet's passphrase typed in the field opens it, and the field is empty once the read has started whatever comes of it.
/// Regression: The passphrase stayed in the field after Read, or was never handed to the reader, so an encrypted wallet's keys went unchecked.
/// Owner: app
#[test]
fn the_passphrase_opens_an_encrypted_wallet_and_leaves_the_field() {
    let view = view();
    let cx = ctx(&view);
    let mut state = chosen(&cx);
    type_in(&mut state, &cx, "faraday");
    assert!(!state.inner().pass.is_empty());
    read(&mut state, &cx, ENCRYPTED);
    let w = state.inner().wallet().expect("a wallet");
    assert_eq!(w.passphrase, faraday_core_wallet::Passphrase::Opened);
    assert_eq!(state.inner().verdict(), Some(Verdict::Whole));
    assert!(state.inner().pass.is_empty());
    // On the Result the field is not on show: a key typed there goes nowhere.
    type_in(&mut state, &cx, "faraday");
    assert!(state.inner().pass.is_empty());
}

/// Invariant: A wrong passphrase shows the wrong-passphrase verdict, draws no Take row, and nothing of the file goes to Wallets.
/// Regression: A file whose passphrase failed was offered to Wallets as a whole one, or drew Take rows `main` drew none of.
/// Owner: app
#[test]
fn a_wrong_passphrase_shows_its_verdict_and_nothing_is_taken() {
    let view = view();
    let cx = ctx(&view);
    let mut state = chosen(&cx);
    type_in(&mut state, &cx, "not it");
    read(&mut state, &cx, ENCRYPTED);
    assert_eq!(state.inner().verdict(), Some(Verdict::WrongPassphrase));
    // The Result draws no Take row for a file that is not whole, so none is pressed.
    let rows = drawn(&state, &view);
    assert!(!rows.iter().any(|(_, p, _)| matches!(p, Press::Take(_))));
    // Were one pressed all the same, its refusal names the passphrase.
    assert!(matches!(
        refused(&state, &cx, Press::Take(0)),
        Some(FlowRefusal::Own(Refusal::NotWhole(
            WhyNotWhole::WrongPassphrase
        )))
    ));
}

/// Invariant: A file of another kind is refused with the reader's words and the flow stays on the File card.
/// Regression: A file that was no wallet opened an empty Result.
/// Owner: app
#[test]
fn a_file_of_another_kind_is_refused_on_the_file_card() {
    let view = view();
    let cx = ctx(&view);
    let mut state = chosen(&cx);
    read(&mut state, &cx, b"this is not a database at all");
    let flow = state.inner();
    assert_eq!(flow.at(), Step::File);
    let why = flow.refusal().expect("a refusal");
    assert_eq!(why.message().as_str(), EN.core_wallet_not_sqlite);
}

/// Invariant: Read is refused while a stick is in the way, with the stick's words, and asks the session for nothing.
/// Regression: Read took the chosen file and the passphrase with a stick attached.
/// Owner: app
#[test]
fn read_is_refused_while_a_stick_is_in_the_way() {
    let view = view().with_stick_attached();
    let cx = ctx(&view);
    let mut state = chosen(&cx);
    let refused = StepFlow::onward(state.inner(), &cx.view);
    assert!(
        matches!(refused, faraday_kernel::Onward::Refused(Refusal::Stick(_))),
        "the container's Continue is drawn refused with the stick's words"
    );
    let fx = send(&mut state, &cx, FlowMsg::Forward);
    assert!(fx.changes.is_empty());
    assert!(matches!(state.refused(), Some(Refusal::Stick(_))));
}

/// Invariant: A stick that arrives after the file's bytes were asked for stops the read: the job is never started and the passphrase is gone.
/// Regression: The read began with the passphrase after a stick had arrived.
/// Owner: app
#[test]
fn a_stick_arriving_before_the_bytes_come_stops_the_read() {
    let free = view();
    let cx = ctx(&free);
    let mut state = chosen(&cx);
    type_in(&mut state, &cx, "faraday");
    let fx = send(&mut state, &cx, FlowMsg::Forward);
    let msg = answer_take(fx, Some(ENCRYPTED));
    let stuck = view().with_stick_attached();
    let cx = ctx(&stuck);
    faraday_kernel::AtLock::stick_arrived(&mut state);
    let _ = <CoreImport as Feature>::notice(
        &mut state,
        &Notice::Facts(faraday_kernel::FactsChanged::Sticks),
        &cx,
    );
    let fx = send(&mut state, &cx, msg);
    assert!(fx.jobs.is_empty());
    assert!(state.inner().pass.is_empty());
    assert!(state.inner().wallet().is_none());
}

/// Invariant: A file that left Files before Read is refused, and one that leaves while its bytes are asked for ends the read and the card says so.
/// Regression: Read took a file that was no longer in Files.
/// Owner: app
#[test]
fn a_file_that_left_files_is_refused() {
    let with = view();
    let cx = ctx(&with);
    let mut state = chosen(&cx);
    let without = TestView::device();
    let bare = ctx(&without);
    let fx = send(&mut state, &bare, FlowMsg::Forward);
    assert!(fx.changes.is_empty());
    assert!(matches!(state.refused(), Some(Refusal::NoneInFiles)));
    // Gone between the ask and the answer.
    let fx = send(&mut state, &cx, FlowMsg::Forward);
    let msg = answer_take(fx, None);
    let fx = send(&mut state, &cx, msg);
    assert!(fx.jobs.is_empty());
    assert!(!state.inner().running());
    assert_eq!(lost(&state, &with).len(), 1);
}

/// Invariant: An answer that belongs to an earlier ask is dropped: bytes that come after the flow was left start no read, a read that ends after it is dropped, the flow kept where it was, and a wallet the sheet's hold added opens no page.
/// Regression: A late answer opened a Result in a flow that had been left.
/// Owner: app
#[test]
fn a_late_answer_is_dropped() {
    let view = view();
    let cx = ctx(&view);
    let mut state = chosen(&cx);
    let fx = send(&mut state, &cx, FlowMsg::Forward);
    let late_bytes = answer_take(fx, Some(PLAIN));
    let _ = <CoreImport as Feature>::notice(&mut state, &Notice::Left, &cx);
    let fx = send(&mut state, &cx, late_bytes);
    assert!(fx.jobs.is_empty());
    // A read in flight, the flow left, the read ends.
    let mut state = chosen(&cx);
    let fx = send(&mut state, &cx, FlowMsg::Forward);
    let msg = answer_take(fx, Some(PLAIN));
    let mut fx = send(&mut state, &cx, msg);
    let job = fx.jobs.pop().expect("a read job");
    let (_, done) = work(job);
    let at = state.inner().at();
    let _ = <CoreImport as Feature>::notice(&mut state, &Notice::Left, &cx);
    let _ = send(&mut state, &cx, done);
    assert!(state.inner().wallet().is_none());
    assert_eq!(state.inner().at(), at);
    // The sheet's hold given, the flow left, the session answers.
    let mut state = waiting_for_the_sheet(&cx);
    let mut fx = press(&mut state, &cx, Press::Confirm);
    let (_, reply) = changed(fx.changes.pop().expect("the wallet confirmed"));
    let _ = <CoreImport as Feature>::notice(&mut state, &Notice::Left, &cx);
    let done = Done::Session(session::Done::ConfirmWallet(Ok(WalletId::minted(9))));
    let fx = send(&mut state, &cx, reply(done).0);
    assert!(fx.outs.is_empty() && fx.notes.is_empty());
}

/// Invariant: While a file is read, a press on the controls the File card draws (another file, the passphrase field's box) says to wait and changes nothing; the eye still passes.
/// Regression: A press on the passphrase field's box during a read was accepted and moved the field's focus mid-read.
/// Owner: app
#[test]
fn nothing_else_is_pressed_while_a_file_is_read() {
    let view = view();
    let cx = ctx(&view);
    let mut state = chosen(&cx);
    let _ = send(&mut state, &cx, FlowMsg::Forward);
    assert!(state.inner().running());
    let controls = drawn(&state, &view);
    for label in ["box", "plain-wallet.dat"] {
        let (_, p, _) = controls.iter().find(|(l, _, _)| l == label).expect(label);
        assert_eq!(
            refused_line(&mut state, &cx, p.clone()).as_deref(),
            Some(faraday_strings::EN.flow_refused_running),
            "{label}"
        );
        assert!(state.inner().running(), "{label} left the read running");
    }
    let (_, eye, on) = controls.iter().find(|(l, _, _)| l == "eye").expect("eye");
    assert!(on, "the eye is offered");
    assert!(refused(&state, &cx, eye.clone()).is_none());
    assert!(refused_line(&mut state, &cx, eye.clone()).is_none());
    assert!(matches!(
        <CoreImport as Feature>::refuses(&state, &FlowMsg::Forward, &cx.view),
        Some(FlowRefusal::Running)
    ));
}

/// Invariant: While a wallet is being added from the Result card, Another and every Take row are drawn refused as busy and are refused.
/// Regression: A second Take during an add sent a second wallet whose answer replaced the first, and Another left the card under the add.
/// Owner: app
#[test]
fn nothing_else_is_pressed_while_a_wallet_is_added() {
    let view = view();
    let cx = ctx(&view);
    let mut state = chosen(&cx);
    read(&mut state, &cx, PLAIN);
    let before = drawn(&state, &view);
    assert!(before.iter().any(|(_, p, on)| *p == Press::Take(0) && *on));
    let _ = press(&mut state, &cx, Press::Take(0));
    assert!(state.inner().running());
    let during = drawn(&state, &view);
    let busy: Vec<_> = during
        .iter()
        .filter(|(_, p, _)| matches!(p, Press::Take(_) | Press::Another))
        .collect();
    assert!(busy.len() >= 2, "Another and a Take row are drawn");
    for (label, p, on) in busy {
        assert!(!on, "{label} is drawn refused");
        assert_eq!(
            refused_line(&mut state, &cx, p.clone()).as_deref(),
            Some(faraday_strings::EN.flow_refused_running),
            "{label}"
        );
    }
    assert!(state.inner().running(), "the add runs on");
}

/// Invariant: Enter in the passphrase field reads the chosen file as the Read button does, once.
/// Regression: The computer's Enter did nothing in the passphrase field.
/// Owner: app
#[test]
fn enter_in_the_passphrase_field_reads() {
    let view = view();
    let cx = ctx(&view);
    let mut state = chosen(&cx);
    let fx = send(
        &mut state,
        &cx,
        FlowMsg::Own(Own::Key(hardware(Key::Enter))),
    );
    assert_eq!(fx.changes.len(), 1);
    assert!(state.inner().running());
    // A second Enter while it is read asks for nothing, and no key goes into the field.
    type_in(&mut state, &cx, "faraday");
    assert!(state.inner().pass.is_empty());
    let fx = send(
        &mut state,
        &cx,
        FlowMsg::Own(Own::Key(hardware(Key::Enter))),
    );
    assert!(fx.changes.is_empty() && state.inner().running());
}

/// Invariant: Take sends the active pair to the session as a wallet read from the file, and the session's answer opens the wallet's page; an answer of another ask does not.
/// Regression: Take never reached the session, or opened Wallets on a stale answer.
/// Owner: app
#[test]
fn take_adds_the_pair_as_a_wallet_and_opens_it() {
    let view = view();
    let cx = ctx(&view);
    let mut state = chosen(&cx);
    read(&mut state, &cx, PLAIN);
    let mut fx = press(&mut state, &cx, Press::Take(0));
    let change = fx.changes.pop().expect("a wallet added");
    let (any, reply) = changed(change);
    let AnyChange::Session(session::Change::AddWallet(add)) = any else {
        panic!("a wallet added");
    };
    assert!(matches!(
        add.source,
        session::WalletSource::Named(ref n) if n.as_str() == "plain-wallet.dat"
    ));
    let id = WalletId::minted(7);
    let msg = reply(Done::Session(session::Done::AddWallet(Ok(id)))).0;
    // The same answer after the flow was left is of an ask since forgotten: dropped.
    let late = {
        let mut other = chosen(&cx);
        read(&mut other, &cx, PLAIN);
        let mut f = press(&mut other, &cx, Press::Take(0));
        let (_, r) = changed(f.changes.pop().expect("a second add"));
        let late = r(Done::Session(session::Done::AddWallet(Ok(id)))).0;
        let _ = <CoreImport as Feature>::notice(&mut other, &Notice::Left, &cx);
        let fx = send(&mut other, &cx, late);
        assert!(fx.outs.is_empty());
        msg
    };
    let fx = send(&mut state, &cx, late);
    assert!(matches!(fx.outs.as_slice(), [Out::Took(got)] if *got == id));
}

/// The multisig file read and its first pair taken: the state with the session's answer that the wallet waits for its sheet, and the message of the confirmation asked for.
fn waiting_for_the_sheet(cx: &Ctx<'_>) -> State {
    let mut state = chosen(cx);
    read(&mut state, cx, MULTISIG);
    let mut fx = press(&mut state, cx, Press::Take(0));
    let (any, reply) = changed(fx.changes.pop().expect("a wallet added"));
    let AnyChange::Session(session::Change::AddWallet(add)) = any else {
        panic!("a wallet added");
    };
    let confirm = session::Confirm {
        policy: add.policy,
        name: add.name,
        source: add.source,
    };
    let done = Done::Session(session::Done::AddWallet(Err(AddRefusal::Unconfirmed(
        confirm,
    ))));
    let fx = send(&mut state, cx, reply(done).0);
    assert!(fx.outs.is_empty() && fx.notes.is_empty());
    state
}

/// The labels the wallet confirmation sheet draws, the hold's included, and each fact as its
/// label and value: the sheet the flow declares, as the step-flow fill places it. None while no
/// sheet stands.
fn sheet_drawn(state: &State, view: &TestView) -> Vec<String> {
    view.showing(|v, show| {
        let Some(line) = ShowFlow::confirm_line(state.inner(), v, show) else {
            return Vec::new();
        };
        let dialog = faraday_present::confirm::dialog(
            line.sheet,
            show.strings(),
            Offered::Yes(line.hold),
            line.cancel,
        );
        let mut out = Vec::new();
        for block in dialog.sheet.body.0 {
            match block {
                Block::Rows(rows) => {
                    out.extend(rows.iter().map(|r| r.headline.as_str().to_owned()))
                }
                Block::Hold(h) => out.push(h.label.as_str().to_owned()),
                Block::Fact { label, value, .. } => {
                    out.push(format!("{}: {}", label.as_str(), value.as_str()))
                }
                _ => {}
            }
        }
        out
    })
}

/// Invariant: A wallet of several keys the session holds back is shown on a sheet with each of its keys and a hold, and the hold adds it and opens its page; the wallet is added by nothing else.
/// Regression: The wallet of several keys was refused in words and Take of a Core wallet's multisig never added it.
/// Owner: app
#[test]
fn a_wallet_of_several_keys_waits_on_its_sheet_for_the_hold() {
    let view = view();
    let cx = ctx(&view);
    let mut state = waiting_for_the_sheet(&cx);
    let shown = sheet_drawn(&state, &view);
    assert!(shown.iter().any(|l| l.starts_with("Key 1 · ")), "{shown:?}");
    assert!(shown.iter().any(|l| l.starts_with("Key 2 · ")), "{shown:?}");
    assert!(shown.iter().any(|l| l == EN.wallet_confirm_hold));
    let mut fx = press(&mut state, &cx, Press::Confirm);
    let (any, reply) = changed(fx.changes.pop().expect("the wallet confirmed"));
    assert!(matches!(
        any,
        AnyChange::Session(session::Change::ConfirmWallet(_))
    ));
    let id = WalletId::minted(9);
    let fx = send(
        &mut state,
        &cx,
        reply(Done::Session(session::Done::ConfirmWallet(Ok(id)))).0,
    );
    assert!(matches!(fx.outs.as_slice(), [Out::Took(got)] if *got == id));
}

/// Invariant: A key the person ticks on the sheet goes with the wallet its hold adds, so the wallet keeps it as a key checked, and the hold says the wallet added with how many of its keys stay unchecked; a press on a key of no sheet changes nothing.
/// Regression: The sheet of Read a Bitcoin Core wallet said "Not checked" of a cosigner's key and took no tick, where main's does, and the hold said nothing of the keys still unchecked.
/// Owner: app
#[test]
fn a_key_ticked_on_the_sheet_goes_with_the_wallet_its_hold_adds() {
    let view = view();
    let cx = ctx(&view);
    let mut state = waiting_for_the_sheet(&cx);
    let keys = state.inner().confirm.as_ref().expect("a sheet").1.len();
    assert!(keys > 1, "a wallet of several keys");
    // The sheet the flow declares offers a tick on each key.
    let drawn = view.showing(|v, show| {
        ShowFlow::confirm_line(state.inner(), v, show).and_then(|l| l.ticks.map(|t| t.ticked.len()))
    });
    assert_eq!(drawn, Some(keys), "the sheet takes ticks");
    let _ = press(&mut state, &cx, Press::Tick(1));
    let _ = press(&mut state, &cx, Press::Tick(0));
    let _ = press(&mut state, &cx, Press::Tick(0));
    let mut fx = press(&mut state, &cx, Press::Confirm);
    let (_, reply) = changed(fx.changes.pop().expect("the wallet confirmed"));
    let id = WalletId::minted(9);
    let fx = send(
        &mut state,
        &cx,
        reply(Done::Session(session::Done::ConfirmWallet(Ok(id)))).0,
    );
    let [Out::Ticked { wallet, ticks, .. }, Out::Took(took)] = fx.outs.as_slice() else {
        panic!("the ticks go with the wallet taken");
    };
    assert_eq!((*wallet, *took), (id, id));
    assert_eq!(ticks.iter().filter(|t| **t).count(), 1, "{ticks:?}");
    assert!(ticks[1], "the key ticked");
    // The wallet is said added, with every key but the one ticked unchecked.
    let said = faraday_app_test::with_show(|show| match fx.notes[0].words(show) {
        faraday_kernel::Line::Fixed(t) => t.to_string(),
        faraday_kernel::Line::Filled(t) => t.as_str().to_string(),
    });
    let words = faraday_present::confirm::added_words(&EN, "", keys - 1);
    assert_eq!(said, words.as_str());
    // Nothing waits any more: a press on a key ticks nothing and says nothing.
    let fx = press(&mut state, &cx, Press::Tick(1));
    assert!(fx.outs.is_empty() && fx.notes.is_empty());
}

/// Invariant: Cancel on the sheet, Back from the Result and a lock each put the waiting wallet away unadded, and the session's refusal of the confirmation is said.
/// Regression: A wallet put away stayed on the sheet, or a confirmation the session refused came in silently.
/// Owner: app
#[test]
fn a_wallet_on_the_sheet_is_put_away_by_cancel_back_and_a_lock() {
    let view = view();
    let cx = ctx(&view);
    let mut state = waiting_for_the_sheet(&cx);
    let _ = press(&mut state, &cx, Press::Decline);
    assert!(
        !sheet_drawn(&state, &view)
            .iter()
            .any(|l| l == EN.wallet_confirm_hold)
    );
    let mut state = waiting_for_the_sheet(&cx);
    let _ = send(&mut state, &cx, FlowMsg::Back);
    assert!(state.inner().confirm.is_none());
    let mut state = waiting_for_the_sheet(&cx);
    state.at_lock();
    assert!(state.inner().confirm.is_none());
    // A refused confirmation says why and opens nothing.
    let mut state = waiting_for_the_sheet(&cx);
    let mut fx = press(&mut state, &cx, Press::Confirm);
    let (_, reply) = changed(fx.changes.pop().expect("the wallet confirmed"));
    let done = Done::Session(session::Done::ConfirmWallet(Err(
        faraday_keys::Refusal::NoSuchFile,
    )));
    let fx = send(&mut state, &cx, reply(done).0);
    assert!(fx.outs.is_empty());
    assert_eq!(fx.notes.len(), 1);
}

/// Invariant: Cancel, and Another on the Result, leave nothing of the file: none is chosen, no passphrase is typed and no Result opens.
/// Regression: The passphrase typed for one wallet stayed in the field for the next, or the wallet read before opened under it.
/// Owner: app
#[test]
fn cancel_and_another_forget_the_file() {
    let view = view();
    let cx = ctx(&view);
    for end in [FlowMsg::Cancel, FlowMsg::Own(Own::Press(Press::Another))] {
        let mut state = chosen(&cx);
        read(&mut state, &cx, PLAIN);
        let _ = send(&mut state, &cx, FlowMsg::Open(Step::File));
        type_in(&mut state, &cx, "faraday");
        let _ = send(&mut state, &cx, end);
        assert_eq!(state.inner().at(), Step::File);
        assert!(!state.holds().any() && !state.inner().file_chosen());
        let _ = send(&mut state, &cx, FlowMsg::Open(Step::Result));
        assert_eq!(state.inner().at(), Step::File);
    }
}

/// Invariant: A lock leaves nothing of the flow held: the passphrase typed and the file chosen are gone, and the area reports none held.
/// Regression: The chosen file or the passphrase stayed in the flow after a lock.
/// Owner: app
#[test]
fn a_lock_wipes_the_passphrase_and_the_chosen_file() {
    let view = view();
    let cx = ctx(&view);
    let mut state = chosen(&cx);
    type_in(&mut state, &cx, "faraday");
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds().any());
    assert!(state.inner().pass.is_empty());
    assert!(state.inner().chosen.is_none());
}

/// Invariant: A wallet file chosen in Files while the page stands on another's Result shows the File card with it chosen, ready to read; nothing of the other is shown.
/// Regression: The page stayed on the Result with no wallet to show and no Read, so the file chosen looked like one that could not be read.
/// Owner: app
#[test]
fn a_file_chosen_from_files_over_a_result_starts_at_the_file() {
    let view = view().with_inbox_file("other.dat", FileKind::CoreWallet);
    let cx = ctx(&view);
    let mut state = chosen(&cx);
    read(&mut state, &cx, PLAIN);
    assert_eq!(state.inner().at(), Step::Result);
    let _ = <CoreImport as Feature>::notice(&mut state, &Notice::Left, &cx);
    let other = cx.view.session.inbox()[1].id;
    let _ = press(&mut state, &cx, Press::File(other));
    let flow = state.inner();
    assert_eq!(flow.at(), Step::File);
    assert!(flow.wallet().is_none());
    assert!(matches!(
        StepFlow::onward(flow, &cx.view),
        faraday_kernel::Onward::Ready
    ));
}
