//! Back up's Scan my copy, through the scan, the device composite and the wallets area to the
//! copy item. The camera is not routed on the device yet (`Device::fact` drops its stream and the
//! product drops `Out::Camera`), so the runtime cannot read a code: as in `sweep_left`, the app is
//! driven as the runtime drives it, by its messages, the camera's read sent as the scan feature's
//! `Msg::Streaming` and `Msg::Code`. Every press is one the product's screen draws.

use faraday_app_test::{TestView, hits_of, seen, texts_of};
use faraday_backup::board::{BoardPress, Thing, Zone};
use faraday_bip::keys::Network;
use faraday_kernel::{Carried, Ctx, Feature, WalletId, route};
use faraday_plan::Item;
use faraday_port::AskId;
use faraday_port::bytes::Bytes;
use faraday_present::FlowPress;
use faraday_present::Pressed as _;

use faraday_strings::EN;

use crate::{App, AppPress, DeviceApp, Msg, Page, Press};

/// "bacon" twenty-four times, the first test seed, as a Compact SeedQR: its 256 bits of entropy,
/// worked out from the BIP-39 word list outside Faraday. No UTF-8.
pub(super) const BACON_COMPACT: &str =
    "1142284508a1142284508a1142284508a1142284508a1142284508a114228450";

/// "zebra" twenty-four times, as a Compact SeedQR: another seed's.
pub(super) const ZEBRA_COMPACT: &str =
    "ff9ff3fe7fcff9ff3fe7fcff9ff3fe7fcff9ff3fe7fcff9ff3fe7fcff9ff3fe7";

/// The bytes of a hex string.
pub(super) fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|k| u8::from_str_radix(&s[k..k + 2], 16).expect("hex"))
        .collect()
}

/// The device with a camera listed, the first test seed loaded and the Spending wallet made of
/// it.
pub(super) fn view() -> TestView {
    view_of("Spending")
}

/// As [`view`], the wallet the testkit's kit `name` makes.
pub(super) fn view_of(name: &str) -> TestView {
    let [seed, ..] = faraday_testkit::test_seeds();
    let kit = faraday_testkit::kits()
        .into_iter()
        .find(|k| k.name == name)
        .expect("the kit's wallet");
    TestView::device_on(Network::Testnet)
        .with_key(seed)
        .with_loaded_wallet(kit)
        .with_cameras(vec![faraday_port::camera::CameraInfo {
            id: faraday_port::camera::CameraId(faraday_port::Text::of("cam")),
            name: faraday_port::Text::of("Camera"),
        }])
}

/// Sends `msg` through the app and everything it sends itself, as the runtime does; a plan the
/// app hands the vault owner is answered as a vault that keeps it answers.
pub(super) fn send(state: &mut DeviceApp, msg: Msg, cx: &Ctx<'_>) {
    let mut waiting = vec![msg];
    while let Some(msg) = waiting.pop() {
        let fx = seen(route::<App>(state, msg, cx));
        waiting.extend(fx.thens);
        for change in fx.changes {
            let (any, reply) = faraday_app_test::changed(change);
            if let faraday_kernel::shared::AnyChange::Vaults(
                faraday_kernel::vaults::Change::Plan(_),
            ) = any
            {
                let done = faraday_kernel::shared::Done::Vaults(
                    faraday_kernel::vaults::Done::Plan(Ok(())),
                );
                waiting.push(reply(done).0);
            }
        }
    }
}

/// The app's screen as drawn: its lines of text and its presses.
pub(super) fn drawn(state: &DeviceApp, cx: &Ctx<'_>) -> (Vec<String>, Vec<Press>) {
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
pub(super) fn back_up(p: FlowPress<faraday_backup::Step, faraday_backup::Press>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Backup(p),
    )))
}

pub(super) fn own(p: faraday_backup::Press) -> Press {
    back_up(FlowPress::Own(p))
}

pub(super) fn board(p: BoardPress) -> Press {
    own(faraday_backup::Press::Board(Box::new(p)))
}

/// Presses `press`, which the screen must draw.
pub(super) fn press(state: &mut DeviceApp, cx: &Ctx<'_>, press: Press) {
    let (_, hits) = drawn(state, cx);
    assert!(hits.contains(&press), "the screen draws {}", press.kind());
    let Press::App(p) = press else {
        panic!("a press of the app")
    };
    send(state, Msg::from(p), cx);
}

fn wallets(p: faraday_wallets::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Wallets(p),
    )))
}

/// Back up of the wallet begun as a person begins it (Home's Wallets, the wallet's row, its card's
/// Back up), its seed's first paper copy made a SeedQR as well, the checklist made and walked by
/// its presses to the copy item.
fn at_the_copy(cx: &Ctx<'_>) -> DeviceApp {
    at_the_copy_with(
        cx,
        &[
            BoardPress::Customize,
            BoardPress::Form(Zone::Paper(0), Thing::Seed(0), 1),
        ],
    )
}

/// As [`at_the_copy`], the board's `plan` pressed on the plan before the checklist is made.
pub(super) fn at_the_copy_with(cx: &Ctx<'_>, plan: &[BoardPress]) -> DeviceApp {
    let mut state = <App as Feature>::start(&mut Carried::empty(), cx).0;
    let wallet = WalletId::minted(0);
    // Wallets by its destination where the navigation draws one, else by Home's place.
    let open = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::WalletsStart,
    ))));
    let to_wallets = if drawn(&state, cx).1.contains(&open) {
        open
    } else {
        Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Wallets),
        )))
    };
    for p in [
        to_wallets,
        wallets(faraday_wallets::Press::Open(wallet)),
        wallets(faraday_wallets::Press::Act {
            wallet,
            act: faraday_wallets::Act::BackUp,
        }),
    ] {
        press(&mut state, cx, p);
    }
    for p in plan {
        let (_, hits) = drawn(&state, cx);
        let on_board: Vec<BoardPress> = hits
            .iter()
            .filter_map(|h| match h {
                Press::App(AppPress::Device(faraday_device::Press::Wallets(
                    faraday_wallets_area::Press::Backup(FlowPress::Own(
                        faraday_backup::Press::Board(b),
                    )),
                ))) => Some(**b),
                _ => None,
            })
            .collect();
        assert!(on_board.contains(p), "the board draws {p:?}: {on_board:?}");
        press(&mut state, cx, board(*p));
    }
    for p in [
        super::back_up_continue(),
        own(faraday_backup::Press::Open(Item::Templates)),
        super::back_up_continue(),
    ] {
        press(&mut state, cx, p);
    }
    state
}

/// Presses Scan my copy, and the camera reads `code` in the stream it named.
pub(super) fn scan_reads(state: &mut DeviceApp, cx: &Ctx<'_>, code: Vec<u8>) {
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

/// A WIF private key, one of the kinds a copy check is no place for.
const WIF: &str = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";

/// Invariant: Scan my copy reading a code that is no SeedQR (a WIF private key, plain text) hands nothing over: no way over is drawn, the copy item says Not a SeedQR, stays open and still offers Scan my copy.
/// Regression: A copy check refused another kind onto the scan's read card, which offered Sweep or Keep in Files from inside Back up's copy check.
/// Owner: app
#[test]
fn scan_my_copy_reading_another_kind_offers_no_way_over() {
    let view = view();
    let cx = view.ctx();
    for code in [WIF, "a note on the copy"] {
        let mut state = at_the_copy(&cx);
        scan_reads(&mut state, &cx, code.as_bytes().to_vec());
        let (texts, hits) = drawn(&state, &cx);
        assert!(
            !hits.iter().any(|h| matches!(
                h,
                Press::App(AppPress::Device(faraday_device::Press::Scan(_)))
            )),
            "{code}: the scan ended with no read card and no way over: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == EN.copy_scanned_not_seedqr),
            "{code}: the copy item names it: {texts:?}"
        );
        assert!(
            hits.contains(&own(faraday_backup::Press::CopyScan)),
            "{code}: the copy item stays open, Scan my copy offered again"
        );
    }
}

/// Invariant: Scan my copy on a seed's SeedQR copy, pressed with a stick in, opens the Pull sheet, and no scan is asked.
/// Regression: The SeedQR copy's scan opened the camera with a stick in, where the Krux code's waited (F357 point 2).
/// Owner: app
#[test]
fn scan_my_copy_of_a_seedqr_waits_for_the_stick_to_be_out() {
    let out = view();
    let mut state = at_the_copy(&out.ctx());
    let stick = view().with_stick_attached();
    let cx = stick.ctx();
    press(&mut state, &cx, own(faraday_backup::Press::CopyScan));
    let en = &faraday_strings::EN;
    let head = faraday_port::Text::fill(
        en.pull_medium_to_reason,
        &[en.medium_stick_inline, en.pull_default_reason],
    );
    let (texts, _) = drawn(&state, &cx);
    assert!(
        texts.join(" ").contains(head.as_str()),
        "the Pull sheet: {texts:?}"
    );
}
