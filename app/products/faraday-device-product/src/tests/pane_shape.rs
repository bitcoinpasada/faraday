//! The ways in an empty menu pane keeps on a wide window.

use super::{AppPress, Press, Run};
use crate::Page;

/// The page whose own pane is read.
#[derive(Clone, Copy, Debug)]
enum Page_ {
    Wallets,
    Vaults,
}

impl Page_ {
    fn open(self, run: &mut Run) {
        let by_nav = |page: Page| Press::App(AppPress::Open(page));
        match self {
            Page_::Wallets => run.touch(&by_nav(Page::Device(faraday_device::Page::WALLETS))),
            Page_::Vaults => run.touch(&by_nav(Page::Vaults(faraday_vaults::Page::Vaults))),
        }
        run.rest();
    }
}

/// The Wallets page's press of way `p`, as the page draws it.
fn wallets_way(p: faraday_wallets::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Wallets(p),
    )))
}

/// Invariant: With nothing loaded, the Wallets page on a desktop window shows "No wallet is loaded" and its ways in (Make a new wallet, Restore an existing wallet) in the menu pane, and pressing Restore opens Restore; Vaults with no vault file opens Make a new vault, its one way in.
/// Regression: A menu pane whose only list is an empty state drew the empty state alone, centred, and dropped the page's foot, so the ways in were not on the screen and no press reached Restore.
/// Owner: app
#[test]
fn an_empty_menu_pane_keeps_its_ways_in() {
    let size = (1280, 800);
    let mut run = Run::start_at(size.0, size.1, 160);
    run.paint();
    Page_::Wallets.open(&mut run);
    let make = wallets_way(faraday_wallets::Press::Make);
    let restore = wallets_way(faraday_wallets::Press::Restore);
    assert!(
        super::has(&run, &make) && super::has(&run, &restore),
        "{size:?}: the ways in stand in the menu pane"
    );
    let wallets = run.page();
    run.touch_drawn(&|p| *p == restore);
    run.rest();
    let restoring = faraday_restore::ANCHORS[0];
    assert_ne!(
        run.page(),
        wallets,
        "{size:?}: Restore leaves the Wallets page"
    );
    assert_eq!(
        run.page(),
        (restoring.scope, restoring.n),
        "{size:?}: Restore opens Restore"
    );

    let mut run = Run::start_at(size.0, size.1, 160);
    run.paint();
    Page_::Vaults.open(&mut run);
    assert!(
        super::vault_alone::making(&run),
        "{size:?}: Vaults opens Make a new vault with none to list"
    );
}
