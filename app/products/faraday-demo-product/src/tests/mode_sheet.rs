//! The mode sheet Faraday Demo's pill opens (`docs/MODES.md` §3): Practice's row names its network.

use faraday_strings::EN;

use super::{Press, Run};

/// What the page and the sheet draw, as text lines.
fn texts(run: &Run) -> Vec<String> {
    faraday_app_test::ink_texts(run.runtime.seen().ink)
}

fn count(run: &Run, line: &str) -> usize {
    texts(run).iter().filter(|t| *t == line).count()
}

/// Invariant: The mode sheet the Demo's pill opens reads Practice on its row and the network it stands on, Testnet, beside it as a line of its own, on the small panel and on a wide window.
/// Regression: The row read "Practice · Testnet" as one label, and the sheet stood the width of the window on a wide one (the commit that fixed it).
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the sheet drew"
)]
fn the_practice_row_names_its_network_beside_it() {
    for size in [(480, 640, 286), (1280, 800, 96)] {
        let mut run = Run::start_at(size.0, size.1, size.2);
        run.runtime.record_ink(true);
        run.after_the_slide();
        let (practice, testnet) = (count(&run, EN.mode_demo), count(&run, EN.wallet_testnet));
        run.touch(&Press::App(faraday_online::Press::ModeMenu));
        run.after_the_slide();
        assert!(
            count(&run, EN.mode_demo) > practice,
            "Practice is a row at {size:?}: {:?}",
            texts(&run)
        );
        // Testnet is the row of its own mode and the value beside Practice's.
        assert_eq!(
            count(&run, EN.wallet_testnet),
            testnet + 2,
            "its network stands beside it at {size:?}: {:?}",
            texts(&run)
        );
    }
}

/// Invariant: The mode pill pressed while the sidebar's Scan stands in the pane ends the scan, with its camera, by that one press, and the mode sheet stands.
/// Regression: The scan's end, laid by the page as a fact, put the mode menu away with it, so the pill took two presses (the commit that fixed it).
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the sheet drew"
)]
fn the_mode_sheet_over_the_panes_scan_ends_the_scan_and_stays() {
    let mut run = super::home_scan::scanning();
    let practice = count(&run, EN.mode_demo);
    run.touch(&Press::App(faraday_online::Press::ModeMenu));
    run.after_the_slide();
    assert!(
        !run.fixtures.camera_running(),
        "the sheet over the page ends the scan: {:?}",
        texts(&run)
    );
    assert!(
        count(&run, EN.mode_demo) > practice,
        "the mode sheet stands: {:?}",
        texts(&run)
    );
}
