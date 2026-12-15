//! The boot stick's pill in Faraday Demo's strip is the host's, so a press on it puts the stick in
//! or pulls it whatever the app has up, the scanner with its camera on included
//! (`docs/DESKTOP-HOST.md` §3 item 1; `docs/SCANNING.md` §1: pulling the stick leaves the scan as
//! it was).

use std::sync::Arc;

use faraday_fixture_adapters::Fixtures;
use faraday_present::Pressed as _;
use faraday_runtime::{Runtime, Workers};
use faraday_strings::EN;

use super::{NoWake, Run, strip};
use crate::{Demo, DemoOptions, Press};

/// The boot stick's folder in the kit, as the strip's pill names it.
const BOOT: &str = "BOOTSTICK";

/// The first published sample seed as a SeedQR (the guide's twelve words, each word's index as
/// four digits).
const SEEDQR: &[u8] = b"021608661420159102170867142015900216086714211834";

/// The kit folder with the boot stick in it; it goes when the test ends, failed or not.
struct Kit(std::path::PathBuf);

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
impl Kit {
    fn with_the_boot_stick() -> Kit {
        let dir =
            std::env::temp_dir().join(format!("demo-product-scan-stick-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(BOOT)).expect("the kit folder");
        Kit(dir)
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
impl Drop for Kit {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The boot stick.
fn boot_id() -> faraday_port::storage::StickId {
    faraday_port::storage::StickId(faraday_port::Text::of(BOOT))
}

/// The press of the boot stick's pill.
fn boot_pill() -> Press {
    strip(faraday_strip::Press::Stick(boot_id()))
}

/// The press of the sidebar's and the rail's Scan.
fn open_scan() -> Press {
    Press::App(faraday_online::Press::Device(
        faraday_device::Press::OpenScan,
    ))
}

/// Whether the press is the seed sheet's control of this kind.
fn seed_sheet(p: &Press, kind: &str) -> bool {
    p.kind().strip_prefix("faraday-seeds.") == Some(kind)
}

/// Half a second of the clock, so what the last press changed is drawn.
fn rest(run: &mut Run) {
    for _ in 0..5 {
        run.fixtures.advance(100);
        run.settle();
    }
}

/// The lines of text the last frame drew.
fn texts(run: &Run) -> Vec<String> {
    faraday_app_test::ink_texts(run.runtime.seen().ink)
}

/// Faraday Demo on a window of `size` with a camera and the boot stick in.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn with_the_stick_in(kit: &Kit, size: (u16, u16, u16)) -> Run {
    let mut fixtures = Fixtures::demo(&kit.0);
    fixtures.display_of(size.0, size.1, size.2);
    fixtures.camera(&["Camera"]);
    let demo = Demo::new(DemoOptions {
        text: None,
        transfer: false,
    });
    let mut run = Run {
        runtime: Runtime::new(demo, Arc::new(NoWake), Workers::Inline),
        fixtures,
        last: Vec::new(),
    };
    run.settle();
    run.runtime.record_ink(true);
    run
}

/// Faraday Demo with the boot stick in, Home's Scan pressed and the camera on.
fn scanning_with_the_stick_in(kit: &Kit) -> Run {
    let mut run = with_the_stick_in(kit, (1920, 1080, 160));
    run.touch(&open_scan());
    assert!(run.fixtures.camera_running(), "the camera's stream runs");
    run
}

/// Invariant: In Faraday Demo, with Home's Scan open, the camera on and the boot stick in, a SeedQR read says "Remove the stick first"; a press on the boot stick's pill pulls the stick, the scanner stays open with its camera on and the line goes, and the next read of the SeedQR opens the seed sheet.
/// Regression: Over a sheet the strip's stick pills took no press, so the scanner's own instruction to remove the stick could not be met in the Demo (main 24e47f389).
/// Owner: app
#[test]
fn the_boot_pill_pulls_the_stick_while_the_scanner_asks_for_it_out() {
    let kit = Kit::with_the_boot_stick();
    let mut run = scanning_with_the_stick_in(&kit);
    run.fixtures.camera_sees_qr(SEEDQR);
    rest(&mut run);
    assert!(
        texts(&run)
            .iter()
            .any(|t| t.contains(EN.read_need_no_stick)),
        "the scanner says to remove the stick: {:?}",
        texts(&run)
    );
    assert!(run.fixtures.camera_running(), "the camera stays on");
    run.touch(&boot_pill());
    rest(&mut run);
    assert!(run.fixtures.camera_running(), "the scanner stays on");
    let out = faraday_port::Text::fill(
        EN.stick_pill_state,
        &[EN.stick_pill_boot, EN.stick_pill_out],
    );
    assert!(
        texts(&run).iter().any(|t| t == out.as_str()),
        "the pill says the stick is out: {:?}",
        texts(&run)
    );
    assert!(
        run.draws_where(&|p| p.kind() == "faraday-scan.Cancel"),
        "the scanner stays up"
    );
    run.fixtures.camera_sees_qr(SEEDQR);
    rest(&mut run);
    assert!(
        run.draws_where(&|p| seed_sheet(p, "Plain")),
        "the read goes on to the seed sheet: {:?}",
        texts(&run)
    );
}

/// A whole description of a single key on Testnet: a wallet, which Decode's scanner does not
/// take and shows as a read card.
const WALLET: &str = "wpkh([bf459b98/84h/1h/0h]tpubDDXYaqVmTf6pEsoqkMQyjfRnSYBmzVygJYH8afkmtFV8kvDJmbWoxL48csRzrgJQv9swyex22HBiDLiREA3xkFGLwx6C2pzQScTQRQn9Tmp/<0;1>/*)";

/// Whether the press is the scan sheet's control of this kind (`Again`, `Go`, `Cancel`).
fn scan_kind(p: &Press, kind: &str) -> bool {
    p.kind().strip_prefix("faraday-scan.") == Some(kind)
}

/// Invariant: In Faraday Demo, with Decode's scanner showing a read card (a wallet's description) and the boot stick in, a press on the boot stick's pill pulls the stick over the card, and the card stays with its Scan again.
/// Regression: Over a sheet the strip's stick pills took no press, so a read card up could not be answered by pulling the stick in the Demo.
/// Owner: app
#[test]
fn the_boot_pill_pulls_the_stick_over_a_read_card() {
    let kit = Kit::with_the_boot_stick();
    let mut run = with_the_stick_in(&kit, (1024, 600, 170));
    // Decode, opened from Tools' catalog by its tile.
    run.touch_where(&|p| {
        *p == Press::App(faraday_online::Press::Open(faraday_online::Page::Device(
            faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        )))
    });
    run.touch_where(&|p| {
        *p == Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Catalog(faraday_kernel::Tool::Decode),
        )))
    });
    let scan = Press::App(faraday_online::Press::Device(
        faraday_device::Press::Signing(faraday_signing_area::Press::Decode(
            faraday_present::FlowPress::Own(faraday_decode::DecodePress::Scan),
        )),
    ));
    run.touch_where(&|p| *p == scan);
    assert!(run.fixtures.camera_running(), "the camera is on");
    run.fixtures.camera_sees_qr(WALLET.as_bytes());
    rest(&mut run);
    assert!(
        run.draws_where(&|p| scan_kind(p, "Again")),
        "the description is a read card: {:?}",
        texts(&run)
    );
    run.touch(&boot_pill());
    rest(&mut run);
    let out = faraday_port::Text::fill(
        EN.stick_pill_state,
        &[EN.stick_pill_boot, EN.stick_pill_out],
    );
    assert!(
        texts(&run).iter().any(|t| t == out.as_str()),
        "the pill says the stick is out: {:?}",
        texts(&run)
    );
    assert!(
        run.draws_where(&|p| scan_kind(p, "Again")),
        "the card stays: {:?}",
        texts(&run)
    );
}
