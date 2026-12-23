//! The one pane shape on a wide window: the session pane stands at one place and width, full
//! height, on every menu page; Tools and Check never stack under it; a pane scrolled keeps its
//! four rounded corners. Read from the picture the page drew.

use faraday_port::values::Point;
use faraday_present::SessionPress;

use super::{AppPress, Press, Run, session_press};
use crate::Page;

type Rgb = [u8; 3];

fn pixel(run: &Run, (x, y): (i32, i32)) -> Rgb {
    let i = ((y * i32::from(run.size.0) + x) * 4) as usize;
    [run.last()[i], run.last()[i + 1], run.last()[i + 2]]
}

/// The press on a row of the session pane, on Vaults' list or on the pages `session_press` knows.
fn on_session(p: &Press) -> Option<&SessionPress> {
    match p {
        Press::Vaults(faraday_vaults::Press::List(faraday_vault_list::Press::Session(s))) => {
            Some(s)
        }
        other => session_press(other),
    }
}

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

/// The left, right, top and bottom of the pane round the control at `probe`'s right: the colour
/// just left of it, followed along its row both ways, and up and down its column until the pane's
/// edge, the colour just outside its left side. The column crosses the pane's bands (the Waiting
/// band at its foot has a fill of its own), so a band's fill is not where the pane ends.
pub(super) fn pane_round(run: &Run, probe: Point, right_of: i32) -> (i32, i32, i32, i32) {
    let ground = pixel(run, (probe.x, probe.y));
    let (w, h) = (i32::from(run.size.0), i32::from(run.size.1));
    let mut left = probe.x;
    while left > 0 && pixel(run, (left - 1, probe.y)) == ground {
        left -= 1;
    }
    let mut right = right_of;
    while right < w - 1 && pixel(run, (right + 1, probe.y)) == ground {
        right += 1;
    }
    let edge = pixel(run, (left.max(1) - 1, probe.y));
    let (mut top, mut bottom) = (probe.y, probe.y);
    while top > 0 && pixel(run, (probe.x, top - 1)) != edge {
        top -= 1;
    }
    while bottom < h - 1 && pixel(run, (probe.x, bottom + 1)) != edge {
        bottom += 1;
    }
    (left, right, top, bottom)
}

/// The session pane's rectangle (left, right, top, bottom) as drawn now, read beside its
/// leftmost control.
pub(super) fn session_pane(run: &Run) -> (i32, i32, i32, i32) {
    let hits = run.runtime.hits();
    let rows = || hits.iter().filter(|h| on_session(&h.press).is_some());
    let first = rows()
        .min_by_key(|h| h.rect.x)
        .expect("the session pane draws a row");
    let probe = Point {
        x: first.rect.x - 2,
        y: first.rect.y + first.rect.h / 2,
    };
    let right = rows().map(|h| h.rect.right()).max().expect("a row") + 2;
    pane_round(run, probe, right)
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
