//! Back from the wallet Explore made and opened returns to Explore as it was. Driven by drawn
//! presses and read from the page the run is on.

use faraday_addresses::ExplorePress;
use faraday_organisms::Pressed;

use super::{ORDINARY, Run, open_keys_page, with_typed_at};
use crate::{AppPress, Press};

fn explore(p: ExplorePress) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Addresses(faraday_addresses::Press::Explore(p)),
    )))
}

fn press(run: &mut Run, p: &Press) {
    run.scroll_to(p);
    run.touch(p);
    run.rest();
}

/// Invariant: A wallet made on Explore's path page and opened from its note is left by Back for Explore, on the same key and path, with the wallet's open offered where Make was.
/// Regression: Back from the wallet opened on the Wallet made dialog did not return to the page Make a wallet was pressed on (main 8b82c5c4e).
/// Owner: app
#[test]
fn back_from_the_wallet_explore_made_returns_to_explore() {
    let mut run = with_typed_at((1366, 768, 96), ORDINARY);
    open_keys_page(&mut run, faraday_kernel::Tool::Explore);
    let explore_page = run.page();
    let make = explore(ExplorePress::Make);
    press(&mut run, &make);
    let open = explore(ExplorePress::OpenMade);
    press(&mut run, &open);
    assert_ne!(run.page(), explore_page, "the wallet's page is open");
    run.touch_where(|p| p.kind() == "faraday-present.Back" || *p == Press::App(AppPress::Back));
    run.rest();
    assert_eq!(run.page(), explore_page);
    // The note of the wallet made stands where Make did: its open is on the page again.
    run.scroll_to(&open);
}
