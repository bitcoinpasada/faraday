//! A signature's code: **Show as QR** on the signing page shows a signature the Outbox took on
//! the app's code sheet (`docs/QR.md` §4).

use faraday_app_test::seen;
use faraday_kernel::shared::{AnyChange, Done, session};
use faraday_kernel::{AtLock, route};
use faraday_port::Text;
use faraday_strings::EN;

use super::{DAY, THEN, cx_at, hold_signing, read_all, signing};
use crate::{Gpg, Out, Press};

/// Invariant: Show as QR for a signature the Outbox took asks the app's code sheet for its armoured text, with its picture's name and what it signs; none before the Outbox takes it, for a place no signature holds, or after a lock.
/// Regression: nothing made a code of a signature, though a GPG signature is shown as one code (`docs/QR.md` §4).
/// Owner: app
#[test]
fn a_signature_written_goes_to_the_code_sheet_as_its_armoured_text() {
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
    let shown = |state: &mut crate::State, k: u32| {
        let mut fx = route::<Gpg>(state, Press::SignatureCode(k).into(), &cx);
        let out = fx.outs.pop();
        drop(seen(fx));
        out
    };
    let Some(Out::PublicCode(code)) = shown(&mut state, 0) else {
        panic!("the app's code sheet is asked")
    };
    assert_eq!(code.text.as_str().as_bytes(), armored);
    assert_eq!(code.name.as_str(), "a.txt.asc.png");
    let signs = Text::fill(EN.gpg_signs, &[&Text::of("a.txt")]);
    assert_eq!(code.lines.first(), Some(&signs));
    // A place no signature holds shows none, nor does any after a lock.
    assert!(shown(&mut state, 3).is_none());
    state.at_lock();
    assert!(shown(&mut state, 0).is_none());
}
