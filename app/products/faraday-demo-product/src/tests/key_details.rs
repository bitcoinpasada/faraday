//! A key's details in Faraday Demo's session pane, as on the device: the key's row pressed opens
//! its offers, and an offer opens its tool.

use faraday_kernel::Tool;
use faraday_present::SessionPress;

use super::Run;
use crate::Press;

/// The session pane's press a control on Home sends, if it sends one.
fn session(p: &Press) -> Option<&SessionPress> {
    match p {
        Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
            faraday_home::Press::Session(s),
        ))) => Some(s),
        _ => None,
    }
}

/// The first control on screen whose session press `is`.
fn press_with(run: &Run, is: fn(&SessionPress) -> bool) -> Option<Press> {
    run.runtime
        .hits()
        .iter()
        .find(|h| session(&h.press).is_some_and(is))
        .map(|h| h.press.clone())
}

/// Invariant: With a sample loaded, a press on the key's row in the demo's session pane opens the key's details, and the details' Explore opens Explore.
/// Regression: The demo's pane drew the key's row with no press behind it; no details opened in the demo.
/// Owner: app
#[test]
fn the_demo_opens_a_keys_details_and_its_explore() {
    let mut run = Run::start_at(1366, 768, 96);
    run.load_samples();
    let home = Press::App(faraday_online::Press::Open(faraday_online::Page::Device(
        faraday_device::Page::Home,
    )));
    run.touch(&home);
    assert!(
        press_with(&run, |s| matches!(s, SessionPress::Use(Tool::Explore, _))).is_none(),
        "no details open yet"
    );
    let row = press_with(&run, |s| matches!(s, SessionPress::Key(_)))
        .expect("the sample key stands as a row");
    run.touch(&row);
    let explore = press_with(&run, |s| matches!(s, SessionPress::Use(Tool::Explore, _)))
        .expect("the details offer Explore");
    run.touch(&explore);
    let a = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::Explore,
    ));
    assert_eq!(run.page(), (a.scope, a.n));
}
