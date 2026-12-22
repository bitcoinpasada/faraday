//! Each scan loads only what the place that asked for it takes (`docs/SCANNING.md` §1, §4.1): a
//! tool's Scan pressed as the product draws it, the scanner titled for that place, and what the
//! camera reads taken by the asker or named on the scanner. The camera is not routed on the
//! device yet, so its read is sent as the scan feature's `Msg::Answered` and `Msg::Code`, as in
//! `backup_copy_scan`.

use faraday_app_test::TestView;
use faraday_convert::{Press as C, Target};
use faraday_kernel::{Carried, Ctx, Feature};
use faraday_port::AskId;
use faraday_port::bytes::Bytes;
use faraday_present::FlowPress;
use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::backup_copy_scan::{BACON_COMPACT, ZEBRA_COMPACT, drawn, hex, send, view};
use crate::{App, AppPress, DeviceApp, Msg, Page, Press};

/// "bacon" twenty-four times, the first test seed, as words: a secret no tool's field takes.
const BACON: &str = "bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon \
                     bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon";

/// A watch-only descriptor of one key, without its checksum: what Descriptor checksum is for.
const DESCRIPTOR: &str = "wpkh([d34db33f/84h/0h/0h]xpub6DJ2dNUysrn5Vt36jH2KLBT2i1auw1tTSSomg8PhqNiUtx8QX2SvC9nrHu81fT41fvDUnhMjEzQgXnQjKEu3oaqMSzhSrHMxyyoEAmUHQbY/0/*)";

/// Presses the first press the screen draws that `is` picks.
fn press_where(state: &mut DeviceApp, cx: &Ctx<'_>, is: impl Fn(&Press) -> bool) {
    let (texts, hits) = drawn(state, cx);
    let kinds: Vec<&str> = hits.iter().map(|h| h.kind()).collect();
    let Some(Press::App(p)) = hits.into_iter().find(|h| is(h)) else {
        panic!("the screen draws the press: {texts:?} {kinds:?}")
    };
    send(state, Msg::from(p), cx);
}

/// The camera reads `code` in the stream the scan named.
fn reads(state: &mut DeviceApp, cx: &Ctx<'_>, code: &[u8]) {
    let scan = |m| Msg::Device(faraday_device::Msg::Scan(m));
    let stream = AskId {
        generation: 1,
        n: 1,
    };
    for answer in super::backup_copy_scan::camera_starts(stream) {
        send(state, scan(answer), cx);
    }
    let code = Bytes::new(code.to_vec());
    send(state, scan(faraday_scan::Msg::Code { stream, code }), cx);
}

/// Whether `line` is drawn, whole or wrapped over the lines that follow one another.
fn shows(state: &DeviceApp, cx: &Ctx<'_>, line: &str) -> bool {
    drawn(state, cx).0.join(" ").contains(line)
}

/// The app started on `view`, a tool of the Tools catalog opened by its tile, reached by the
/// navigation's Tools or Home's Tools place.
fn at_tool(cx: &Ctx<'_>, tool: faraday_kernel::Tool) -> DeviceApp {
    let mut state = <App as Feature>::start(&mut Carried::empty(), cx).0;
    let open = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Tools(
        faraday_tools_area::Page::Catalog,
    ))));
    let place = Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Tools),
    )));
    press_where(&mut state, cx, |p| *p == open || *p == place);
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(tool),
    )));
    press_where(&mut state, cx, |p| *p == tile);
    state
}

fn convert(is: impl Fn(&C) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Keys(
            faraday_keys_area::Press::Convert(FlowPress::Own(c)),
        ))) if is(c))
    }
}

/// Invariant: Convert a seed's Check my copy on a CompactSeedQR opens the scanner titled Scan your copy; the camera reading another seed's CompactSeedQR says the copy differs, and reading the key's own (its entropy, no text) says it matches.
/// Regression: Convert asked a key scan, which turns a CompactSeedQR's bytes into lossy text, so a correct copy never matched.
/// Owner: app
#[test]
fn converts_check_my_copy_matches_a_compact_seedqr_read_by_the_camera() {
    let view = view().with_selftest_passed();
    let cx = view.ctx();
    let mut state = at_tool(&cx, faraday_kernel::Tool::Convert);
    // With one key loaded, Convert opens on it, at To.
    if drawn(&state, &cx)
        .1
        .iter()
        .any(convert(|c| matches!(c, C::Key(_))))
    {
        press_where(&mut state, &cx, convert(|c| matches!(c, C::Key(_))));
    }
    let to = C::To(Target::CompactSeedQr.place());
    press_where(&mut state, &cx, convert(|c| *c == to));
    for (code, line) in [
        (ZEBRA_COMPACT, EN.read_another_seed),
        (BACON_COMPACT, EN.convert_copy_matches),
    ] {
        press_where(&mut state, &cx, convert(|c| *c == C::Check));
        assert!(
            shows(&state, &cx, EN.scan_scan_your_copy),
            "the scanner is titled for a copy"
        );
        reads(&mut state, &cx, &hex(code));
        assert!(
            shows(&state, &cx, line),
            "{code}: {line}: {:?}",
            drawn(&state, &cx).0
        );
    }
}

fn calculators(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Calculators(FlowPress::Own(
                faraday_calculators::Press::Scan
            )),
        )))
    )
}

/// Invariant: Descriptor checksum's Scan opens the scanner titled Scan the text; a seed's words read there are named on the scanner, which stays open, and nothing reaches the field; a descriptor read there goes into the field and the scanner closes.
/// Regression: The tools' scan was a copy check's, titled Scan your copy, and handed a seed it read up to the tool.
/// Owner: app
#[test]
fn a_tools_scan_takes_text_and_names_a_seed() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = at_tool(&cx, faraday_kernel::Tool::Descriptor);
    press_where(&mut state, &cx, calculators);
    assert!(shows(&state, &cx, EN.tools_scan_title), "titled for text");
    reads(&mut state, &cx, BACON.as_bytes());
    let (texts, _) = drawn(&state, &cx);
    assert!(
        texts.join(" ").contains(EN.tools_scan_title),
        "a seed leaves the scanner open: {texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t.contains("bacon")),
        "no word is shown: {texts:?}"
    );
    reads(&mut state, &cx, DESCRIPTOR.as_bytes());
    let (texts, _) = drawn(&state, &cx);
    assert!(
        !texts.join(" ").contains(EN.tools_scan_title),
        "a descriptor closes the scanner: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.ends_with("HQbY/0/*)")),
        "the descriptor is in the field: {texts:?}"
    );
}

/// Check a multisig setup open from the Check page, at its Setup card.
fn at_the_multisig_check(cx: &Ctx<'_>) -> DeviceApp {
    let mut state = <App as Feature>::start(&mut Carried::empty(), cx).0;
    let open = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Checks(
        faraday_checks_area::Page::Check,
    ))));
    let place = Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Check),
    )));
    press_where(&mut state, cx, |p| *p == open || *p == place);
    let row = Press::App(AppPress::Device(faraday_device::Press::Checks(
        faraday_checks_area::Press::Check(faraday_kernel::Tool::MultisigCheck),
    )));
    press_where(&mut state, cx, |p| *p == row);
    state
}

fn setup_scan(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Checks(
            faraday_checks_area::Press::SeedChecks(FlowPress::Own(
                faraday_seed_checks::Press::Ways(faraday_ways_in::Press::Scan)
            )),
        )))
    )
}

/// Invariant: Check a multisig setup's Scan opens the scanner titled Scan the wallet's setup; a seed's words read there are named on the scanner, which stays open, with no way over.
/// Regression: The setup's Scan asked Restore's description scan, titled Scan the descriptor, which also took an account key and split sheets as a setup.
/// Owner: app
#[test]
fn the_multisig_setups_scan_names_a_seed() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = at_the_multisig_check(&cx);
    press_where(&mut state, &cx, setup_scan);
    assert!(
        shows(&state, &cx, EN.mscheck_scan_title),
        "titled for a setup: {:?}",
        drawn(&state, &cx).0
    );
    reads(&mut state, &cx, BACON.as_bytes());
    let (texts, hits) = drawn(&state, &cx);
    assert!(
        texts.join(" ").contains(EN.mscheck_scan_title),
        "a seed leaves the scanner open: {texts:?}"
    );
    assert!(
        !hits.iter().any(|h| matches!(
            h,
            Press::App(AppPress::Device(faraday_device::Press::Scan(
                faraday_scan::Press::Go(_)
            )))
        )),
        "a seed is handed nowhere: {texts:?}"
    );
}
