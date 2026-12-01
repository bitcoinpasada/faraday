//! Sign a message with the session owner: what is shown of its answer, what refuses before it is
//! asked, the receive address, the typed message and what a change drops.

use faraday_app_test::{changed, seen, with_show};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{self, MessageRefusal};
use faraday_kernel::shared::Done as Reply;
use faraday_kernel::{AtLock, Ctx, FlowMsg, Line, StepFlow, Worded};
use faraday_port::Text;
use faraday_port::event::Key;
use faraday_psbt::message::{Error, Format as Standard, Signed};

use crate::tests::{NESTED, OF_SPENDING, SPENDING, Session, session, wallet, with_cx};
use crate::{Format, SignFlow, SignOwn, SignRefusal};

type Made = Result<Signed, MessageRefusal>;

/// What the key behind the wallet signs for `index` of its receive chain, as the session owner's
/// job does (`faraday-session`'s `signed_message`).
fn signed_by_key(s: &Session, n: u32, index: u32, message: &str, format: Standard) -> Made {
    let c = faraday_app_test::test_compute();
    let policy = &s.wallets[n as usize].policy;
    let key = &policy.keys()[0];
    let fp = key.fingerprint().expect("the test wallet has an origin");
    let path = key
        .path()
        .expect("the test wallet has a path")
        .child(faraday_psbt::bitcoin::bip32::ChildNumber::from_normal_idx(0).expect("child 0"))
        .child(faraday_psbt::bitcoin::bip32::ChildNumber::from_normal_idx(index).expect("child"));
    let place = s.keys.position(fp).expect("the key is loaded");
    s.keys
        .sign_message(c, place, &path, policy.script_type(), message, format)
        .expect("the key is loaded")
        .map_err(MessageRefusal::Format)
}

fn own_of(msg: FlowMsg<crate::SignStep, SignOwn>) -> SignOwn {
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

fn ready(cx: &Ctx<'_>, n: u32, message: &str) -> SignFlow {
    let mut flow = SignFlow::new();
    let _ = flow.own(SignOwn::Wallet(wallet(n)), cx);
    let _ = flow.own(SignOwn::Message(Text::of(message)), cx);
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
        let made = signed_by_key(&s, SPENDING, 0, "Hello World", Standard::Bip322);
        let flow = signed_with(cx, SPENDING, "Hello World", made.clone());
        let shown = flow.signature().map(|g| g.signature.clone());
        assert_eq!(shown, made.ok().map(|m| m.signature));
        assert_eq!(flow.problem(), None);
        assert!(!flow.message().is_empty());
        let made = signed_by_key(&s, NESTED, 0, "Hello World", Standard::Bip137);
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
        let other_message = signed_by_key(&s, SPENDING, 0, "Another", Standard::Bip322);
        let flow = signed_with(cx, SPENDING, "Hello World", other_message);
        assert!(flow.signature().is_none());
        assert!(matches!(
            flow.problem(),
            Some(SignRefusal::Signing(crate::Why::Invalid))
        ));
        let other_address = signed_by_key(&s, SPENDING, 1, "Hello World", Standard::Bip322);
        let flow = signed_with(cx, SPENDING, "Hello World", other_address);
        assert!(flow.signature().is_none());
        assert!(matches!(flow.problem(), Some(SignRefusal::NotYourKey(_))));
        let mut junk = signed_by_key(&s, SPENDING, 0, "Hello World", Standard::Bip322);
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
        (MessageRefusal::NotSingle, words.message_single_key_only.into()),
        (MessageRefusal::NoFingerprint, words.wallet_the_wallet_s_xpub.into()),
        (MessageRefusal::NoOrigin, words.wallet_the_wallet_s.into()),
        (MessageRefusal::NotLoaded(fp), words.wallet_the_wallet_s_key.into()),
        (MessageRefusal::Index, words.wallet_the_wallet_s.into()),
        (
            MessageRefusal::NotYourKey(fp),
            "Key 0a1b2c3d in this wallet is not this device's key at its path".into(),
        ),
        (
            MessageRefusal::CannotDerive(fp),
            "Key 0a1b2c3d cannot derive this path".into(),
        ),
        (
            MessageRefusal::NotThisAddress(fp),
            "Key 0a1b2c3d does not give this address at its path".into(),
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
        let made = signed_by_key(&s, SPENDING, 0, "Hello World", Standard::Bip322);
        let changes: [SignOwn; 4] = [
            SignOwn::Index(1),
            SignOwn::Message(Text::of("Hello")),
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
        let _ = flow.own(
            SignOwn::Field(faraday_text_field::Msg::Key(Key::Char('!'))),
            cx,
        );
        deliver(&mut flow, cx, &mut asked, made);
        assert!(flow.signature().is_none());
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
            let _ = flow.own(SignOwn::Field(faraday_text_field::Msg::Key(Key::Char(c))), cx);
        }
        assert_eq!(flow.message().secret().as_str(), "bacon");
        let mut asked = seen(flow.own(SignOwn::Sign, cx));
        let (change, _) = changed(asked.changes.remove(0));
        let faraday_kernel::shared::AnyChange::Session(session::Change::SignMessage(sign)) =
            change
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
