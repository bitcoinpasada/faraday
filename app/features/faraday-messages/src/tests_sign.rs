//! Sign a message with the session owner: what is shown of its answer, what refuses before it is
//! asked, the receive address, the typed message and what a change drops.

use faraday_app_test::{changed, seen, with_show};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{self, MessageRefusal};
use faraday_kernel::shared::Done as Reply;
use faraday_kernel::{AtLock, Ctx, FlowMsg, Line, StepFlow, Worded};
use faraday_organisms::content::Block;
use faraday_port::Text;
use faraday_port::event::Key;
use faraday_present::ShowFlow;
use faraday_psbt::message::{Error, Format as Standard, Signed};
use faraday_text::secret::SecretText;

use crate::sign::Signature;
use crate::tests::{NESTED, OF_SPENDING, SPENDING, session, wallet, with_cx};
use crate::{Format, SignFlow, SignOwn, SignRefusal};

pub(crate) type Made = Result<Signed, MessageRefusal>;

/// What the session owner's job signs (`faraday-session`'s `signed_message`) for the test key's
/// wallets, kept as made: a feature's test does not hold a key (A35, the key boundary).
/// Spending (native SegWit, BIP-322) at receive 0 and 1, and the nested wallet (BIP-137) at 0.
pub(crate) const SPENDING_0: (&str, &str) = (
    "tb1qv0a20kkj63gek9mldffmgvqxjpjz6m72s2e3h5",
    "AkcwRAIgUIKdT47NLKUQk+J8JvDw93oHYvxT7Wukl/lioLEws3ECIGtFd/029cz/eydICk8BN4B0xXYWeUBmIJQsm6ndJICLASEDnZT+//fW1nFOdloLFinYvXJdMhTVMFh1KaIGyifNSJg=",
);
const SPENDING_1: (&str, &str) = (
    "tb1quhr7yc89v4m0hzhy26uaj0m63h5qxlmptfy797",
    "AkcwRAIgTbohwDPj2XSQB+LWS0gdBtMKrpgY2f2k/aEYby6mbOICIDNB0XXxWVL+GPUPk2eSNj/+4DRq70CYrK7GrnO/I2uJASECeOyXcer4Ngv3PI0afOh3o6uvvIQAi+ekTOD0X0yVAOQ=",
);
/// Spending's receive 0, signed for "Another".
const SPENDING_0_OTHER: &str = "AkcwRAIgLkJLFn0UluMIDOQ44OCfgnUoz3W0RHmr0fVFP8A/c8ACIH7M9TQ5XVglTRcxF4dTVGhIm+7KxDY3J5T8sNfJk5l9ASEDnZT+//fW1nFOdloLFinYvXJdMhTVMFh1KaIGyifNSJg=";
const NESTED_0: (&str, &str) = (
    "2MvebkrABdCnLUkTaLMfGs8jXFrPjeq2xrD",
    "IxzGxdzy+nlsJ7W5JBtuLsKZrJnvbcAFJknLZj4xcrhhXNAhjydoWSdp6xnQ4L/qUpnPU0JPl/ufLfktfYOD9Kg=",
);

pub(crate) fn signed_as(of: (&str, &str), format: Standard) -> Made {
    Ok(Signed {
        address: Text::of(of.0),
        signature: Text::of(of.1),
        format,
    })
}

pub(crate) fn own_of(msg: FlowMsg<crate::SignStep, SignOwn>) -> SignOwn {
    match msg {
        FlowMsg::Own(own) => own,
        _ => panic!("an answer is the flow's own message"),
    }
}

/// A flow on wallet `n` with `message` written, Sign pressed and answered with `answer`.
fn signed_with(cx: &Ctx<'_>, n: u32, message: &str, answer: Made) -> SignFlow {
    let mut flow = ready(cx, n, message);
    answer_to(&mut flow, cx, answer);
    flow
}

pub(crate) fn ready(cx: &Ctx<'_>, n: u32, message: &str) -> SignFlow {
    let mut flow = SignFlow::new();
    let _ = flow.own(SignOwn::Wallet(wallet(n)), cx);
    let _ = flow.own(SignOwn::Scanned(SecretText::of(message)), cx);
    flow
}

/// Presses Sign and gives the session owner's `answer` back.
fn answer_to(flow: &mut SignFlow, cx: &Ctx<'_>, answer: Made) {
    let mut asked = seen(flow.own(SignOwn::Sign, cx));
    deliver(flow, cx, &mut asked, answer);
}

fn deliver(
    flow: &mut SignFlow,
    cx: &Ctx<'_>,
    asked: &mut faraday_app_test::Seen<FlowMsg<crate::SignStep, SignOwn>, crate::Out>,
    answer: Made,
) {
    let (_, reply) = changed(asked.changes.remove(0));
    let (msg, _) = reply(Reply::Session(session::Done::SignMessage(answer)));
    let _ = flow.own(own_of(msg), cx);
}

fn spoken(why: SignRefusal) -> String {
    with_show(|show| match why.words(show) {
        Line::Fixed(s) => s.to_string(),
        Line::Filled(t) => t.as_str().to_string(),
    })
}

/// Invariant: A signature the session owner returns for the receive address asked for and the message written is shown, in BIP-322 for a native SegWit wallet and BIP-137 for a nested one.
/// Regression: A signature that was made is dropped, or shown in the wrong format.
/// Owner: app
#[test]
fn a_signature_made_for_the_address_asked_is_shown() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let made = signed_as(SPENDING_0, Standard::Bip322);
        let flow = signed_with(cx, SPENDING, "Hello World", made.clone());
        let shown = flow.signature().map(|g| g.signature.clone());
        assert_eq!(shown, made.ok().map(|m| m.signature));
        assert_eq!(flow.problem(), None);
        assert!(!flow.message().is_empty());
        let made = signed_as(NESTED_0, Standard::Bip137);
        let flow = signed_with(cx, NESTED, "Hello World", made.clone());
        assert_eq!(
            flow.signature().map(|g| (g.signature.clone(), g.format)),
            made.ok().map(|m| (m.signature, Format::Bip137))
        );
    });
}

/// Invariant: A signature that does not verify for the receive address asked for and the message written is never shown: one made for another message, one for another address, and one that is no signature.
/// Regression: A signature the key made for something else, or garbage, is shown as the signature of this message.
/// Owner: app
#[test]
fn a_signature_that_does_not_verify_is_not_shown() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let other_message = signed_as((SPENDING_0.0, SPENDING_0_OTHER), Standard::Bip322);
        let flow = signed_with(cx, SPENDING, "Hello World", other_message);
        assert!(flow.signature().is_none());
        assert!(matches!(
            flow.problem(),
            Some(SignRefusal::Signing(crate::Why::Invalid))
        ));
        let other_address = signed_as(SPENDING_1, Standard::Bip322);
        let flow = signed_with(cx, SPENDING, "Hello World", other_address);
        assert!(flow.signature().is_none());
        assert!(matches!(flow.problem(), Some(SignRefusal::NotYourKey(_))));
        let mut junk = signed_as(SPENDING_0, Standard::Bip322);
        if let Ok(j) = junk.as_mut() {
            j.signature = Text::of(&faraday_psbt::base64::encode(&[7u8; 65]));
        }
        let flow = signed_with(cx, SPENDING, "Hello World", junk);
        assert!(flow.signature().is_none());
        assert!(flow.problem().is_some());
    });
}

/// Invariant: Each refusal the session owner gives for a message is worded as the person is told it: held for its backup, key not loaded, not this device's key, no derivation, another address, and the signing's own refusals.
/// Regression: A refusal is shown as another's words, or with no key named where it names one.
/// Owner: app
#[test]
fn each_refusal_of_the_session_is_worded() {
    let s = session(&[OF_SPENDING], false);
    let fp = Fingerprint([0x0a, 0x1b, 0x2c, 0x3d]);
    let words = &faraday_strings::EN;
    let cases: [(MessageRefusal, String); 12] = [
        (MessageRefusal::Held(fp), words.message_waits_backup.into()),
        (MessageRefusal::Gone, words.wallet_no_such_wallet.into()),
        (MessageRefusal::NotSingle, words.wallet_messages_are.into()),
        (
            MessageRefusal::NoFingerprint,
            words.wallet_the_wallet_s_xpub.into(),
        ),
        (MessageRefusal::NoOrigin, words.wallet_the_wallet_s.into()),
        (
            MessageRefusal::NotLoaded(fp),
            words.wallet_the_wallet_s_key.into(),
        ),
        (MessageRefusal::Index, words.wallet_the_wallet_s.into()),
        (
            MessageRefusal::NotYourKey(fp),
            Text::fill(words.wallet_not_your_key, &["0a1b2c3d"])
                .as_str()
                .into(),
        ),
        (
            MessageRefusal::CannotDerive(fp),
            Text::fill(words.message_key_cannot_derive, &["0a1b2c3d"])
                .as_str()
                .into(),
        ),
        (
            MessageRefusal::NotThisAddress(fp),
            Text::fill(words.message_key_not_this_address, &["0a1b2c3d"])
                .as_str()
                .into(),
        ),
        (
            MessageRefusal::Format(Error::UnsupportedFormat),
            words.message_error_unsupported_format.into(),
        ),
        (
            MessageRefusal::Format(Error::Invalid),
            words.message_error_invalid.into(),
        ),
    ];
    with_cx(&s, |cx| {
        for (refusal, said) in cases {
            let flow = signed_with(cx, SPENDING, "Hello World", Err(refusal));
            let problem = flow.problem();
            assert!(flow.signature().is_none());
            assert_eq!(problem.map(spoken), Some(said));
        }
    });
}

/// Invariant: The receive address a signature is asked for is the one the wallet gives at the index shown, worked out when the wallet or the index changes, and none where the key waits for its backup.
/// Regression: The Address card shows another index's address, a stale one after a step, or the address of a wallet whose key is held.
/// Owner: app
#[test]
fn the_receive_address_follows_the_wallet_and_the_index() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let at = |i: u32| {
            s.wallets[SPENDING as usize]
                .policy
                .address_at(cx.compute, s.keys.network(), false, i)
                .map(|a| a.to_string())
                .unwrap_or_default()
        };
        let mut flow = SignFlow::new();
        assert!(flow.address().is_empty());
        let _ = flow.own(SignOwn::Wallet(wallet(SPENDING)), cx);
        assert_eq!(flow.address().as_str(), at(0));
        let _ = flow.own(SignOwn::Index(1), cx);
        assert_eq!(flow.address().as_str(), at(1));
        assert_ne!(at(0), at(1));
        let _ = flow.own(SignOwn::Index(-1), cx);
        assert_eq!(flow.address().as_str(), at(0));
    });
    let waiting = session(&[OF_SPENDING], true);
    with_cx(&waiting, |cx| {
        let mut flow = SignFlow::new();
        let _ = flow.own(SignOwn::Wallet(wallet(SPENDING)), cx);
        assert!(flow.address().is_empty());
    });
}

/// Invariant: A change before the signature, the wallet, the index, the format or one character of the message, drops the signature shown, and an answer that comes after such a change is not shown.
/// Regression: A signature of an earlier message or address stays on the card after the person changes what was signed.
/// Owner: app
#[test]
fn a_change_drops_the_signature_and_a_late_answer() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let made = signed_as(SPENDING_0, Standard::Bip322);
        let changes: [SignOwn; 4] = [
            SignOwn::Index(1),
            SignOwn::Scanned(SecretText::of("Hello")),
            SignOwn::Field(faraday_text_field::Msg::Key(Key::Char('!'))),
            SignOwn::Format(Format::Bip322),
        ];
        for change in changes {
            let mut flow = signed_with(cx, SPENDING, "Hello World", made.clone());
            assert!(flow.signature().is_some());
            let _ = flow.own(change, cx);
            assert!(flow.signature().is_none());
        }
        let mut flow = ready(cx, SPENDING, "Hello World");
        let mut asked = seen(flow.own(SignOwn::Sign, cx));
        // A change that leaves the signature verifying: only the answer's lateness refuses it.
        let _ = flow.own(SignOwn::Format(Format::Bip137), cx);
        deliver(&mut flow, cx, &mut asked, made);
        assert!(flow.signature().is_none());
    });
}

/// Invariant: An answer is taken only for the ask it answers: after an ask, a change and a second ask, the first ask's answer arriving first is dropped and the second's is shown.
/// Regression: The first answer is taken for the second ask, so a signature of another address is refused as a false alarm and the good one is then dropped.
/// Owner: app
#[test]
fn only_the_live_asks_answer_is_taken() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let mut flow = ready(cx, SPENDING, "Hello World");
        let mut first = seen(flow.own(SignOwn::Sign, cx));
        // The change the person cannot press while waiting, sent past `refuses`.
        let _ = flow.own(SignOwn::Index(1), cx);
        let _ = flow.own(SignOwn::Index(-1), cx);
        let mut second = seen(flow.own(SignOwn::Sign, cx));
        deliver(
            &mut flow,
            cx,
            &mut first,
            signed_as(SPENDING_1, Standard::Bip322),
        );
        assert!(flow.signature().is_none());
        assert_eq!(flow.problem(), None);
        assert!(StepFlow::running(&flow));
        deliver(
            &mut flow,
            cx,
            &mut second,
            signed_as(SPENDING_0, Standard::Bip322),
        );
        assert!(flow.signature().is_some());
        assert!(!StepFlow::running(&flow));
    });
}

/// Invariant: While the session owner signs, every press that changes the request is refused, and the answer is still taken.
/// Regression: A press changes the wallet, index, message or format under an ask in flight, or is dropped without a word.
/// Owner: app
#[test]
fn presses_that_change_the_request_are_refused_while_it_signs() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let mut flow = ready(cx, SPENDING, "Hello World");
        let _ = seen(flow.own(SignOwn::Sign, cx));
        for own in [
            SignOwn::Sign,
            SignOwn::Another,
            SignOwn::Index(1),
            SignOwn::Format(Format::Bip322),
            SignOwn::Wallet(wallet(SPENDING)),
            SignOwn::Scanned(SecretText::of("x")),
            SignOwn::Scan,
        ] {
            assert_eq!(flow.refuses(&own, &cx.view), Some(SignRefusal::Waiting));
        }
        let answer = Ok(Signature {
            address: Text::default(),
            signature: Text::default(),
            format: Format::Bip322,
        });
        assert_eq!(flow.refuses(&SignOwn::Signed(0, answer), &cx.view), None);
    });
}

/// Invariant: The Message step's choice line shows the first line with text of the message with each hidden or direction character marked.
/// Regression: The line is drawn raw, so a right-to-left override or a zero-width space reads as another statement than the one signed.
/// Owner: app
#[test]
fn the_message_choice_line_marks_hidden_characters() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        for hidden in ['\u{202E}', '\u{200B}'] {
            let flow = ready(cx, SPENDING, &format!("\n\npay{hidden}me\nsecond"));
            let marked = format!("pay{}me", faraday_text_field::visible::HIDDEN_MARK);
            assert_eq!(
                flow.answer(crate::SignStep::Text),
                Some(crate::SignAnswer::Written(Text::of(&marked)))
            );
        }
    });
}

/// Invariant: The Signature card shows the whole message with each hidden or direction character marked before Sign is pressed, and a signature made later does not change it.
/// Regression: The card shows no message until a signature arrives, or draws it raw, so a person signs a statement other than the one they read (main 38a890f28).
/// Owner: app
#[test]
fn the_signature_card_marks_the_message_before_signing() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        for hidden in ['\u{202E}', '\u{200B}'] {
            let mut flow = ready(
                cx,
                SPENDING,
                &format!("I owe Bob 1 BTC{hidden}CTB 01\nsecond"),
            );
            let _ = flow.forward(cx);
            let _ = flow.own(SignOwn::Format(Format::Bip322), cx);
            assert_eq!(flow.at(), crate::SignStep::Signature);
            let marked = format!(
                "I owe Bob 1 BTC{}CTB 01\nsecond",
                faraday_text_field::visible::HIDDEN_MARK
            );
            assert!(flow.signature().is_none());
            let drawn = with_show(|show| {
                <SignFlow as ShowFlow>::card(&flow, &cx.view, show)
                    .0
                    .iter()
                    .find_map(|b| {
                        if let Block::Fact { label, value, .. } = b
                            && label.as_str() == faraday_strings::EN.app_message
                        {
                            Some(value.as_str().to_string())
                        } else {
                            None
                        }
                    })
            });
            assert_eq!(drawn, Some(marked));
        }
    });
}

/// Invariant: A message typed into the field is held as typed, is part of what is signed, and is gone after a lock; a lock leaves nothing of it for the next unlock.
/// Regression: A typed message, which may itself be a seed, survives a lock or is not what the signing is asked for.
/// Owner: app
#[test]
fn a_typed_message_is_what_is_signed_and_a_lock_empties_it() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let mut flow = SignFlow::new();
        let _ = flow.own(SignOwn::Wallet(wallet(SPENDING)), cx);
        for c in "bacon".chars() {
            let _ = flow.own(
                SignOwn::Field(faraday_text_field::Msg::Key(Key::Char(c))),
                cx,
            );
        }
        assert_eq!(flow.message().secret().as_str(), "bacon");
        let mut asked = seen(flow.own(SignOwn::Sign, cx));
        let (change, _) = changed(asked.changes.remove(0));
        let faraday_kernel::shared::AnyChange::Session(session::Change::SignMessage(sign)) = change
        else {
            panic!("the session owner is asked to sign a message");
        };
        assert_eq!(sign.text.as_str(), "bacon");
        assert!(AtLock::holds(&flow).typed);
        flow.at_lock();
        assert!(flow.message().is_empty());
        assert!(!AtLock::holds(&flow).typed);
    });
}

/// Invariant: A page left keeps the message typed, the wallet, the index and the format chosen for the page shown again, until a lock; a signing still out is answered to nothing.
/// Regression: Left emptied the typed message or started the flow over and lost the wallet and format (A13: a flow left keeps what it was given until a lock), or a signing's late answer landed on the page shown again.
/// Owner: app
#[test]
fn a_page_left_keeps_the_message_and_the_answers_until_a_lock() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let mut flow = ready(cx, SPENDING, "bacon");
        let _ = flow.own(SignOwn::Format(Format::Bip137), cx);
        let mut asked = seen(flow.own(SignOwn::Sign, cx));
        let _ = faraday_app_test::left(&mut flow, cx);
        assert!(!flow.message().is_empty());
        assert!(flow.signature().is_none());
        assert_eq!(flow.format(), Format::Bip137);
        assert!(!flow.address().as_str().is_empty());
        // The answer of the signing that was out is dropped.
        deliver(
            &mut flow,
            cx,
            &mut asked,
            signed_as(SPENDING_0, Standard::Bip322),
        );
        assert!(flow.signature().is_none());
        AtLock::at_lock(&mut flow);
        assert!(flow.message().is_empty());
    });
}

/// Invariant: Opened from a key's details, Sign a message lists and begins on the wallets of that key alone, and Another message keeps it so.
/// Regression: Another key's wallet is offered or chosen from a key's details, or Another message forgets which key it was opened from.
/// Owner: app
#[test]
fn opened_from_a_key_it_offers_that_keys_wallets_alone() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let of = s.wallets[SPENDING as usize].policy.keys()[0]
            .fingerprint()
            .map(|f| f.0);
        let mut flow = SignFlow::new();
        let begin = |of_key| SignOwn::Begin {
            wallet: None,
            of_key,
        };
        let _ = flow.own(begin(of), cx);
        assert_eq!(flow.chosen().map(|c| c.0), Some(wallet(SPENDING)));
        assert_eq!(flow.of_key(), of);
        let _ = flow.own(SignOwn::Another, cx);
        assert_eq!(flow.of_key(), of);
        assert_eq!(flow.chosen().map(|c| c.0), Some(wallet(SPENDING)));
        let _ = flow.own(begin(Some([9, 9, 9, 9])), cx);
        assert_eq!(flow.chosen(), None);
    });
}

/// Invariant: Sign is refused, with its own words, for a single-key wallet whose key is a bare extended key with no origin: the key's fingerprint is not known, so nothing is signed.
/// Regression: A wallet whose key has no origin is signed with a guessed fingerprint or path.
/// Owner: app
#[test]
fn a_key_with_no_origin_is_not_signed_with() {
    let mut s = session(&[OF_SPENDING], false);
    let bare = {
        let d = &s.wallets[SPENDING as usize].policy;
        let text = faraday_testkit::kits()[1].descriptor.clone();
        let _ = d;
        // `wpkh([fingerprint/path]xpub/<0;1>/*)` without its origin.
        let (open, close) = (text.find('['), text.find(']'));
        match (open, close) {
            (Some(o), Some(c)) => format!("{}{}", &text[..o], &text[c + 1..]),
            _ => text,
        }
    };
    let policy =
        faraday_bip::policy::WalletPolicy::parse_any(faraday_app_test::test_compute(), &bare)
            .expect("a bare extended key is a wallet's key");
    s.wallets.push(faraday_kernel::session::WalletView {
        id: wallet(7),
        name: Text::of("bare"),
        policy,
        source: faraday_kernel::session::WalletSource::Made,
        checked: true,
        network: faraday_bip::keys::Network::Testnet,
        ticks: Vec::new(),
    });
    with_cx(&s, |cx| {
        let mut flow = SignFlow::new();
        let _ = flow.own(SignOwn::Wallet(wallet(7)), cx);
        let _ = flow.own(SignOwn::Scanned(SecretText::of("Hello World")), cx);
        assert_eq!(
            flow.refuses(&SignOwn::Sign, &cx.view),
            Some(SignRefusal::NoOrigin)
        );
        assert_eq!(
            flow.refuses(&SignOwn::Wallet(wallet(7)), &cx.view),
            Some(SignRefusal::KeyNotHeld)
        );
    });
}

/// Invariant: A key typed while a card other than Text is open changes nothing: the message the person confirmed on the Text card is the one that is signed.
/// Regression: Keys reached the message's field on every card, so Backspace on the Signature card deleted the text out of sight and a letter on Format changed what Sign signed.
/// Owner: app
#[test]
fn a_key_on_a_card_other_than_text_does_not_change_the_message() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let mut flow = ready(cx, SPENDING, "hello");
        assert!(flow.forward(cx).is_ok(), "Text moves on to Format");
        assert_eq!(flow.at(), crate::SignStep::Format);
        let _ = flow.own(
            SignOwn::Field(faraday_text_field::Msg::Key(Key::Backspace)),
            cx,
        );
        let _ = flow.own(
            SignOwn::Field(faraday_text_field::Msg::Key(Key::Char('x'))),
            cx,
        );
        assert_eq!(flow.shown(), "hello");
    });
}

pub(crate) type Fx = faraday_app_test::Seen<FlowMsg<crate::SignStep, SignOwn>, crate::Out>;

/// A flow on the Signature card whose signature came back, with the effects that answer gave.
pub(crate) fn at_the_signature(cx: &Ctx<'_>) -> (SignFlow, Fx) {
    let mut flow = ready(cx, SPENDING, "Hello World");
    let _ = flow.forward(cx);
    let _ = flow.own(SignOwn::Format(Format::Bip322), cx);
    let mut asked = seen(flow.own(SignOwn::Sign, cx));
    let (_, reply) = changed(asked.changes.remove(0));
    let (msg, _) = reply(Reply::Session(session::Done::SignMessage(signed_as(
        SPENDING_0,
        Standard::Bip322,
    ))));
    let put = seen(flow.own(own_of(msg), cx));
    (flow, put)
}

/// Gives the session's answer to the put: the file stands in the Outbox as `name`.
pub(crate) fn placed(flow: &mut SignFlow, cx: &Ctx<'_>, put: &mut Fx, name: &str) {
    let (_, reply) = changed(put.changes.remove(0));
    let done = session::Done::PutOutboxBeside(Ok(session::Placed {
        file: faraday_kernel::FileId::minted(0),
        name: Text::of(name),
    }));
    let (msg, _) = reply(Reply::Session(done));
    let _ = flow.own(own_of(msg), cx);
}

/// Invariant: A signature that verifies is put in the Outbox as the signed message's file (`message-` and the address's last six characters, the address, the signature and the message as the file holds them), beside any file of that name; the take-away's Show as QR hands that same text to the public code sheet, and its Write asks for that file under the name the Outbox gave it.
/// Regression: The signature is shown with no file to write and no code, the file holds something else than the signed message, or Write asks for a name the Outbox did not give.
/// Owner: app
#[test]
fn the_signed_message_goes_to_the_outbox_and_its_code_and_write_follow_it() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let (mut flow, mut put) = at_the_signature(cx);
        let (change, reply) = changed(put.changes.remove(0));
        let faraday_kernel::AnyChange::Session(faraday_kernel::session::Change::PutOutboxBeside(
            file,
        )) = change
        else {
            panic!("the signed message is put beside the Outbox's files")
        };
        let text = faraday_psbt::message::signed_text(SPENDING_0.0, SPENDING_0.1, "Hello World");
        assert_eq!(file.name.as_str(), "message-s2e3h5.txt");
        assert_eq!(file.bytes.expose().as_slice(), text.as_str().as_bytes());
        assert_eq!(
            file.admit,
            faraday_kernel::session::Admit::Public(
                faraday_kernel::session::PublicFile::SignedMessage
            )
        );
        // Answered: the name the Outbox gave it is the file's.
        let done = session::Done::PutOutboxBeside(Ok(session::Placed {
            file: faraday_kernel::FileId::minted(0),
            name: Text::of("message-s2e3h5-2.txt"),
        }));
        let (msg, _) = reply(Reply::Session(done));
        let _ = flow.own(own_of(msg), cx);
        assert_eq!(flow.file().map(Text::as_str), Some("message-s2e3h5-2.txt"));
        let qr = seen(flow.own(SignOwn::Qr, cx));
        assert!(matches!(
            qr.outs.as_slice(),
            [crate::Out::Code(faraday_kernel::CodeOf::Message, t)] if t.as_str() == text.as_str()
        ));
        let write = seen(flow.own(SignOwn::Write, cx));
        assert!(matches!(
            write.outs.as_slice(),
            [crate::Out::Write(n)] if n.as_str() == "message-s2e3h5-2.txt"
        ));
    });
}

/// Invariant: Where the session refuses the signed message's file (the message reads as a secret) the take-away is not declared at all: no file row, no code, no Write.
/// Regression: A secret message is offered as a code on the public sheet or as a file to write (main 2b1a9b266).
/// Owner: app
#[test]
fn a_message_the_session_refuses_as_a_file_has_no_take_away_and_no_code() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let (mut flow, mut put) = at_the_signature(cx);
        let (_, reply) = changed(put.changes.remove(0));
        let (msg, _) = reply(Reply::Session(session::Done::PutOutboxBeside(Err(
            faraday_keys::Refusal::NoSuchFile,
        ))));
        let _ = flow.own(own_of(msg), cx);
        assert!(flow.file_refused());
        assert!(with_show(|show| flow.take(&cx.view, show).is_none()));
        assert!(seen(flow.own(SignOwn::Qr, cx)).outs.is_empty());
    });
}

/// Invariant: The take-away's Write stands in three states by what the Outbox and the sticks say: Ready where a stick is in and the file waits, dimmed "Waiting for a stick" on the file's row with none in, Writing once pressed while the file still waits, and Written, with the file's row marked written, after the file has left the Outbox.
/// Regression: Write is offered with no stick, never says it is under way, or the file's row never shows it was written.
/// Owner: app
#[test]
fn the_take_aways_write_has_its_three_states() {
    use faraday_present::{TakeState, WriteState};
    let s = session(&[OF_SPENDING], false);
    let stick = faraday_port::storage::StickInfo {
        id: faraday_port::storage::StickId(Text::of("one")),
        label: Text::of("FIRST"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: Default::default(),
    };
    with_cx(&s, |cx| {
        let (mut flow, mut put) = at_the_signature(cx);
        placed(&mut flow, cx, &mut put, "message-s2e3h5.txt");
        let states = |view: &faraday_app_test::TestView, flow: &SignFlow| {
            let cx = view.ctx();
            with_show(|show| {
                let take = flow.take(&cx.view, show).expect("a take-away");
                (
                    take.write.map(|w| w.state),
                    take.files.into_iter().next().map(|f| match f.state {
                        TakeState::Waiting(t) => ("waiting", t.as_str().to_string()),
                        TakeState::Written(t) => ("written", t.as_str().to_string()),
                        TakeState::Refused(t) => ("refused", t.as_str().to_string()),
                    }),
                )
            })
        };
        let waits = faraday_app_test::TestView::demo().with_outbox_named("message-s2e3h5.txt");
        let (write, file) = states(&waits, &flow);
        assert!(write == Some(WriteState::Off));
        assert_eq!(file, Some(("waiting", "Waiting for a stick".to_string())));
        let waits = waits.with_sticks(vec![stick]);
        assert!(states(&waits, &flow).0 == Some(WriteState::Ready));
        let _ = flow.own(SignOwn::Write, cx);
        assert!(states(&waits, &flow).0 == Some(WriteState::Writing));
        let gone = faraday_app_test::TestView::demo();
        let (write, file) = states(&gone, &flow);
        assert!(write == Some(WriteState::Written));
        assert_eq!(file.map(|f| f.0), Some("written"));
    });
}
