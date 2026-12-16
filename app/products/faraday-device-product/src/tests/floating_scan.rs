//! Scan floating over the foot of the phone-size window's top pages (`docs/LAYOUT.md` §15):
//! Tools, Wallets, Check, Files and Vaults, as Home's does, pressed through the frame; the Pi's
//! menu floats it on Home alone.

use super::home_scan::open_scan;
use super::{AppPress, Press, Run, has};

/// Invariant: On the phone-size window, with a camera listed, each top page after Home draws the floating Scan, and a press on it opens the scan sheet; the Pi's panel floats it on Home alone, and the wide layouts hold Scan in the rail or the sidebar and the page has none of its own.
/// Regression: Only Home's page declared the floating Scan, so Check, Wallets, Files, Vaults and Tools had no way to scan on the one-column layouts (the commit that fixed it).
/// Owner: app
#[test]
fn the_top_pages_float_scan_on_the_phone_size_window_and_home_alone_on_the_pis_panel() {
    for size in [(480u16, 640u16, 286u16), (1080, 2400, 420)] {
        let floats = size.0 > 600;
        for place in [
            faraday_home::Place::Tools,
            faraday_home::Place::Wallets,
            faraday_home::Place::Check,
            faraday_home::Place::Files,
            faraday_home::Place::Vaults,
        ] {
            let mut run = Run::start_cameras(size.0, size.1, size.2, &["Front"]);
            run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
                faraday_home::Press::Place(place),
            ))));
            run.rest();
            assert_eq!(
                has(&run, &open_scan()),
                floats,
                "Scan floats on {place:?} at {size:?} only on the phone-size window"
            );
            if floats {
                run.touch(&open_scan());
                assert_eq!(run.sheets(), 1, "the scan sheet opens on {place:?}");
            }
        }
    }
}
