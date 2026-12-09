//! A page's Scan in Faraday Demo, run by drawn presses with the fixture's camera: the scan sheet
//! comes up with Paste, the camera comes on, and what it reads reaches the page through the one
//! holder (`docs/spec/06-roots.md` §6.2, the camera's holder).

use faraday_fixture_adapters::Scripted;
use faraday_present::Pressed as _;
use faraday_present::SearchPress as S;
use faraday_strings::EN;

use super::Run;
use crate::Press;

/// A PSBT of an unsigned payment, as its base64 text (`tools/vectors/psbt/`).
const PSBT: &str = include_str!("../../../../../tools/vectors/psbt/bump-core-original.psbt");

/// Decode a PSBT, opened through the Demo's search.
fn at_decode(run: &mut Run) {
    let find = |s: S| {
        Press::App(faraday_online::Press::Device(faraday_device::Press::Find(
            s,
        )))
    };
    run.touch(&find(S::Focus));
    for c in "decode".chars() {
        run.fixtures
            .input(&[Scripted::Key(faraday_port::event::Key::Char(c))]);
        run.settle();
    }
    run.touch_where(&|p| {
        matches!(p, Press::App(faraday_online::Press::Device(dp))
            if matches!(faraday_device::Msg::from(dp.clone()),
                faraday_device::Msg::Find(S::Tool(faraday_kernel::Tool::Decode))))
    });
}

/// Whether the press is the scan sheet's control of this kind (`Cancel`, `Paste`).
fn scan_kind(p: &Press, kind: &str) -> bool {
    p.kind().strip_prefix("faraday-scan.") == Some(kind)
}

/// Invariant: In the Demo, Decode's Scan brings the scan sheet up with Paste and Cancel and turns the camera on, a PSBT the camera reads reaches Decode, and the sheet goes with the camera off.
/// Regression: The Demo dropped the camera's hold and its facts, so a page's Scan opened nothing and nothing the camera read reached the page.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn a_pages_scan_opens_the_sheet_with_paste_and_the_camera_reads_into_the_page() {
    let mut run = Run::start();
    run.fixtures.camera(&["Camera"]);
    at_decode(&mut run);
    let scan = Press::App(faraday_online::Press::Device(
        faraday_device::Press::Signing(faraday_signing_area::Press::Decode(
            faraday_present::FlowPress::Own(faraday_decode::DecodePress::Scan),
        )),
    ));
    run.touch_where(&|p| *p == scan);
    assert!(
        run.on_screen_where(|p| scan_kind(p, "Paste")),
        "Paste is drawn"
    );
    assert!(
        run.on_screen_where(|p| scan_kind(p, "Cancel")),
        "Cancel is drawn"
    );
    assert!(run.fixtures.camera_running(), "the camera is on");
    run.fixtures.camera_code(PSBT.trim().as_bytes());
    run.settle();
    run.runtime.record_ink(true);
    for _ in 0..5 {
        run.fixtures.advance(100);
        run.settle();
    }
    assert!(
        !run.on_screen_where(|p| scan_kind(p, "Cancel")),
        "the sheet went"
    );
    assert!(!run.fixtures.camera_running(), "the camera is off");
    let texts = faraday_app_test::ink_texts(run.runtime.seen().ink);
    assert!(
        texts.iter().any(|t| t.contains(EN.decode_transaction)),
        "Decode took the PSBT apart: {texts:?}"
    );
}
