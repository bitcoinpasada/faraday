//! Explore in Faraday Demo: the session's keys stand as rows at the left of its card, the same
//! pane as on the device, and a press on a row keeps Explore on the key it names.

use faraday_addresses::ExplorePress;
use faraday_kernel::CodeOf;
use faraday_present::SessionPress;

use super::{Run, strip};
use crate::Press;

fn explore(p: ExplorePress) -> Press {
    Press::App(faraday_online::Press::Device(
        faraday_device::Press::Wallets(faraday_wallets_area::Press::Addresses(
            faraday_addresses::Press::Explore(p),
        )),
    ))
}

/// Invariant: With a sample loaded, Explore in the demo's wide window draws the key as a row of the pane beside its card, and a press on the row leaves Explore reading that key out, its address still drawn.
/// Regression: Explore was drawn alone in the demo, with no pane for its keys, or the pane's row was drawn with no press behind it.
/// Owner: app
#[test]
fn the_demo_s_explore_draws_its_keys_beside_the_card() {
    let mut run = Run::start_at(1366, 768, 96);
    run.touch(&strip(faraday_strip::Press::Menu(
        faraday_strip::Menu::Samples,
    )));
    run.touch(&strip(faraday_strip::Press::Load));
    let tools = Press::App(faraday_online::Press::Open(faraday_online::Page::Device(
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
    )));
    run.touch(&tools);
    let tile = Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(faraday_kernel::Tool::Explore),
    )));
    run.touch(&tile);
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
    let row = run
        .runtime
        .hits()
        .iter()
        .find(|h| {
            matches!(
                &h.press,
                Press::App(faraday_online::Press::Device(
                    faraday_device::Press::Wallets(faraday_wallets_area::Press::Addresses(
                        faraday_addresses::Press::Explore(ExplorePress::Row(SessionPress::Key(_)))
                    ))
                ))
            )
        })
        .map(|h| h.press.clone())
        .expect("the loaded key stands as a row of the pane");
    let address = explore(ExplorePress::Code(CodeOf::Address));
    assert!(run.on_screen(&address), "Explore reads out an address");
    run.touch(&row);
    for _ in 0..5 {
        run.fixtures.advance(100);
        run.settle();
    }
    assert!(
        run.on_screen(&address),
        "Explore still reads out the key's address"
    );
}
