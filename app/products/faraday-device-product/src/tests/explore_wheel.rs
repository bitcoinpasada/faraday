//! Explore's page on the small panel, reached by the mouse wheel alone.

use super::{ORDINARY, open_keys_page, with_typed_at};
use crate::{AppPress, Press};

/// Invariant: On the 480 by 640 panel the wheel over Explore's page scrolls it, so the reading's address row under the fold is drawn after the wheel and a press on it opens its code.
/// Regression: The wheel moved nothing on Explore at the small size, so the reading's rows under the fold could not be reached.
/// Owner: app
#[test]
fn the_wheel_brings_explore_s_address_row_into_view_on_the_small_panel() {
    let mut run = with_typed_at((480, 640, 286), ORDINARY);
    open_keys_page(&mut run, faraday_kernel::Tool::Explore);
    run.touch(&Press::App(AppPress::Device(
        faraday_device::Press::Wallets(faraday_wallets_area::Press::Addresses(
            faraday_addresses::Press::Explore(faraday_addresses::ExplorePress::Preset(0)),
        )),
    )));
    run.rest();
    let code = Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Addresses(faraday_addresses::Press::Explore(
            faraday_addresses::ExplorePress::Code(faraday_kernel::CodeOf::Address),
        )),
    )));
    run.scroll_to(&code);
    assert!(
        run.runtime.hits().iter().any(|h| h.press == code),
        "the wheel never brought the address row into view"
    );
    run.touch(&code);
    assert_eq!(run.sheets(), 1);
}
