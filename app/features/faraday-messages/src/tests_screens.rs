//! What the two pages draw and what a press on them does.

use faraday_app_test::{hits_of, seen, with_show};
use faraday_kernel::{Ctx, Feature, FlowMsg, route};
use faraday_port::Text;
use faraday_present::{FlowPress, Page as _, Present};
use faraday_text::secret::SecretText;

use crate::tests::{NESTED, OF_SPENDING, SPENDING, session, trezor, wallet, with_cx};
use crate::{
    CheckFlow, CheckOwn, CheckPress, Format, Messages, Msg, Out, Page, Press, SignFlow, SignOwn,
    SignPress, SignStep, State,
};

fn started(cx: &Ctx<'_>) -> State {
    <Messages as Feature>::start(&mut faraday_kernel::Carried::empty(), cx).0
}

/// Every press the page on show draws.
fn drawn(state: &State, cx: &Ctx<'_>) -> Vec<Press> {
    with_show(|show| {
        let model = Messages::present(state, &cx.view, show);
        hits_of((800, 2000), |ui| Messages::draw(&model, ui))
            .into_iter()
            .map(|hit| hit.press)
            .collect()
    })
}

/// Presses what the page draws and nothing else.
fn press(state: &mut State, cx: &Ctx<'_>, press: Press) -> faraday_app_test::Seen<Msg, Out> {
    assert!(
        drawn(state, cx).contains(&press),
        "the page draws no such control"
    );
    seen(<Messages as Feature>::update(state, press.into(), cx))
}

fn sign(p: SignPress) -> Press {
    Press::Sign(FlowPress::Own(p))
}

/// Invariant: A wallet's row on Sign a message's Address card is a control, and pressing it chooses that wallet and opens the Message card.
/// Regression: The row sends another wallet's press, or is not drawn, so a wallet cannot be chosen from the screen.
/// Owner: app
#[test]
fn a_wallet_row_chooses_that_wallet_and_opens_the_message() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let mut state = started(cx);
        let _ = press(&mut state, cx, sign(SignPress::Wallet(wallet(SPENDING))));
        assert_eq!(state.sign.inner().chosen(), Some((wallet(SPENDING), 0)));
        assert_eq!(
            <SignFlow as faraday_kernel::StepFlow>::at(state.sign.inner()),
            SignStep::Text
        );
    });
}

/// Invariant: A format the chosen wallet's script cannot sign in is drawn dimmed on the Format card, and pressing it is refused with its reason and changes nothing.
/// Regression: A nested SegWit wallet is moved onto BIP-322, which no signature of its can follow.
/// Owner: app
#[test]
fn a_format_the_script_cannot_carry_is_refused_when_pressed() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let mut state = started(cx);
        let _ = press(&mut state, cx, sign(SignPress::Wallet(wallet(NESTED))));
        let _ = seen(route::<SignFlow>(
            &mut state.sign,
            FlowMsg::Own(SignOwn::Scanned(SecretText::of("Hello"))),
            cx,
        ));
        let _ = press(&mut state, cx, Press::Sign(FlowPress::continue_hit()));
        let out = press(&mut state, cx, sign(SignPress::Format(Format::Bip322)));
        assert_eq!(state.sign.inner().format(), Format::Bip137);
        assert_eq!(out.refused.len(), 1);
        assert_eq!(
            <SignFlow as faraday_kernel::StepFlow>::at(state.sign.inner()),
            SignStep::Format
        );
    });
}

/// Invariant: Pressing Sign the message on the Signature card, once every rule before the key held, asks the session owner to sign at the receive address chosen, and the flow then waits for its answer.
/// Regression: The press is not drawn, or is lost without a word, or asks again while an answer is awaited.
/// Owner: app
#[test]
fn the_signature_card_asks_the_session_to_sign() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let mut state = started(cx);
        let _ = press(&mut state, cx, sign(SignPress::Wallet(wallet(SPENDING))));
        let _ = seen(route::<SignFlow>(
            &mut state.sign,
            FlowMsg::Own(SignOwn::Scanned(SecretText::of("Hello"))),
            cx,
        ));
        let _ = press(&mut state, cx, Press::Sign(FlowPress::continue_hit()));
        let _ = press(&mut state, cx, sign(SignPress::Format(Format::Bip322)));
        let asked = press(&mut state, cx, sign(SignPress::Sign));
        assert_eq!(asked.changes.len(), 1);
        assert!(<SignFlow as faraday_kernel::StepFlow>::running(
            state.sign.inner()
        ));
        let again = press(&mut state, cx, sign(SignPress::Sign));
        assert!(again.changes.is_empty());
        assert_eq!(again.refused.len(), 1);
    });
}

/// Invariant: Check a signed message draws Open the wallet only for an address a loaded wallet holds, and pressing it hands that wallet to the parent.
/// Regression: Open the wallet is drawn for an address no wallet holds, or opens another wallet.
/// Owner: app
#[test]
fn the_check_offers_the_wallet_the_address_was_found_in() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let mut state = started(cx);
        state.page = Page::CheckMessage;
        let open = Press::Check(FlowPress::Own(CheckPress::OpenWallet));
        let _ = seen(route::<CheckFlow>(
            &mut state.check,
            FlowMsg::Own(CheckOwn::Brought {
                name: Text::of("m"),
                text: trezor("Hello"),
            }),
            cx,
        ));
        assert!(!drawn(&state, cx).contains(&open));
        let policy = &s.wallets[SPENDING as usize].policy;
        let here = policy
            .address_at(cx.compute, s.keys.network(), false, 2)
            .map(|a| a.to_string())
            .unwrap_or_default();
        let junk = faraday_psbt::base64::encode(&[7u8; 65]);
        let _ = seen(route::<CheckFlow>(
            &mut state.check,
            FlowMsg::Own(CheckOwn::Brought {
                name: Text::of("m"),
                text: faraday_psbt::message::signed_text(&here, &junk, "Hello"),
            }),
            cx,
        ));
        let out = press(&mut state, cx, open);
        assert!(matches!(out.outs.as_slice(), [Out::Wallet(w)] if *w == wallet(SPENDING)));
    });
}

/// Invariant: Check a signed message's pick draws a row for each signed message's file of the Inbox and none for a file of another kind; pressing a file's row asks the session to read that file.
/// Regression: The files of the Inbox are not offered on the pick, so a signed message brought by stick can only be scanned, a PSBT is offered as a message, or the row reads another file.
/// Owner: app
#[test]
fn the_check_pick_offers_the_inboxs_messages() {
    let mut s = session(&[OF_SPENDING], false);
    let id = faraday_kernel::FileId::minted(3);
    let other = faraday_kernel::FileId::minted(4);
    s.inbox.push(faraday_kernel::session::FileView {
        id,
        name: Text::of("signed.txt"),
        kind: faraday_kernel::session::FileKind::Message,
        secret: false,
    });
    s.inbox.push(faraday_kernel::session::FileView {
        id: other,
        name: Text::of("spend.psbt"),
        kind: faraday_kernel::session::FileKind::Psbt,
        secret: false,
    });
    with_cx(&s, |cx| {
        let mut state = started(cx);
        state.page = Page::CheckMessage;
        let file = Press::Check(FlowPress::Own(CheckPress::File(id)));
        let shown = drawn(&state, cx);
        assert!(shown.contains(&file));
        assert!(!shown.contains(&Press::Check(FlowPress::Own(CheckPress::File(other)))));
        let asked = press(&mut state, cx, file);
        assert_eq!(asked.changes.len(), 1);
    });
}
