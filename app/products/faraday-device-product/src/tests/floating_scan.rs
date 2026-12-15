//! Scan floating over the foot of the one-column layouts' top pages (`docs/LAYOUT.md` §15):
//! Tools, Wallets, Check, Files and Vaults, as Home's does, pressed through the frame.

use super::home_scan::open_scan;
use super::{AppPress, Press, Run, has};

/// Invariant: On the Pi's panel and the phone-size window, with a camera listed, each top page after Home draws the floating Scan, and a press on it opens the scan sheet; the wide layouts hold Scan in the rail or the sidebar and the page has none of its own.
/// Regression: Only Home's page declared the floating Scan, so Check, Wallets, Files, Vaults and Tools had no way to scan on the one-column layouts (the commit that fixed it).
/// Owner: app
#[test]
fn the_top_pages_float_scan_on_one_column_windows() {
    for size in [(480u16, 640u16, 286u16), (1080, 2400, 420)] {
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
            assert!(
                has(&run, &open_scan()),
                "Scan floats on {place:?} at {size:?}"
            );
            run.touch(&open_scan());
            assert_eq!(run.sheets(), 1, "the scan sheet opens on {place:?}");
        }
    }
}
