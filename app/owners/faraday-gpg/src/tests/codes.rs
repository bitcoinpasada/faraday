//! A signature's code: **Show as QR** on the signing page shows a signature the Outbox took as one
//! code of its armoured text (`docs/QR.md` §4).

use faraday_app_test::{seen, test_compute};
use faraday_codec::qr::{Ecc, Payload, encode};
use faraday_kernel::shared::{AnyChange, Done, session};
use faraday_kernel::{AtLock, route};
use faraday_organisms::content::Block;
use faraday_present::Present;

use super::{DAY, THEN, cx_at, hold_signing, read_all, signing};
use crate::{Gpg, Press, State};

/// Whether the page draws a code.
fn draws_a_code(h: &super::Held, state: &State) -> bool {
    h.view.showing(|view, show| {
        <Gpg as Present>::present(state, view, show)
            .0
            .0
            .iter()
            .any(|b| matches!(b, Block::Code(_)))
    })
}

/// Invariant: a signature the Outbox took is offered as one code whose modules are those of its armoured bytes, shown and put away by Show as QR, none for a place no signature holds, and gone with the page at a lock.
/// Regression: nothing made a code of a signature, though a GPG signature is shown as one code (`docs/QR.md` §4).
/// Owner: app
#[test]
fn a_signature_written_shows_as_one_code_of_its_armoured_text() {
    let ticked: &[u8] = b"hello\n";
    let (h, mut state) = signing(&["a.txt"], &[]);
    let fx = hold_signing(&mut state, &h, &[ticked]);
    let cx = cx_at(&h, Some(THEN + DAY));
    let mut fx = read_all(&mut state, &h, fx, &[ticked]);
    let (any, reply) =
        faraday_app_test::changed(fx.changes.pop().expect("the signature is offered"));
    let AnyChange::Session(session::Change::PutOutbox(put)) = any else {
        panic!("a file for the Outbox")
    };
    let armored = put.bytes.expose().to_vec();
    assert!(
        state.sign.as_ref().is_some_and(|p| p.written.is_empty()),
        "nothing is offered as a code before the Outbox takes it"
    );
    let msg = reply(Done::Session(session::Done::PutOutbox(Ok(
        faraday_kernel::FileId::minted(500),
    ))))
    .0;
    drop(seen(route::<Gpg>(&mut state, msg, &cx)));
    assert!(!draws_a_code(&h, &state));
    drop(route::<Gpg>(
        &mut state,
        Press::SignatureCode(0).into(),
        &cx,
    ));
    let want = encode(test_compute(), Payload::Bytes(&armored), Ecc::Low)
        .expect("a signature fits one code");
    {
        let page = state.sign.as_ref().expect("the signing page");
        let (at, code) = page.code.as_ref().expect("the code is shown");
        assert_eq!(*at, 0);
        assert_eq!(code.size(), want.size());
        assert!(
            (0..want.size())
                .all(|y| (0..want.size()).all(|x| code.module(x, y) == want.module(x, y))),
            "the code is the signature's armoured bytes"
        );
    }
    assert!(draws_a_code(&h, &state));
    // A second press puts it away; a place no signature holds shows none.
    drop(route::<Gpg>(
        &mut state,
        Press::SignatureCode(0).into(),
        &cx,
    ));
    assert!(state.sign.as_ref().is_some_and(|p| p.code.is_none()));
    drop(route::<Gpg>(
        &mut state,
        Press::SignatureCode(3).into(),
        &cx,
    ));
    assert!(state.sign.as_ref().is_some_and(|p| p.code.is_none()));
    // Shown again, then a lock: the page and its code go.
    drop(route::<Gpg>(
        &mut state,
        Press::SignatureCode(0).into(),
        &cx,
    ));
    assert!(draws_a_code(&h, &state));
    state.at_lock();
    assert!(state.sign.is_none());
    assert!(!draws_a_code(&h, &state));
}
