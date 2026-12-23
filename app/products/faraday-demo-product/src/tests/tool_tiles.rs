//! Tools' tiles that open the vault pages and the Sweep sheet, in
//! Faraday Demo, which runs in Practice.

use super::Run;
use crate::Press;

/// The tile of Tools' catalog for `tool`, pressed from Home.
fn press_tile(run: &mut Run, tool: faraday_kernel::Tool) {
    run.touch_where(&|p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
                faraday_home::Press::Place(faraday_home::Place::Tools)
            )))
        ) || *p
            == Press::App(faraday_online::Press::Open(faraday_online::Page::Device(
                faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
            )))
    });
    run.touch_where(&|p| {
        *p == Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Catalog(tool),
        )))
    });
    run.settle();
}

/// Invariant: In Faraday Demo, Tools' Codes tile opens the vault pages, while Sweep a key is refused in Practice and opens no sheet.
/// Regression: The root's way to the vault pages did not exist, or Practice opened the sheet that takes a private key.
/// Owner: app
#[test]
fn the_codes_tile_opens_the_vault_pages_and_sweep_is_refused() {
    let mut run = Run::start();
    press_tile(&mut run, faraday_kernel::Tool::Codes);
    assert!(run.draws_where(&|p| matches!(p, Press::Vaults(_))));
    let mut run = Run::start();
    press_tile(&mut run, faraday_kernel::Tool::Sweep);
    assert!(!run.draws_where(&|p| matches!(
        p,
        Press::App(faraday_online::Press::Device(
            faraday_device::Press::Wallets(faraday_wallets_area::Press::Seeds(
                faraday_seeds::Press::SweepField
            ))
        ))
    )));
}
