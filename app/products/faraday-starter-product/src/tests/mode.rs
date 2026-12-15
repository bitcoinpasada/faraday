use faraday_app_test::TestView;
use faraday_kernel::Carried;
use faraday_runtime::Root;
use faraday_settings::{MODE, ModeAsked};

use crate::{Starter, StarterOptions};

fn root() -> Starter {
    Starter::new(StarterOptions {
        uninstall: false,
        image: None,
    })
}

/// Invariant: The Starter's Demo starts in Practice with the published samples, at a power-on and where a lock carried Mainnet, so New key hands out a sample and the session takes only those keys.
/// Regression: The Starter's Practice is given no samples, so its Demo's New key has nothing to hand out and the session refuses every sample key.
/// Owner: app
#[test]
fn the_starters_practice_takes_the_published_samples() {
    let view = TestView::demo();
    let cx = view.ctx();
    let fresh = root().mode(&mut Carried::empty(), cx.view.facts);
    assert!(fresh.practice);
    assert!(fresh.samples.is_some());
    let mut carried = Carried::empty();
    carried.put(MODE, &ModeAsked::Mainnet);
    let mainnet = root().mode(&mut carried, cx.view.facts);
    assert!(mainnet.practice);
    assert!(mainnet.samples.is_some());
}

/// Invariant: A mode the Starter offers other than Practice, carried by a lock, is the mode its Demo builds in, with no samples.
/// Regression: Every build of the Starter's Demo is Practice, so a person who picked Signet is put back in Practice at the next build.
/// Owner: app
#[test]
fn a_carried_signet_builds_the_starters_demo_on_signet() {
    let view = TestView::demo();
    let cx = view.ctx();
    let mut carried = Carried::empty();
    carried.put(MODE, &ModeAsked::Signet);
    let mode = root().mode(&mut carried, cx.view.facts);
    assert!(!mode.practice);
    assert!(mode.samples.is_none());
    // Signet is mode 3 of `Mode::index`.
    assert_eq!(mode.index(), 3);
}
