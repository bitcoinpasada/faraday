//! The Tools tile Read a Core wallet, from the person's press to the flow's first card.

use super::{Run, go_to, has};
use crate::{AppPress, Page, Press};

fn core_wallet_page() -> (&'static str, u32) {
    let a = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::CoreWallet,
    ));
    (a.scope, a.n)
}

/// Invariant: The Tools tile Read a Core wallet opens the flow on its File card, which says that Files holds no wallet file and offers no Read.
/// Regression: The tile opened no page, or the flow's card drew a Read that no file could feed.
/// Owner: app
#[test]
fn the_tile_opens_the_flow_on_its_file_card() {
    let mut run = Run::start();
    let home = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
    if has(&run, &home) {
        run.touch(&home);
    }
    go_to(
        &mut run,
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_home::Place::Tools,
    );
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(faraday_kernel::Tool::ReadCoreWallet),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
    assert_eq!(run.page(), core_wallet_page(), "the tile opened the flow");
    run.watch_text();
    run.rest();
    assert!(
        run.texts()
            .iter()
            .any(|t| t == faraday_strings::EN.core_wallet_none_in_files),
        "the File card says Files holds no wallet file: {:?}",
        run.texts()
    );
}
