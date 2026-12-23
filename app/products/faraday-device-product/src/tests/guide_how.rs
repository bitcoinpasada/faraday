//! The guide's Cryptography tab: how Faraday does what the page on show does
//! (`docs/CRYPTO-LEARN.md` section 9.2).

use faraday_guide_sheet::Press as G;

use super::Run;
use crate::{AppPress, Press};

fn guide(is: impl Fn(&G) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Guide(g))) if is(g)
        )
    }
}

/// The guide opened with the bar's ?, whole.
fn open_guide(run: &mut Run) {
    run.touch_where(guide(|g| matches!(g, G::Open(_))));
    run.rest();
    if run.draws_where(guide(|g| matches!(g, G::Expand))) {
        run.touch_where(guide(|g| matches!(g, G::Expand)));
        run.rest();
    }
}

/// Invariant: On a page that works cryptography the guide has the Cryptography tab, whose press shows the blocks of that page's actions with the running build before the code they name; on Tools, which works none itself, the guide has no such tab.
/// Regression: The device told the guide no page's name and no build, so the tab was built and offered nowhere.
/// Owner: app
#[test]
fn the_guide_tells_how_faraday_does_what_the_page_does() {
    let mut run = Run::start();
    run.watch_text();
    super::go_to(
        &mut run,
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_home::Place::Tools,
    );
    run.rest();
    open_guide(&mut run);
    assert!(run.draws_where(guide(|g| matches!(g, G::Close))));
    assert!(
        !run.draws_where(guide(|g| *g == G::TabHow)),
        "the Tools page: {:?}",
        run.texts()
    );
    run.touch_where(guide(|g| matches!(g, G::Close)));
    run.rest();
    run.open_tool(faraday_kernel::Tool::LightningNode);
    run.rest();
    open_guide(&mut run);
    run.touch_where(guide(|g| *g == G::TabHow));
    run.rest();
    let block = faraday_guide::how::for_screen("faraday-lightning")
        .into_iter()
        .next()
        .expect("Lightning's page has a block");
    let build = faraday_settings::version_label();
    // The tab is long: read down until both are seen.
    let (mut named, mut built) = (false, false);
    run.down_the_page(40, |run| {
        let shown = run.texts();
        named |= shown.iter().any(|l| l.contains(block.name));
        built |= shown.iter().any(|l| l.contains(&build));
        named && built
    });
    assert!(named, "{}: {:?}", block.name, run.texts());
    assert!(built, "{build}: {:?}", run.texts());
}
