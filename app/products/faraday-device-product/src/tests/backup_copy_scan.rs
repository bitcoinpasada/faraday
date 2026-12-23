//! Back up's Scan my copy by the presses the product draws and the fixture's camera: a code held
//! before it is read by the scanner's own pass and goes through the scan, the device composite and
//! the wallets area to the copy item. Below them, the pieces `scan_askers` drives the app with.
//!
//! Each walk makes a wallet by its presses, so it takes over a second.

use faraday_app_test::{TestView, hits_of, seen, texts_of};
use faraday_backup::Press as B;
use faraday_backup::board::{BoardPress, Thing, Zone};
use faraday_bip::keys::Network;
use faraday_kernel::{Carried, Ctx, Feature, route};
use faraday_plan::Item;
use faraday_port::AskId;
use faraday_strings::EN;

use super::backup_kef_paper::{board, own, press};
use super::home_scan::COMPACT_16;
use super::{Run, back_up_continue, back_ups_plan_on, has};
use crate::{App, AppPress, DeviceApp, Msg, Press};

/// The tests' second seed, [`super::ORDINARY_TOO`], as a CompactSeedQR, worked out as
/// [`COMPACT_16`] is.
const ANOTHERS: &str = "e5600610f324f1fefab75c44ca71f7a5";

/// Back up of a wallet made by presses, its seed's paper copy a SeedQR as well, on the copy item.
fn at_the_seedqr_copy() -> Run {
    let mut run = back_ups_plan_on(Run::start_cameras(1366, 768, 96, &["Camera"]));
    for p in [
        BoardPress::Customize,
        BoardPress::Form(Zone::Paper(0), Thing::Seed(0), 1),
    ] {
        press(&mut run, &board(p));
    }
    press(&mut run, &back_up_continue());
    press(&mut run, &own(B::Open(Item::Templates)));
    press(&mut run, &back_up_continue());
    run
}

/// Scan my copy pressed, and `code` held before the camera.
pub(super) fn scan_reads(run: &mut Run, code: &[u8]) {
    press(run, &own(B::CopyScan));
    assert!(
        run.fixtures.camera_running(),
        "Scan my copy: {:?}",
        run.texts()
    );
    run.fixtures.camera_sees_qr(code);
    run.rest();
    assert!(!run.fixtures.camera_running(), "the code ends the scan");
}

/// Invariant: Scan my copy on a seed's SeedQR copy takes the CompactSeedQR the camera reads as its bytes: another seed's is said to be another seed's and the scan is asked again; the seed's own matches, and the scan is not asked again.
/// Regression: Back up asked the scan for text, so a CompactSeedQR's bytes (no UTF-8) came back as lossy text and never matched; a correctly drawn one could not pass the copy item.
/// Owner: app
#[test]
fn a_compact_seedqr_read_by_the_camera_passes_scan_my_copy() {
    let mut run = at_the_seedqr_copy();
    let scan = own(B::CopyScan);
    scan_reads(&mut run, &hex(ANOTHERS));
    assert!(run.shows_text(EN.read_another_seed), "{:?}", run.texts());
    assert!(has(&run, &scan), "a miss leaves the scan to do");
    scan_reads(&mut run, &hex(COMPACT_16));
    assert!(!run.shows_text(EN.read_another_seed), "{:?}", run.texts());
    assert!(!has(&run, &scan), "the seed's own is not asked again");
}

/// A WIF private key, one of the kinds a copy check is no place for.
const WIF: &str = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";

/// Invariant: Scan my copy reading a code that is no SeedQR (a WIF private key, plain text) hands nothing over: no read card and no way over is drawn, the copy item says Not a SeedQR, stays open and still offers Scan my copy.
/// Regression: A copy check refused another kind onto the scan's read card, which offered Sweep or Keep in Files from inside Back up's copy check.
/// Owner: app
#[test]
fn scan_my_copy_reading_another_kind_offers_no_way_over() {
    let mut run = at_the_seedqr_copy();
    for code in [WIF, "a note on the copy"] {
        scan_reads(&mut run, code.as_bytes());
        assert!(
            !run.draws_where(|h| matches!(
                h,
                Press::App(AppPress::Device(faraday_device::Press::Scan(_)))
            )),
            "{code}: no read card and no way over: {:?}",
            run.texts()
        );
        assert!(
            run.shows_text(EN.copy_scanned_not_seedqr),
            "{code}: the copy item names it: {:?}",
            run.texts()
        );
        assert!(has(&run, &own(B::CopyScan)), "{code}: offered again");
    }
}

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

/// The camera's answer to the ask the scan waits on: `stream` runs. A test that scans more than
/// once does not know which ask that is, so each is answered; one no longer waited on is late, and
/// changes nothing while the scan's own stream runs.
pub(super) fn camera_starts(stream: AskId) -> impl Iterator<Item = faraday_scan::Msg> {
    (1..=4).map(move |n| faraday_scan::Msg::Answered(faraday_app_test::nth_ticket(n), Ok(stream)))
}
