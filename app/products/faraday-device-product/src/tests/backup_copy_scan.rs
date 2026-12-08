//! Back up's Scan my copy, through the scan, the device composite and the wallets area to the
//! copy item. The camera is not routed on the device yet (`Device::fact` drops its stream and the
//! product drops `Out::Camera`), so the runtime cannot read a code: as in `sweep_left`, the app is
//! driven as the runtime drives it, by its messages, the camera's read sent as the scan feature's
//! `Msg::Streaming` and `Msg::Code`. Every press is one the product's screen draws.

use faraday_app_test::{TestView, hits_of, seen, texts_of};
use faraday_backup::board::{BoardPress, Thing, Zone};
use faraday_bip::keys::Network;
use faraday_kernel::{Carried, Ctx, Feature, FlowMsg, WalletId, route};
use faraday_plan::Item;
use faraday_port::AskId;
use faraday_port::bytes::Bytes;
use faraday_present::FlowPress;
use faraday_present::Pressed as _;

use crate::{App, AppPress, DeviceApp, Msg, Press};

/// "bacon" twenty-four times, the first test seed, as a Compact SeedQR: its 256 bits of entropy,
/// worked out from the BIP-39 word list outside Faraday. No UTF-8.
const BACON_COMPACT: &str = "1142284508a1142284508a1142284508a1142284508a1142284508a114228450";

/// "zebra" twenty-four times, as a Compact SeedQR: another seed's.
const ZEBRA_COMPACT: &str = "ff9ff3fe7fcff9ff3fe7fcff9ff3fe7fcff9ff3fe7fcff9ff3fe7fcff9ff3fe7";

/// The bytes of a hex string.
fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|k| u8::from_str_radix(&s[k..k + 2], 16).expect("hex"))
        .collect()
}

/// The device with a camera listed, the first test seed loaded and the Spending wallet made of
/// it.
fn view() -> TestView {
    let [seed, ..] = faraday_testkit::test_seeds();
    let kit = faraday_testkit::kits()
        .into_iter()
        .find(|k| k.name == "Spending")
        .expect("the kit's wallet");
    TestView::device_on(Network::Testnet)
        .with_key(seed)
        .with_loaded_wallet(kit)
        .with_cameras(vec![faraday_port::camera::CameraInfo {
            id: faraday_port::camera::CameraId(faraday_port::Text::of("cam")),
            name: faraday_port::Text::of("Camera"),
        }])
}

/// Sends `msg` through the app and everything it sends itself, as the runtime does.
fn send(state: &mut DeviceApp, msg: Msg, cx: &Ctx<'_>) {
    let mut waiting = vec![msg];
    while let Some(msg) = waiting.pop() {
        let fx = route::<App>(state, msg, cx);
        waiting.extend(seen(fx).thens);
    }
}

/// The app's screen as drawn: its lines of text and its presses.
fn drawn(state: &DeviceApp, cx: &Ctx<'_>) -> (Vec<String>, Vec<Press>) {
    let (settings, _) = <faraday_settings::Settings as Feature>::start(&mut Carried::empty(), cx);
    faraday_app_test::with_show(|show| {
        let screen = crate::present::screen(state, &settings, None, &cx.view, show)
            .expect("the app presents a screen");
        let size = (1366, 4000);
        let texts = texts_of(size, |ui| faraday_present::draw(&screen, ui));
        let hits = hits_of(size, |ui| faraday_present::draw(&screen, ui));
        (texts, hits.into_iter().map(|h| h.press).collect())
    })
}

/// A press of Back up's flow, as the container draws it.
fn back_up(p: FlowPress<faraday_backup::Step, faraday_backup::Press>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Backup(p),
    )))
}

fn own(p: faraday_backup::Press) -> Press {
    back_up(FlowPress::Own(p))
}

fn board(p: BoardPress) -> Press {
    own(faraday_backup::Press::Board(Box::new(p)))
}

/// Presses `press`, which the screen must draw.
fn press(state: &mut DeviceApp, cx: &Ctx<'_>, press: Press) {
    let (_, hits) = drawn(state, cx);
    assert!(hits.contains(&press), "the screen draws {}", press.kind());
    let Press::App(p) = press else {
        panic!("a press of the app")
    };
    send(state, Msg::from(p), cx);
}

/// Back up of the wallet begun, its seed's first paper copy made a SeedQR as well, the checklist
/// made and walked by its presses to the copy item.
fn at_the_copy(cx: &Ctx<'_>) -> DeviceApp {
    let mut state = <App as Feature>::start(&mut Carried::empty(), cx).0;
    let begin = faraday_backup::Own::Begin {
        wallet: WalletId::minted(0),
        from: faraday_backup::From::Wallet,
    };
    let begin = faraday_wallets_area::Msg::Backup(FlowMsg::Own(begin));
    send(
        &mut state,
        Msg::Device(faraday_device::Msg::Wallets(begin)),
        cx,
    );
    for p in [
        board(BoardPress::Customize),
        board(BoardPress::Form(Zone::Paper(0), Thing::Seed(0), 1)),
        super::back_up_continue(),
        own(faraday_backup::Press::Open(Item::Templates)),
        super::back_up_continue(),
    ] {
        press(&mut state, cx, p);
    }
    state
}

/// Presses Scan my copy, and the camera reads `code` in the stream it named.
fn scan_reads(state: &mut DeviceApp, cx: &Ctx<'_>, code: Vec<u8>) {
    press(state, cx, own(faraday_backup::Press::CopyScan));
    let scan = |m| Msg::Device(faraday_device::Msg::Scan(m));
    let stream = AskId {
        generation: 1,
        n: 1,
    };
    send(state, scan(faraday_scan::Msg::Streaming(stream)), cx);
    let code = Bytes::new(code);
    send(state, scan(faraday_scan::Msg::Code { stream, code }), cx);
}

/// Invariant: Scan my copy on a seed's SeedQR copy takes the Compact SeedQR the camera reads as its bytes, through the scan and the wallets area: another seed's names the first word that differs and counts as a scan without a match, and the seed's own matches, so the scan is not asked again.
/// Regression: Back up asked the scan for text, so a Compact SeedQR's bytes (no UTF-8) came back as lossy text and never matched; a correctly drawn Compact SeedQR could not pass the copy item.
/// Owner: app
#[test]
fn a_compact_seedqr_read_by_the_camera_passes_scan_my_copy() {
    let view = view();
    let cx = view.ctx();
    let mut state = at_the_copy(&cx);
    scan_reads(&mut state, &cx, hex(ZEBRA_COMPACT));
    let (texts, hits) = drawn(&state, &cx);
    assert!(
        texts.iter().any(|t| t == "Word 1 differs from the seed"),
        "another seed's Compact SeedQR is a miss: {texts:?}"
    );
    assert!(texts.iter().any(|t| t == "1 scans without a match"));
    let scan = own(faraday_backup::Press::CopyScan);
    assert!(hits.contains(&scan), "a miss leaves the scan to do");
    scan_reads(&mut state, &cx, hex(BACON_COMPACT));
    let (texts, hits) = drawn(&state, &cx);
    assert!(
        !texts.iter().any(|t| t == "Word 1 differs from the seed"),
        "the seed's own Compact SeedQR is no miss: {texts:?}"
    );
    assert!(
        !hits.contains(&scan),
        "the seed's own Compact SeedQR matched: its scan is not asked again"
    );
}

/// Invariant: Scan my copy still matches a Standard SeedQR, whose digits are text, read by the camera through the scan and the wallets area.
/// Regression: Keeping a copy check's code as read lost the Standard SeedQR's digits, or a seed's text no longer reached the copy item.
/// Owner: app
#[test]
fn a_standard_seedqr_read_by_the_camera_passes_scan_my_copy() {
    let view = view();
    let cx = view.ctx();
    let mut state = at_the_copy(&cx);
    let digits = "0138".repeat(24);
    scan_reads(&mut state, &cx, digits.into_bytes());
    let (texts, hits) = drawn(&state, &cx);
    assert!(
        !texts.iter().any(|t| t.ends_with("differs from the seed")),
        "the Standard SeedQR is no miss: {texts:?}"
    );
    assert!(
        !hits.contains(&own(faraday_backup::Press::CopyScan)),
        "the Standard SeedQR matched: its scan is not asked again"
    );
}
