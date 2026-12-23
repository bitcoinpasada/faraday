//! The signed message's file held back for its key's backup and carried over a lock, the scanned
//! message as a secret text, a change address signed at the key's full path, and the file and
//! sample ways into Check a signed message.

use faraday_app_test::{changed, seen};
use faraday_kernel::session::{self as kernel_session, FileKind, FileView, MessageAt};
use faraday_kernel::shared::{Changed, Done as Reply, HeldFiles};
use faraday_kernel::{AnyChange, Carried, CarryValue, Ctx, FileId, FlowMsg, KeyId, StepFlow};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_text::secret::SecretText;

use crate::sign::{SignedFile, SignedFiles};
use crate::tests::{NESTED, OF_SPENDING, SPENDING, Session, session, wallet, with_cx};
use crate::tests_sign::{asked_to_sign, at_the_signature, placed};
use crate::{
    CheckFlow, CheckOwn, CheckRefusal, CheckStep, Outcome, SignFlow, SignOwn, SignRefusal,
};
use crate::{Source, Verdict};

/// The name the Outbox gives Spending's receive 0 signed message.
const FILE: &str = "message-s2e3h5.txt";

fn outbox_file(name: &str) -> FileView {
    FileView {
        id: FileId::minted(0),
        name: Text::of(name),
        kind: FileKind::Message,
        secret: false,
    }
}

/// The test session with the signed message's file in the Outbox, its key waiting for its backup
/// where `waits`.
fn with_file(waits: bool) -> Session {
    let mut s = session(&[OF_SPENDING], waits);
    s.outbox.push(outbox_file(FILE));
    s
}

/// A key loaded or gone: the notice every signed file's hold follows.
fn keys_changed(flow: &mut SignFlow, cx: &Ctx<'_>) {
    let change = Changed::Session(kernel_session::Changed::KeyCame(KeyId::minted(0)));
    let _ = flow.notice(&faraday_kernel::Notice::Shared(&change), cx);
}

fn held(flow: &SignFlow) -> HeldFiles {
    let mut into = HeldFiles::none();
    flow.held_in(&mut into);
    into
}

/// A flow whose signed message stands in the Outbox as `FILE`, signed while its key was loaded
/// and not waiting.
fn signed_file(s: &Session) -> SignFlow {
    with_cx(s, |cx| {
        let (mut flow, mut put) = at_the_signature(cx);
        placed(&mut flow, cx, &mut put, FILE);
        flow
    })
}

/// Invariant: A signed message's file is held back from the stick once its key is seen waiting for its backup: the file is in the flow's held files, and the take-away's Write and Show as QR are refused with the backup's reason; the hold stands while the key is not loaded, and goes once the key is seen loaded and not waiting.
/// Regression: A signed message whose key has no backup yet is written to a stick or shown as a code, or a file stays held after its key's backup is done.
/// Owner: app
#[test]
fn a_signed_file_is_held_while_its_key_waits_for_its_backup() {
    let mut flow = signed_file(&with_file(false));
    assert!(!flow.file_held());
    assert!(!held(&flow).holds(FILE));
    with_cx(&with_file(true), |cx| {
        keys_changed(&mut flow, cx);
        assert!(flow.file_held());
        assert!(held(&flow).holds(FILE));
        for press in [SignOwn::Write, SignOwn::Qr] {
            assert_eq!(
                flow.refuses(&press, &cx.view),
                Some(SignRefusal::WaitsBackup)
            );
        }
    });
    let mut gone = session(&[], false);
    gone.outbox.push(outbox_file(FILE));
    with_cx(&gone, |cx| {
        keys_changed(&mut flow, cx);
        assert!(
            flow.file_held(),
            "a key not loaded does not say its backup is done"
        );
    });
    with_cx(&with_file(false), |cx| {
        keys_changed(&mut flow, cx);
        assert!(!flow.file_held());
        assert!(!held(&flow).holds(FILE));
        assert_eq!(flow.refuses(&SignOwn::Write, &cx.view), None);
    });
}

/// Invariant: The wallet a message was signed with leaving the session takes the signature with it, its code and its Write, and asks for the address again with the message kept; another wallet leaving changes nothing. The file made keeps its signer: it is held back once that key waits.
/// Regression: The signature of a removed wallet stayed on show, with no wallet left to find its key by, so it was still offered as a code once the key waited for its backup (main 0cd3b1eb5, 00fdb9dd2).
/// Owner: app
#[test]
fn a_removed_wallet_takes_its_signature_and_its_file_keeps_its_signer() {
    let mut flow = signed_file(&with_file(false));
    let gone = |flow: &mut SignFlow, n: u32, s: &Session| {
        with_cx(s, |cx| {
            let change = Changed::Session(kernel_session::Changed::WalletGone(wallet(n)));
            let _ = flow.notice(&faraday_kernel::Notice::Shared(&change), cx);
        });
    };
    gone(&mut flow, NESTED, &with_file(false));
    assert!(flow.signature().is_some());

    let mut without = with_file(false);
    without.wallets.retain(|w| w.id != wallet(SPENDING));
    gone(&mut flow, SPENDING, &without);
    assert!(flow.signature().is_none());
    assert_eq!(flow.at(), crate::SignStep::Address);
    assert!(!flow.message().is_empty());
    with_cx(&without, |cx| {
        assert_eq!(
            flow.refuses(&SignOwn::Sign, &cx.view),
            Some(SignRefusal::NoneChosen)
        );
        assert!(seen(flow.own(SignOwn::Qr, cx)).outs.is_empty(), "no code");
    });

    with_cx(&with_file(true), |cx| keys_changed(&mut flow, cx));
    assert!(held(&flow).holds(FILE), "the file is held by its signer");
}

/// Invariant: A signed message's file that reaches the Outbox after its wallet left is still noted with the key that signed it, so it is held once that key is seen waiting; the signature stays gone.
/// Regression: The put's answer came to a signature no longer live and was dropped, so the file stood in the Outbox with no signer and went to a stick while its key waited for its backup (main 00fdb9dd2).
/// Owner: app
#[test]
fn a_file_placed_after_its_wallet_left_keeps_its_signer() {
    let (mut flow, mut put) = with_cx(&session(&[OF_SPENDING], false), at_the_signature);
    let mut without = with_file(false);
    without.wallets.retain(|w| w.id != wallet(SPENDING));
    with_cx(&without, |cx| {
        let gone = Changed::Session(kernel_session::Changed::WalletGone(wallet(SPENDING)));
        let _ = flow.notice(&faraday_kernel::Notice::Shared(&gone), cx);
        placed(&mut flow, cx, &mut put, FILE);
    });
    assert!(flow.signature().is_none());
    with_cx(&with_file(true), |cx| keys_changed(&mut flow, cx));
    assert!(held(&flow).holds(FILE));
}

/// Invariant: A signature that comes once its wallet has left the session, the flow not yet told, is put in the Outbox under the key it was asked of, so the file is held once that key is seen waiting.
/// Regression: The signer was read when the signature came, no wallet named it, and the file was noted under no key and held for none.
/// Owner: app
#[test]
fn a_signature_that_comes_after_its_wallet_left_keeps_its_signer() {
    let (mut flow, signed) = with_cx(&session(&[OF_SPENDING], false), asked_to_sign);
    let mut without = with_file(false);
    without.wallets.retain(|w| w.id != wallet(SPENDING));
    with_cx(&without, |cx| {
        let mut put = seen(flow.own(signed, cx));
        placed(&mut flow, cx, &mut put, FILE);
    });
    with_cx(&with_file(true), |cx| keys_changed(&mut flow, cx));
    assert!(held(&flow).holds(FILE));
}

/// Invariant: A signed file no longer in the Outbox is forgotten, and a flow begun anew keeps the signed files noted.
/// Regression: A file written and let go is still held under its name, so a later file of that name is held back; or Another drops a hold.
/// Owner: app
#[test]
fn a_signed_file_outlives_the_flow_and_not_the_outbox() {
    let mut flow = signed_file(&with_file(false));
    with_cx(&with_file(true), |cx| {
        keys_changed(&mut flow, cx);
        let _ = flow.own(SignOwn::Another, cx);
        assert!(held(&flow).holds(FILE));
    });
    with_cx(&session(&[OF_SPENDING], true), |cx| {
        keys_changed(&mut flow, cx);
        assert!(!held(&flow).holds(FILE));
    });
}

/// Invariant: A lock carries the signed files and their holds under "messages.signed-files", and the next build's flow holds the same files back; the entry reads back as written.
/// Regression: A lock releases a file held for its key's backup, so it is written to a stick after an unlock.
/// Owner: app
#[test]
fn a_lock_carries_the_signed_files_and_their_holds() {
    let mut flow = signed_file(&with_file(false));
    with_cx(&with_file(true), |cx| keys_changed(&mut flow, cx));
    let mut carried = Carried::empty();
    StepFlow::carry(&mut flow, &mut carried);
    let next = with_cx(&session(&[], false), |cx| {
        <SignFlow as StepFlow>::start(&mut carried, cx).0
    });
    assert!(held(&next).holds(FILE));
    let entry = SignedFiles(vec![SignedFile::noted(FILE, [1, 2, 3, 4], true)]);
    let written = entry.encode();
    let written = written.expose();
    assert_eq!(SignedFiles::decode(written), Some(entry));
    for cut in 0..written.len() {
        assert_eq!(SignedFiles::decode(&written[..cut]), None, "cut at {cut}");
    }
}

/// Spending's change address 3, at its key's full path, as Check an address hands it.
fn change_at(s: &Session, cx: &Ctx<'_>) -> MessageAt {
    let policy = &s.wallets[SPENDING as usize].policy;
    let address = policy
        .address_at(cx.compute, s.keys.network(), true, 3)
        .map(|a| a.to_string())
        .unwrap_or_default();
    let key = policy.keys().first();
    let child = |n| faraday_psbt::bitcoin::bip32::ChildNumber::from_normal_idx(n).ok();
    let path = key
        .and_then(|k| k.path())
        .zip(child(1).zip(child(3)))
        .map(|(o, (c, i))| o.child(c).child(i))
        .unwrap_or_default();
    MessageAt::Key {
        fingerprint: key
            .and_then(|k| k.fingerprint())
            .unwrap_or(faraday_bip::keys::Fingerprint([0; 4])),
        path,
        script: policy.script_type(),
        address: Text::of(&address),
    }
}

/// Invariant: Begun at an address a check found at a key's full path, Sign a message opens on the message with that address and its path, asks the session to sign at that same key, path and address, and choosing a wallet leaves it for the wallet's receive address.
/// Regression: A change address is signed as a receive address, at another path, or for another address than the one found; or it stays after a wallet is chosen.
/// Owner: app
#[test]
fn an_address_found_at_a_keys_path_is_signed_there() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let at = change_at(&s, cx);
        let MessageAt::Key { address, .. } = &at else {
            panic!("a change address is at the key's path")
        };
        let address = address.duplicate();
        let mut flow = SignFlow::new();
        assert_eq!(flow.refuses(&SignOwn::At(at.clone()), &cx.view), None);
        let _ = flow.own(SignOwn::At(at.clone()), cx);
        assert_eq!(flow.at(), crate::SignStep::Text);
        assert_eq!(flow.address(), &address);
        assert!(
            flow.key_path()
                .is_some_and(|p| p.as_str().ends_with("/1/3"))
        );
        let _ = flow.own(SignOwn::Scanned(SecretText::of("Hello World")), cx);
        assert_eq!(flow.refuses(&SignOwn::Sign, &cx.view), None);
        let mut asked = seen(flow.own(SignOwn::Sign, cx));
        let (change, _) = changed(asked.changes.remove(0));
        let AnyChange::Session(kernel_session::Change::SignMessage(ask)) = change else {
            panic!("the session owner is asked to sign")
        };
        assert!(ask.at == at, "signed at the key, path and address found");
        let _ = flow.own(SignOwn::Wallet(wallet(SPENDING)), cx);
        assert!(flow.key_path().is_none());
        assert_ne!(flow.address(), &address);
    });
    with_cx(&session(&[OF_SPENDING], true), |cx| {
        let at = change_at(&s, cx);
        assert_eq!(
            SignFlow::new().refuses(&SignOwn::At(at), &cx.view),
            Some(SignRefusal::WaitsBackup)
        );
    });
}

/// The test session with a signed message's file of the Inbox under `name`.
fn with_inbox(name: &str) -> Session {
    let mut s = session(&[OF_SPENDING], false);
    s.inbox.push(FileView {
        id: FileId::minted(7),
        name: Text::of(name),
        kind: FileKind::Message,
        secret: false,
    });
    s
}

/// Presses the Inbox file and answers its read with `bytes`.
fn read_file(flow: &mut CheckFlow, cx: &Ctx<'_>, bytes: Vec<u8>) {
    let mut asked = seen(flow.own(CheckOwn::File(FileId::minted(7)), cx));
    assert!(flow.reading());
    let (_, reply) = changed(asked.changes.remove(0));
    let (msg, _) = reply(Reply::Session(kernel_session::Done::ReadFile(Ok(
        Bytes::new(bytes),
    ))));
    let FlowMsg::Own(own) = msg else {
        panic!("the read's answer is the flow's own message")
    };
    let _ = flow.own(own, cx);
}

/// The sample signed message: Spending's receive 0 signing "Faraday sample message".
fn sample_text() -> &'static str {
    faraday_samples::SAMPLES.inputs.signed_message
}

/// Invariant: After Another the flow is rebuilt, and the read asked before it stays refused even when the same file is pressed again: the late answer shows nothing and the new read's answer lands.
/// Regression: Another rebuilt the flow with its read count back at one, so the first press's late answer took the second press's ticket and put a result on a screen the person had left.
/// Owner: app
#[test]
fn a_read_asked_before_another_is_refused_beside_the_same_file_pressed_again() {
    let s = with_inbox("note.txt");
    with_cx(&s, |cx| {
        let mut flow = CheckFlow::new();
        let mut first = seen(flow.own(CheckOwn::File(FileId::minted(7)), cx));
        let _ = flow.own(CheckOwn::Another, cx);
        let mut second = seen(flow.own(CheckOwn::File(FileId::minted(7)), cx));
        let bytes = || Bytes::new(sample_text().as_bytes().to_vec());
        let (_, first_reply) = changed(first.changes.remove(0));
        let (_, second_reply) = changed(second.changes.remove(0));
        let (late, _) = first_reply(Reply::Session(kernel_session::Done::ReadFile(Ok(bytes()))));
        let (fresh, _) = second_reply(Reply::Session(kernel_session::Done::ReadFile(Ok(bytes()))));
        let (FlowMsg::Own(late), FlowMsg::Own(fresh)) = (late, fresh) else {
            panic!("the read's answer is the flow's own message")
        };
        let _ = flow.own(late, cx);
        assert!(flow.shown().is_none());
        assert!(flow.reading());
        let _ = flow.own(fresh, cx);
        assert_eq!(flow.at(), CheckStep::Result);
        assert!(flow.shown().is_some());
    });
}

/// Invariant: A signed message's file of the Inbox is read when pressed and checked under its name; a file that is not text, or that left the Inbox, is said on the pick and nothing is checked.
/// Regression: A file's message is checked under another name, or a binary file is checked as text.
/// Owner: app
#[test]
fn an_inbox_file_is_read_and_checked_under_its_name() {
    let s = with_inbox("note.txt");
    with_cx(&s, |cx| {
        let mut flow = CheckFlow::new();
        read_file(&mut flow, cx, sample_text().as_bytes().to_vec());
        assert_eq!(flow.at(), CheckStep::Result);
        let Some((Source::Named(name), Outcome::Checked(report))) = flow.shown() else {
            panic!("the file's message is checked under its name")
        };
        assert_eq!(name.as_str(), "note.txt");
        assert!(matches!(report.verdict, Verdict::Valid(_)));
        let mut flow = CheckFlow::new();
        read_file(&mut flow, cx, vec![0xff, 0xfe, 0x00]);
        assert_eq!(flow.at(), CheckStep::Pick);
        assert_eq!(flow.problem(), Some(CheckRefusal::NotText));
    });
    let none = session(&[OF_SPENDING], false);
    with_cx(&none, |cx| {
        let flow = CheckFlow::new();
        assert_eq!(
            flow.refuses(&CheckOwn::File(FileId::minted(7)), &cx.view),
            Some(CheckRefusal::FileGone)
        );
    });
}
