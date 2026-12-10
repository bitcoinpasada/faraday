//! Home's Scan on the device, by drawn presses and the fixture's camera: a QR code held before
//! the camera is drawn into its frame and read by the scanner's own pass, as the camera adapter
//! reads it, and what it is goes where `docs/SCANNING.md` §4.2 sends it.

use faraday_strings::{EN, fill};

use super::restore_load_wallet::{DESCRIPTION, on_the_descriptions_slots};
use super::{AppPress, Press, Run};

/// The first published BIP-39 test seed, "abandon" eleven times and "about", as a SeedQR: each
/// word's index on the list as four digits.
const SEEDQR: &str = "000000000000000000000000000000000000000000000003";

/// The key that seed makes with no passphrase.
const SEED_KEY: &str = "73c5da0a";

/// The press of the sidebar's and the rail's Scan.
fn open_scan() -> Press {
    Press::App(AppPress::Device(faraday_device::Press::OpenScan))
}

/// Whether the press is the seed sheet's that `is`.
fn seed_sheet(is: impl Fn(&faraday_seeds::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Seeds(s)
            ))) if is(s)
        )
    }
}

/// The device on a wide window with a camera, Home's Scan pressed and the camera on.
fn scanning() -> Run {
    let mut run = Run::start_cameras(1920, 1080, 160, &["Camera"]);
    run.watch_text();
    run.touch(&open_scan());
    assert!(run.fixtures.camera_running(), "the camera's stream runs");
    run
}

/// Invariant: A SeedQR of a published test seed held before the camera on Home's Scan opens the seed sheet titled for a SeedQR, and Use without a passphrase loads its key: the session pane names it.
/// Regression: Home's Scan read the SeedQR, closed, and nothing came into the session: the scan's answer had no area to go to and was dropped, the seed sheet's choice was dropped too, and the sheet named no form read (main 19ee1e6bb).
/// Owner: app
#[test]
fn a_seedqr_read_on_homes_scan_loads_its_key() {
    let mut run = scanning();
    run.fixtures.camera_sees_qr(SEEDQR.as_bytes());
    run.rest();
    assert!(!run.fixtures.camera_running(), "the read ended the scan");
    assert!(
        run.texts().iter().any(|t| t == EN.seed_read_seedqr_read),
        "the seed sheet is up: {:?}",
        run.texts()
    );
    run.touch_where(seed_sheet(|s| *s == faraday_seeds::Press::Plain));
    run.rest();
    assert!(!run.draws_where(seed_sheet(|_| true)), "the sheet is gone");
    assert!(
        run.texts().iter().any(|t| t.contains(SEED_KEY)),
        "the key is in the session: {:?}",
        run.texts()
    );
}

/// Invariant: A wallet's description held before the camera on Home's Scan opens Restore on it, standing on its Seeds card with a slot for each of the description's three keys.
/// Regression: Home's Scan read the description, closed, and no wallet came: the scan's answer had no area to go to and was dropped.
/// Owner: app
#[test]
fn a_description_read_on_homes_scan_opens_restore_on_it() {
    let mut run = scanning();
    run.fixtures.camera_sees_qr(DESCRIPTION.as_bytes());
    run.rest();
    assert!(!run.fixtures.camera_running(), "the read ended the scan");
    on_the_descriptions_slots(&mut run);
}

/// Invariant: A code Home's Scan has nowhere to take is named on the scanner's line by what it is, and the camera stays on for the next code.
/// Regression: The scan closed on any code and nothing said what had happened to it.
/// Owner: app
#[test]
fn a_code_homes_scan_does_not_take_is_named_and_the_camera_stays_on() {
    let mut run = scanning();
    run.fixtures.camera_sees_qr(b"hello, a plain text");
    run.rest();
    assert!(run.fixtures.camera_running(), "the camera stays on");
    let named = fill(
        EN.read_not_here,
        &[faraday_scan::label(faraday_scan::Kind::Text, &EN)],
    );
    assert!(
        run.texts().contains(&named),
        "the line names the text: {:?}",
        run.texts()
    );
}
