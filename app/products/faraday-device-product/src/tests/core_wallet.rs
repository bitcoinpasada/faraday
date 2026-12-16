//! The Tools tile Read a Core wallet, from the person's press to the flow's first card.

use faraday_present::FlowPress;
use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::inbox_loader::{WIDE, imported_at, kit, pulled};
use super::{Run, go_to, has};
use crate::{AppPress, Page, Press};

/// Bitcoin Core's wallet file of a multisig whose active pair has several keys.
const MULTISIG: &[u8] = include_bytes!("../../../../../tools/vectors/core-wallet/activemultisig.dat");

/// A press of Read a Core wallet's own controls.
fn core_press(p: &faraday_core_import::Press) -> impl Fn(&Press) -> bool + '_ {
    move |q| match q {
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::CoreImport(FlowPress::Own(own)),
        ))) => std::mem::discriminant(own) == std::mem::discriminant(p),
        _ => false,
    }
}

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

/// Invariant: A key ticked on the sheet of a Bitcoin Core wallet of several keys reads "Checked by you" there, and the wallet its hold adds keeps the tick: its page counts one key fewer not checked.
/// Regression: The sheet of Read a Bitcoin Core wallet said "Not checked" of a cosigner's key and took no tick, where main's does, so the keys compared had to be ticked again on the wallet's page.
/// Owner: app
#[test]
fn a_key_ticked_on_the_core_wallets_sheet_stays_ticked_in_the_added_wallet() {
    let mut run = imported_at(&kit("core-tick", &[("wallet.dat", MULTISIG)]), WIDE);
    let count = |run: &Run, want: &str| run.texts().iter().filter(|t| *t == want).count();
    // The wallet file is in Files: the stick that brought it goes, and Read is offered.
    pulled(&mut run);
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
    let tap = |run: &mut Run, what: &str, is: &dyn Fn(&Press) -> bool| {
        assert!(
            run.runtime.hits().iter().any(|h| is(&h.press)),
            "{what} is drawn: {:?}",
            run.texts()
        );
        run.touch_where(is);
        run.rest();
    };
    tap(
        &mut run,
        "the file's row",
        &core_press(&faraday_core_import::Press::File(
            faraday_kernel::FileId::minted(0),
        )),
    );
    tap(&mut run, "Read", &|p| p.kind() == "faraday-present.Forward");
    tap(
        &mut run,
        "the pair's Take",
        &core_press(&faraday_core_import::Press::Take(0)),
    );
    assert!(
        run.texts().iter().any(|t| t == EN.wallet_confirm_head),
        "the sheet stands: {:?}",
        run.texts()
    );
    let keys = count(&run, EN.keycheck_unchecked);
    assert!(keys > 1, "{:?}", run.texts());
    tap(
        &mut run,
        "a key's tick",
        &core_press(&faraday_core_import::Press::Tick(0)),
    );
    assert_eq!(count(&run, EN.keycheck_checked), 1, "{:?}", run.texts());
    run.hold(&Press::App(AppPress::Device(
        faraday_device::Press::Wallets(faraday_wallets_area::Press::CoreImport(
            FlowPress::Own(faraday_core_import::Press::Confirm),
        )),
    )));
    run.rest();
    let left = keys - 1;
    let line = if left == 1 {
        EN.keycheck_line_one.to_owned()
    } else {
        faraday_strings::fill(EN.keycheck_line_many, &[&left.to_string()])
    };
    let shown = run.page_lines().join(" ");
    assert!(shown.contains(&line), "{shown}");
}
