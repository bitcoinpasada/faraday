//! The one pane shape on a wide window: the session pane stands at one place and width, full
//! height, on every menu page; Tools and Check never stack under it; a pane scrolled keeps its
//! four rounded corners. Read from the picture the page drew.

use faraday_port::event::Input;
use faraday_port::values::Point;
use faraday_present::SessionPress;

use super::{AppPress, ORDINARY, Press, Run, go_to, open_tools, session_press, settings_row};
use crate::Page;

type Rgb = [u8; 3];

/// The corner radius in pixels: 12 dp at 160 dpi, one pixel to the dp.
const CORNER: i32 = 12;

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
    Home,
    Check,
    Wallets,
    Vaults,
    Tools,
    Settings,
}

/// The menu pages the session pane stands on, in the order a person might visit them.
const PAGES: [Page_; 6] = [
    Page_::Home,
    Page_::Check,
    Page_::Wallets,
    Page_::Vaults,
    Page_::Tools,
    Page_::Settings,
];

impl Page_ {
    /// Whether `p` is a control of the page's own pane (not the session pane's).
    fn holds(self, p: &Press) -> bool {
        match self {
            Page_::Settings => matches!(p, Press::Settings(_)) && on_session(p).is_none(),
            Page_::Home | Page_::Wallets | Page_::Vaults => false,
            Page_::Tools => matches!(
                p,
                Press::App(AppPress::Device(faraday_device::Press::Tools(
                    faraday_tools_area::Press::Catalog(_)
                )))
            ),
            Page_::Check => matches!(
                p,
                Press::App(AppPress::Device(faraday_device::Press::Checks(
                    faraday_checks_area::Press::Check(_)
                )))
            ),
        }
    }

    fn open(self, run: &mut Run) {
        let by_nav = |page: Page| Press::App(AppPress::Open(page));
        match self {
            Page_::Home => run.touch(&by_nav(Page::Device(faraday_device::Page::Home))),
            Page_::Wallets => run.touch(&by_nav(Page::Device(faraday_device::Page::WALLETS))),
            Page_::Vaults => run.touch(&by_nav(Page::Vaults(faraday_vaults::Page::Vaults))),
            Page_::Settings => run.touch(&settings_row()),
            Page_::Tools => open_tools(run),
            Page_::Check => go_to(run, faraday_device::Page::CHECK, faraday_home::Place::Check),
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

/// Invariant: With a key loaded, the session pane stands at one place, one width and the full height of the page area on Home, Check, Wallets, Vaults, Tools and Settings, at 1280 by 800 and at 1920 by 1080, and the Tools, Check and Settings controls stand to its right, not under it.
/// Regression: Each page placed the session pane its own way (Tools and Check stacked their tile under the card, Settings drew wider than Check, panes ended where their content did), so the panes moved on every change of page.
/// Owner: app
#[test]
fn the_session_pane_stands_in_one_place_on_every_menu_page() {
    for size in [(1280, 800, 160), (1920, 1080, 160)] {
        let mut run = super::with_typed_at(size, ORDINARY);
        run.paint();
        // With no vault file in Files Vaults is Make a new vault, which has no pane.
        let mut listed = super::key_typed_on(super::with_the_vault(size), ORDINARY);
        listed.paint();
        let mut seen: Vec<(String, (i32, i32, i32, i32))> = Vec::new();
        for page in PAGES {
            let run = if matches!(page, Page_::Vaults) {
                &mut listed
            } else {
                &mut run
            };
            page.open(run);
            seen.push((format!("{page:?} at {size:?}"), session_pane(run)));
        }
        let (name, first) = seen[0].clone();
        for (other, rect) in &seen {
            assert_eq!(
                *rect, first,
                "the session pane on {other} is where it is on {name}"
            );
        }
        let (left, right, top, bottom) = first;
        let (w, h) = (i32::from(run.size.0), i32::from(run.size.1));
        assert!(
            left > 0 && right < w,
            "{size:?}: the pane stands at the left: {first:?}"
        );
        assert!(
            bottom - top > h * 8 / 10,
            "{size:?}: the pane runs the page's height, not its content's: {first:?} of {h}"
        );
        for page in [Page_::Tools, Page_::Check, Page_::Settings] {
            page.open(&mut run);
            let hits = run.runtime.hits();
            let x = hits
                .iter()
                .filter(|h| page.holds(&h.press))
                .map(|h| h.rect.x)
                .min()
                .expect("the page draws a control");
            assert!(
                x > right,
                "{size:?}: {page:?}'s first control (x {x}) stands beside the session pane (to {right}), not under it"
            );
        }
    }
}

/// A point over the middle of the pane's controls, where a wheel turns the pane.
fn over_the_pane(run: &Run, page: Page_) -> Point {
    let hits = run.runtime.hits();
    let mine = || hits.iter().filter(|h| page.holds(&h.press));
    let left = mine().map(|h| h.rect.x).min().expect("a control");
    let right = mine().map(|h| h.rect.right()).max().expect("a control");
    Point {
        x: (left + right) / 2,
        y: i32::from(run.size.1) / 2,
    }
}

/// Where the pane's controls stand now, so a scrolled pane reads as different from itself.
fn spots(run: &Run, page: Page_) -> Vec<(i32, i32)> {
    let mut at: Vec<_> = run
        .runtime
        .hits()
        .iter()
        .filter(|h| page.holds(&h.press))
        .map(|h| (h.rect.x, h.rect.y))
        .collect();
    at.sort_unstable();
    at
}

/// The pane's left, right, top and bottom and its colour, read in the margin left of its
/// leftmost control.
fn page_pane(run: &Run, page: Page_) -> ((i32, i32, i32, i32), Rgb) {
    let hits = run.runtime.hits();
    let mine = || hits.iter().filter(|h| page.holds(&h.press));
    let first = mine().min_by_key(|h| h.rect.x).expect("a control");
    let probe = Point {
        x: first.rect.x - 2,
        y: first.rect.y + first.rect.h / 2,
    };
    let right = mine().map(|h| h.rect.right()).max().expect("a control") + 2;
    (
        pane_round(run, probe, right),
        pixel(run, (probe.x, probe.y)),
    )
}

/// The square patches at the four corners of the rectangle in a frame, `CORNER` pixels a side.
fn corners(
    (rgba, w): (&[u8], i32),
    (left, top, right, bottom): (i32, i32, i32, i32),
) -> [Vec<Rgb>; 4] {
    let patch = |x0: i32, y0: i32| {
        (0..CORNER)
            .flat_map(|dy| (0..CORNER).map(move |dx| (x0 + dx, y0 + dy)))
            .map(|(x, y)| {
                let i = ((y * w + x) * 4) as usize;
                [rgba[i], rgba[i + 1], rgba[i + 2]]
            })
            .collect::<Vec<_>>()
    };
    [
        patch(left, top),
        patch(right - CORNER + 1, top),
        patch(left, bottom - CORNER + 1),
        patch(right - CORNER + 1, bottom - CORNER + 1),
    ]
}

/// The wheel turned `times` notches over `at`, the glide after it let to end.
fn turn(run: &mut Run, at: Point, dy: i16, times: usize) {
    for _ in 0..times {
        run.input(Input::Wheel { at, dx: 0, dy });
        for _ in 0..4 {
            run.fixtures.advance(100);
            run.settle();
        }
    }
}

/// Invariant: At 1920 pixels wide the menu pane of Tools, of Check and of Settings keeps its four rounded corners at one place whether its content is at the top, in the middle or at the bottom, and the wheel over it scrolls what it holds.
/// Regression: The pane's surface was drawn inside the scrolled content, so once scrolled its top corners turned square and its bottom corners showed the scroll's fade, while unscrolled it looked right.
/// Owner: app
#[test]
fn a_scrolled_pane_keeps_its_four_rounded_corners() {
    // Each at a height where its content is longer than the pane (not so low that the rail replaces the sidebar).
    for (page, height) in [
        (Page_::Tools, 1080),
        (Page_::Check, 610),
        (Page_::Settings, 610),
    ] {
        let mut run = Run::start_at(1920, height, 160);
        run.paint();
        // Settings' controls stand in cards of their own, so the menu pane's rectangle is read
        // on Check, whose controls stand on the pane's own colour; it is the one place.
        let reading = if matches!(page, Page_::Settings) {
            Page_::Check
        } else {
            page
        };
        reading.open(&mut run);
        let ((left, right, top, bottom), ground) = page_pane(&run, reading);
        page.open(&mut run);
        run.rest();
        let at = over_the_pane(&run, page);
        let start = spots(&run, page);
        run.paint();
        let top_frame = run.last().to_vec();

        turn(&mut run, at, 10, 1);
        let middle = spots(&run, page);
        assert_ne!(
            middle, start,
            "{page:?}: the wheel scrolls the pane's content"
        );
        run.paint();
        let middle_frame = run.last().to_vec();

        turn(&mut run, at, 40, 60);
        assert_ne!(
            spots(&run, page),
            middle,
            "{page:?}: the content scrolls on to its end"
        );
        run.paint();
        let bottom_frame = run.last().to_vec();

        let rect = (left, top, right, bottom);
        let w = i32::from(run.size.0);
        let at_top = corners((&top_frame, w), rect);
        for (name, frame) in [("middle", &middle_frame), ("bottom", &bottom_frame)] {
            let got = corners((frame, w), rect);
            for (i, (a, b)) in at_top.iter().zip(got.iter()).enumerate() {
                assert_eq!(a, b, "{page:?}: the {name} frame's corner {i} is the top's");
            }
        }
        for (i, (x, y)) in [(left, top), (right, top), (left, bottom), (right, bottom)]
            .into_iter()
            .enumerate()
        {
            let j = ((y * w + x) * 4) as usize;
            let outer = [top_frame[j], top_frame[j + 1], top_frame[j + 2]];
            assert_ne!(outer, ground, "{page:?}: corner {i} is rounded");
        }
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
    for size in [(1280, 800), (1366, 768)] {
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
}
