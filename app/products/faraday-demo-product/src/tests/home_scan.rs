//! Home's Scan in Faraday Demo, by drawn presses and the fixture's camera: a QR code held before
//! the camera is drawn into its frame and read by the scanner's own pass, as the window's camera
//! adapter reads it, and what it is goes where `docs/SCANNING.md` §4.2 sends it.

use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::Run;
use crate::Press;

/// The first published BIP-39 test seed, "abandon" eleven times and "about", as a SeedQR: each
/// word's index on the list as four digits.
const SEEDQR: &str = "000000000000000000000000000000000000000000000003";

/// The key that seed makes with no passphrase.
const SEED_KEY: &str = "73c5da0a";

/// A whole description of a single key on Testnet: ORDINARY's account key at m/84'/1'/0', as
/// `faraday-restore`'s tests read it.
const TESTNET: &str = "wpkh([bf459b98/84h/1h/0h]tpubDDXYaqVmTf6pEsoqkMQyjfRnSYBmzVygJYH8afkmtFV8kvDJmbWoxL48csRzrgJQv9swyex22HBiDLiREA3xkFGLwx6C2pzQScTQRQn9Tmp/<0;1>/*)";

/// The press of the sidebar's and the rail's Scan.
fn open_scan() -> Press {
    Press::App(faraday_online::Press::Device(
        faraday_device::Press::OpenScan,
    ))
}

/// Whether the press is the seed sheet's control of this kind (`Plain`, `Cancel`).
fn seed_sheet(p: &Press, kind: &str) -> bool {
    p.kind().strip_prefix("faraday-seeds.") == Some(kind)
}

/// Faraday Demo on a wide window with a camera, Home's Scan pressed and the camera on, with the
/// text each frame draws recorded.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn scanning() -> Run {
    let mut run = Run::start_cameras(1920, 1080, 160, &["Camera"]);
    run.runtime.record_ink(true);
    run.touch(&open_scan());
    assert!(run.fixtures.camera_running(), "the camera's stream runs");
    run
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

/// Invariant: In the Demo, a SeedQR of a published test seed held before the camera on Home's Scan opens the seed sheet titled for a SeedQR, and Use without a passphrase loads its key: the session pane names it.
/// Regression: Home's Scan read the SeedQR, closed, and nothing came into the session: the scan's answer had no area to go to and was dropped, and the seed sheet's choice was dropped too.
/// Owner: app
#[test]
fn a_seedqr_read_on_homes_scan_loads_its_key() {
    let mut run = scanning();
    run.fixtures.camera_sees_qr(SEEDQR.as_bytes());
    rest(&mut run);
    assert!(!run.fixtures.camera_running(), "the read ended the scan");
    assert!(
        texts(&run).iter().any(|t| t == EN.seed_read_seedqr_read),
        "the seed sheet is up: {:?}",
        texts(&run)
    );
    run.touch_where(&|p| seed_sheet(p, "Plain"));
    rest(&mut run);
    assert!(
        !run.draws_where(&|p| seed_sheet(p, "Cancel")),
        "the sheet is gone"
    );
    assert!(
        texts(&run).iter().any(|t| t.contains(SEED_KEY)),
        "the key is in the session: {:?}",
        texts(&run)
    );
}

/// Invariant: In the Demo, a wallet's description held before the camera on Home's Scan opens Restore on it, standing on its Seeds card with the description's one slot open.
/// Regression: Home's Scan read the description, closed, and no wallet came: the scan's answer had no area to go to and was dropped.
/// Owner: app
#[test]
fn a_description_read_on_homes_scan_opens_restore_on_it() {
    let mut run = scanning();
    run.fixtures.camera_sees_qr(TESTNET.as_bytes());
    rest(&mut run);
    assert!(!run.fixtures.camera_running(), "the read ended the scan");
    let restore = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::Restore,
    ));
    assert_eq!(run.page(), (restore.scope, restore.n), "Restore is open");
    let not_here = Press::App(faraday_online::Press::Device(
        faraday_device::Press::Wallets(faraday_wallets_area::Press::Restore(
            faraday_present::FlowPress::Own(faraday_restore::Press::NotHere),
        )),
    ));
    run.touch_where(&|p| *p == not_here);
    rest(&mut run);
    assert!(
        !run.draws_where(&|p| *p == not_here),
        "the description's one slot was open"
    );
}

/// Invariant: In the Demo, a seed's words on the clipboard pasted on Home's Scan open the seed sheet titled for words, and Use without a passphrase loads the key, as a scanned seed does.
/// Regression: Home's Scan refused a seed pasted on Faraday Demo (main 73211253c).
/// Owner: app
#[test]
fn a_seed_pasted_on_homes_scan_loads_its_key() {
    let mut run = scanning();
    run.fixtures.clipboard(
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
    );
    run.touch_where(&|p| p.kind() == "faraday-scan.Paste");
    rest(&mut run);
    assert!(
        texts(&run).iter().any(|t| t == EN.seed_read_words_read),
        "the seed sheet is up: {:?}",
        texts(&run)
    );
    run.touch_where(&|p| seed_sheet(p, "Plain"));
    rest(&mut run);
    assert!(
        !run.draws_where(&|p| seed_sheet(p, "Cancel")),
        "the sheet is gone"
    );
    assert!(
        texts(&run).iter().any(|t| t.contains(SEED_KEY)),
        "the key is in the session: {:?}",
        texts(&run)
    );
}
