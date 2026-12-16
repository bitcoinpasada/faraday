//! The navigation at the left rests flat on the window's own surface: no shadow over the page
//! beside it, in every scheme, and a flow's card is the one raised thing (F353, F331).

use faraday_kernel::settings::Contrast;
use faraday_port::values::Point;
use faraday_present::Pressed as _;

use super::{
    AppPress, Press, Run, chose_appearance, first_appearance, picture, settings_page, settings_row,
};

/// The picture's pixel at (x, y), on a display 1366 wide.
fn pixel(rgba: &[u8], (x, y): (usize, usize)) -> [u8; 3] {
    let i = (y * 1366 + x) * 4;
    [rgba[i], rgba[i + 1], rgba[i + 2]]
}

/// How many of the columns at row `y`, from the window's left edge to just past the sidebar's
/// (144 pixels here; the page's own cards start further right), are not the page's colour (taken
/// far to the right, low on the window).
fn columns_off_the_page(px: &[u8], y: usize) -> usize {
    let page = pixel(px, (1360, 760));
    (0..150).filter(|&x| pixel(px, (x, y)) != page).count()
}

/// Invariant: On the wide window the sidebar rests flat on the page's own surface: below its tabs, from the window's edge past the sidebar's, nothing but its edge line differs from the page, in Light, Dark and High contrast.
/// Regression: The sidebar raised at level 1 with a shadow over the page beside it, on a fill apart from the page's.
/// Owner: app
#[test]
fn the_sidebar_sits_flat_in_light_dark_and_high_contrast() {
    let mut pages = Vec::new();
    for (dark, contrast) in [
        (false, Contrast::Standard),
        (true, Contrast::Standard),
        (false, Contrast::High),
        (true, Contrast::High),
    ] {
        let mut run = Run::start_at(1366, 768, 96);
        run.touch(&settings_row());
        assert_eq!(run.page(), settings_page());
        // One choice at a time, as the page offers them.
        let mut a = first_appearance();
        if dark {
            a.dark = true;
            chose_appearance(&mut run, a);
        }
        if contrast != Contrast::Standard {
            a.contrast = contrast;
            chose_appearance(&mut run, a);
        }
        let px = picture(&mut run);
        pages.push(pixel(&px, (1360, 760)));
        // Low on the window, under the tabs and Scan, above the lock tag's row.
        let off = columns_off_the_page(&px, 600);
        assert!(
            off <= 2,
            "dark {dark}, {contrast:?}: {off} columns left of the page differ from it"
        );
    }
    // The schemes were really drawn: Dark's page is not Light's.
    assert_ne!(pages[0], pages[1]);
}

/// Invariant: Entering a flow from Home on the wide window raises the flow's card at level 3 while the sidebar stays flat; leaving by Back leaves the sidebar flat.
/// Regression: The card drawn flat, or the sidebar shadowed on Home, in the flow or after it.
/// Owner: app
#[test]
fn a_flow_raises_its_card_and_the_sidebar_stays_flat() {
    let mut run = Run::start_at(1366, 768, 96);
    let page = (1360, 760);
    let flat = |run: &mut Run| {
        let px = picture(run);
        // The columns just past the sidebar, low where only the page stands, are the page's, and
        // so is the sidebar's own fill but for its edge line.
        (144..150).all(|x| pixel(&px, (x, 740)) == pixel(&px, page))
            && columns_off_the_page(&px, 600) <= 2
    };
    assert!(flat(&mut run), "Home's sidebar casts no shadow");
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    let px = picture(&mut run);
    assert!(flat(&mut run), "the sidebar is flat in a flow");
    // The card's shadow falls above its top, darker than the card's fill and the page, read at a
    // column right of every word and control.
    let fill = pixel(&px, (1200, 100))[1];
    let page_ground = pixel(&px, page)[1];
    assert!(
        (40..100).any(|y| pixel(&px, (1200, y))[1] < fill.min(page_ground)),
        "the card casts a shadow"
    );
    // The flow's own Back, at the foot of its card.
    let rect = run
        .runtime
        .hits()
        .iter()
        .find(|h| h.press.kind() == "faraday-present.Back")
        .map(|h| h.rect)
        .expect("the flow's Back");
    let at = Point {
        x: rect.x + rect.w / 2,
        y: rect.y + rect.h / 2,
    };
    run.fixtures.input(&[super::Scripted::Touch(at)]);
    run.settle();
    assert!(flat(&mut run), "the sidebar is flat after Back");
}
