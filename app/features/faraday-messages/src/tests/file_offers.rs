//! Files' **Sign this message** on a text file of the Inbox: Sign a message begins afresh and
//! takes the file's words as the message.

use faraday_app_test::{changed, seen};
use faraday_kernel::session::{self as kernel_session, FileKind, FileView};
use faraday_kernel::shared::Done as Reply;
use faraday_kernel::{Ctx, FileId, FlowMsg, StepFlow};
use faraday_port::Text;
use faraday_port::bytes::Bytes;

use crate::tests::{OF_SPENDING, Session, session, with_cx};
use crate::{SignAnswer, SignFlow, SignOwn, SignRefusal, SignStep};

/// The test session with a text file in the Inbox.
fn with_text(name: &str) -> Session {
    let mut s = session(&[OF_SPENDING], false);
    s.inbox.push(FileView {
        id: FileId::minted(9),
        name: Text::of(name),
        kind: FileKind::Text,
        secret: false,
    });
    s
}

/// Presses Sign this message on the text file and answers its read with `bytes`.
fn read_text(flow: &mut SignFlow, cx: &Ctx<'_>, bytes: Vec<u8>) {
    let mut asked = seen(flow.own(SignOwn::File(FileId::minted(9)), cx));
    assert!(flow.running(), "the flow waits for the read");
    let (_, reply) = changed(asked.changes.remove(0));
    let (msg, _) = reply(Reply::Session(kernel_session::Done::ReadFile(Ok(Bytes::new(
        bytes,
    )))));
    let FlowMsg::Own(own) = msg else {
        panic!("the read's answer is the flow's own message")
    };
    let _ = flow.own(own, cx);
}

/// Invariant: Sign this message on a text file of the Inbox begins Sign a message afresh, reads the file under a ticket of its own and takes its words as the message; a file not text is said on the card, a stale answer is dropped, and a file not in the Inbox as text is refused.
/// Regression: Files' Sign this message did nothing, or signed another file's words, or a late read overwrote a message typed after it.
/// Owner: app
#[test]
fn a_text_files_words_become_the_message_to_sign() {
    let s = with_text("note.txt");
    with_cx(&s, |cx| {
        let mut flow = SignFlow::new();
        read_text(&mut flow, cx, b"Pay Alice on Friday".to_vec());
        assert!(!flow.running());
        assert_eq!(
            flow.answer(SignStep::Text),
            Some(SignAnswer::Written(Text::of("Pay Alice on Friday")))
        );
        let mut flow = SignFlow::new();
        read_text(&mut flow, cx, vec![0xff, 0xfe]);
        assert_eq!(flow.problem(), Some(SignRefusal::NotText));
        assert_eq!(flow.answer(SignStep::Text), None);
        let mut flow = SignFlow::new();
        let mut asked = seen(flow.own(SignOwn::File(FileId::minted(9)), cx));
        let _ = flow.own(SignOwn::Another, cx);
        let (_, reply) = changed(asked.changes.remove(0));
        let bytes = Bytes::new(b"late".to_vec());
        let (msg, _) = reply(Reply::Session(kernel_session::Done::ReadFile(Ok(bytes))));
        let FlowMsg::Own(own) = msg else {
            panic!("the read's answer is the flow's own message")
        };
        let _ = flow.own(own, cx);
        assert_eq!(flow.answer(SignStep::Text), None);
    });
    let none = session(&[OF_SPENDING], false);
    with_cx(&none, |cx| {
        assert_eq!(
            SignFlow::new().refuses(&SignOwn::File(FileId::minted(9)), &cx.view),
            Some(SignRefusal::FileGone)
        );
    });
}
