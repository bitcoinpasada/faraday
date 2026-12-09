//! What Decode a PSBT's Scan does with a code that is no text: a binary PSBT, and a UR or BBQr
//! PSBT the scan assembles to its bytes, opens Decode's review; any other binary code is refused.
//! Decode's Scan is pressed where its page draws it; the camera's answer naming the stream is the
//! scan's own message, and its codes come as the camera's facts the root gives the composite,
//! which sends them to the scan as the camera's holder.

use faraday_app_test::{TestView, seen};
use faraday_decode::DecodePress;
use faraday_kernel::{Carried, Ctx, Feature};
use faraday_port::AskId;
use faraday_port::bytes::Bytes;

use super::sweep_scan::binary_psbt;
use super::{decode_hits, decode_press};
use crate::{Device, Msg, Out, State};

/// Runs a message and every message it queues, and says whether a note was posted.
fn noted(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> bool {
    let mut notes = false;
    let mut waiting = vec![msg];
    while let Some(msg) = waiting.pop() {
        let fx = seen(Device::update(state, msg, cx));
        notes |= !fx.notes.is_empty();
        waiting.extend(fx.thens);
    }
    notes
}

/// Decode's Scan pressed where its page draws it, the camera's stream named and `codes` read in
/// it, in order: whether a note was posted.
fn scanned_on_decode(view: &TestView, state: &mut State, codes: &[Vec<u8>]) -> bool {
    let cx = view.ctx();
    assert!(
        decode_hits(view, state).contains(&DecodePress::Scan),
        "drawn"
    );
    let mut outs = Vec::new();
    let mut waiting = vec![decode_press(DecodePress::Scan)];
    while let Some(msg) = waiting.pop() {
        let fx = seen(Device::update(state, msg, &cx));
        outs.extend(fx.outs);
        waiting.extend(fx.thens);
    }
    assert!(outs.iter().any(|o| matches!(o, Out::Camera(true))));
    let stream = AskId {
        generation: 1,
        n: 1,
    };
    let mut notes = noted(state, Msg::Scan(faraday_scan::Msg::Streaming(stream)), &cx);
    for code in codes {
        let code = Bytes::new(code.clone());
        let fact = faraday_port::event::CameraFact::Code {
            stream,
            bytes: code,
        };
        notes |= noted(state, Msg::CameraFact(fact), &cx);
    }
    notes
}

/// Whether Decode's review is shown: only the review draws Another.
fn reviewed(view: &TestView, state: &State) -> bool {
    decode_hits(view, state).contains(&DecodePress::Another)
}

/// The PSBT as the two parts of an animated `ur:crypto-psbt`, as text.
fn ur_parts(psbt: &[u8]) -> Vec<Vec<u8>> {
    // The CBOR around the bytes adds a few, so a fragment of a little over half makes two.
    let mut encoder = faraday_codec::ur::Encoder::psbt(psbt, (psbt.len() + 8).div_ceil(2))
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(encoder.fragment_count(), 2);
    (0..2)
        .map(|_| encoder.next_part().as_str().as_bytes().to_vec())
        .collect()
}

/// The PSBT as two BBQr `P` parts, as text.
fn bbqr_parts(psbt: &[u8]) -> Vec<Vec<u8>> {
    let part = psbt.len().div_ceil(2).div_ceil(5) * 5;
    let parts = faraday_qr::bbqr::encode('P', psbt, part).unwrap_or_default();
    assert_eq!(parts.len(), 2);
    parts
        .iter()
        .map(|p| p.as_str().as_bytes().to_vec())
        .collect()
}

/// Invariant: A PSBT scanned on Decode's Scan as a binary code, as a two-part `ur:crypto-psbt` or as a two-part BBQr `P` opens Decode's review of it.
/// Regression: The device gave a binary code only to the Sweep sheet's scan and dropped it for Decode's, so a PSBT a wallet shows as a binary, UR or BBQr code closed the scan and opened nothing.
/// Owner: app
#[test]
fn a_binary_ur_or_bbqr_psbt_on_decodes_scan_opens_its_review() {
    let view = TestView::device().with_selftest_passed();
    let psbt = binary_psbt();
    for codes in [vec![psbt.clone()], ur_parts(&psbt), bbqr_parts(&psbt)] {
        let mut state = Device::start(&mut Carried::empty(), &view.ctx()).0;
        assert!(!reviewed(&view, &state));
        let _ = scanned_on_decode(&view, &mut state, &codes);
        assert!(reviewed(&view, &state), "the review opens");
    }
}

/// Invariant: A binary code that is no PSBT, a broken one that begins as a PSBT among them, scanned on Decode's Scan is refused on the scan's read card: Decode's review does not open and the scan stays.
/// Regression: A scan for a PSBT ended on any binary code, so a code that is no PSBT, or only begins as one, closed the camera with nothing opened and nothing said.
/// Owner: app
#[test]
fn a_binary_code_that_is_no_psbt_on_decodes_scan_is_refused() {
    let view = TestView::device().with_selftest_passed();
    let mut broken = binary_psbt();
    broken.truncate(12);
    for not_a_psbt in [vec![0xff, 0xfe, 0x00, 0x01, 0x80], broken] {
        let mut state = Device::start(&mut Carried::empty(), &view.ctx()).0;
        let _ = scanned_on_decode(&view, &mut state, &[not_a_psbt]);
        assert!(
            state.scan.read().card().is_some(),
            "refused on the read card"
        );
        assert!(!reviewed(&view, &state), "nothing opens");
    }
}
