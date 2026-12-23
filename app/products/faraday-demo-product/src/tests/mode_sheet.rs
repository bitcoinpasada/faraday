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

/// Invariant: The mode pill pressed while the sidebar's Scan stands in the pane ends the scan, with its camera, by that one press, and the mode sheet stands.
/// Regression: The scan's end, laid by the page as a fact, put the mode menu away with it, so the pill took two presses (the commit that fixed it).
/// Owner: app
#[test]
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
