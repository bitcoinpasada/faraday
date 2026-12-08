//! Convert's Check my copy on a CompactSeedQR: the code the camera reads, which is no text, goes
//! from the device through the keys area to Convert, the area that asked, and to no other. The
//! scan sheet is not drawn yet (nothing holds the camera), so the code is sent as the device's
//! own message for it.

use faraday_app_test::TestView;
use faraday_convert::{Press as C, Target};
use faraday_kernel::{Carried, Ctx, Feature};
use faraday_port::bytes::Bytes;
use faraday_present::FlowPress;
use faraday_testkit::TestSeed;

use super::{keys, settle};
use crate::{Device, Msg, Out, State};

const ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn convert(p: C) -> Msg {
    Msg::Press(crate::Press::Keys(faraday_keys_area::Press::Convert(
        FlowPress::Own(p),
    )))
}

fn found(state: &State) -> Option<bool> {
    state.keys().convert().inner().found()
}

/// Convert open on the key, its CompactSeedQR made, and Check my copy pressed: the camera asked.
fn checking(view: &TestView, cx: &Ctx<'_>) -> State {
    let mut state = Device::start(&mut Carried::empty(), cx).0;
    let fp = view
        .ctx()
        .view
        .session
        .keys()
        .all()
        .next()
        .map(|k| k.fingerprint)
        .expect("a key");
    let _ = settle(
        &mut state,
        keys(faraday_keys_area::Msg::OpenConvert(fp)),
        cx,
    );
    let _ = settle(
        &mut state,
        convert(C::To(Target::CompactSeedQr.place())),
        cx,
    );
    let outs = settle(&mut state, convert(C::Check), cx);
    assert!(
        outs.iter().any(|o| matches!(o, Out::Camera(true))),
        "Check my copy asks the camera"
    );
    state
}

/// Invariant: A CompactSeedQR scanned for Convert's Check my copy, a code that is no text, reaches Convert, which says whether it is the code made; one that comes with no scan asked reaches nothing.
/// Regression: The device sent a binary code only to the wallets and signing areas, so a CompactSeedQR scanned back to check it was dropped and Check my copy never answered.
/// Owner: app
#[test]
fn a_compact_seedqr_scanned_for_check_my_copy_reaches_convert() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_key(TestSeed {
            name: "Test key",
            words: ABOUT,
        });
    let cx = view.ctx();
    // ABOUT's entropy is sixteen zero bytes: its CompactSeedQR's payload.
    let mut state = checking(&view, &cx);
    assert_eq!(found(&state), None);
    let _ = settle(&mut state, Msg::ScannedCode(Bytes::new(vec![0; 16])), &cx);
    assert_eq!(found(&state), Some(true));
    let mut state = checking(&view, &cx);
    let _ = settle(&mut state, Msg::ScannedCode(Bytes::new(vec![1; 16])), &cx);
    assert_eq!(found(&state), Some(false));
    // The ask is answered once: a later code is nobody's.
    let _ = settle(&mut state, Msg::ScannedCode(Bytes::new(vec![0; 16])), &cx);
    assert_eq!(found(&state), Some(false));
}
