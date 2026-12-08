//! Where the guide opens: the key the app works out from the page on show
//! (`docs/GUIDE-IN-APP.md` sections 1.2, 1.3, 4.1 and 4.3).

use faraday_app_test::TestView;
use faraday_guide_sheet::Press as G;

use super::{ORDINARY, Run, Scripted, key_typed_on, on_home};
use crate::guide_key::guide_key;
use crate::{AppPress, Page, Press};

fn guide_open(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Guide(G::Open(_))))
    )
}

fn guide_close(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Guide(G::Close)))
    )
}

/// Every page of the app, by the variant that names it.
fn pages() -> Vec<Page> {
    use faraday_checks_area::Page as C;
    use faraday_device::Page as D;
    use faraday_keys_area::Page as K;
    use faraday_signing_area::Page as S;
    use faraday_tools_area::Page as T;
    use faraday_wallets_area::Page as W;
    let device = [
        D::Home,
        D::Keys(K::KeyGen),
        D::Keys(K::Randomness),
        D::Keys(K::Entry),
        D::Keys(K::KefTool),
        D::Keys(K::Bip85),
        D::Keys(K::Convert),
        D::Keys(K::Vanity),
        D::Wallets(W::WalletsStart),
        D::Wallets(W::Wallets),
        D::Wallets(W::Create),
        D::Wallets(W::Restore),
        D::Wallets(W::CoreWallet),
        D::Wallets(W::Explore),
        D::Wallets(W::CheckAddress),
        D::Wallets(W::Silent),
        D::Wallets(W::Backup),
        D::Wallets(W::BackupFlow),
        D::Wallets(W::Backups),
        D::Wallets(W::SpendBackup),
        D::Signing(S::Spend),
        D::Signing(S::Decode),
        D::Signing(S::NonceCheck),
        D::Signing(S::SignerCheck),
        D::Signing(S::Message),
        D::Signing(S::CheckMessage),
        D::Checks(C::Check),
        D::Checks(C::SeedCheck),
        D::Checks(C::MultisigCheck),
        D::Tools(T::Catalog),
        D::Tools(T::Tools),
        D::Tools(T::Lightning),
        D::Tools(T::Invoice),
        D::Tools(T::OtsCheck),
        D::Files(faraday_files_area::Page::Files),
    ];
    let mut pages: Vec<Page> = device.into_iter().map(Page::Device).collect();
    pages.extend([
        Page::Vaults(faraday_vaults::Page::Vaults),
        Page::Vaults(faraday_vaults::Page::CreateVault),
        Page::Vaults(faraday_vaults::Page::Unlock),
        Page::Vaults(faraday_vaults::Page::Contents),
        Page::Vaults(faraday_vaults::Page::Codes),
        Page::Settings(faraday_settings::Page::Settings),
        Page::Settings(faraday_settings::Page::SetTime),
    ]);
    pages
}

/// Invariant: Every page of the app opens the guide at a section that is written, never at a key the guide has no section for.
/// Regression: A page added or renamed with a key the guide does not hold, so the Guide button opened the contents (or an empty page) where the page's own section stands.
/// Owner: app
#[test]
fn every_page_names_a_section_the_guide_holds() {
    let view = TestView::device();
    let ctx = view.ctx();
    for page in pages() {
        let key = guide_key(page, &ctx.view);
        assert!(
            faraday_guide::guide_section(key).is_some(),
            "{key:?} has no section in the guide"
        );
    }
}

/// Invariant: A step or part the guide has no section for opens its place's lead section, and a place with no page opens the contents; the guide never opens empty.
/// Regression: The fallback missing, so a step with no section opened a page scrolled to nothing.
/// Owner: app
#[test]
fn a_part_without_a_section_falls_back_to_its_place_then_the_contents() {
    use faraday_device::frame::guide_resolve;
    assert_eq!(guide_resolve("create.kind"), "create.kind");
    assert_eq!(guide_resolve("create.no-such-step"), "create");
    assert_eq!(guide_resolve("no-such-place.part"), "");
}

/// Invariant: The Guide button on Home opens First start while nothing is loaded and Home's own page once a key is loaded.
/// Regression: The button opening Home's page for a bare session (the first start never shown), or First start staying after a key is loaded.
/// Owner: app
#[test]
fn the_guide_on_home_opens_first_start_until_something_is_loaded() {
    // The page's title is drawn on its own line; the contents' group heading is not on Home's
    // page, so the title stands for the page.
    let first_start = |run: &Run| run.texts().iter().any(|t| t == "First start");
    let home_page = |run: &Run| run.draws_where(guide_close) && !first_start(run);
    let mut run = Run::start_at(1920, 1080, 160);
    run.watch_text();
    run.touch_where(guide_open);
    run.rest();
    assert!(
        first_start(&run),
        "First start on a bare Home: {:?}",
        run.texts()
    );
    run.touch_where(guide_close);

    let mut run = key_typed_on(Run::start_at(1920, 1080, 160), ORDINARY);
    run.watch_text();
    on_home(&mut run);
    run.rest();
    run.touch_where(guide_open);
    run.rest();
    assert!(home_page(&run), "Home's page with a key loaded");
    assert!(!first_start(&run));
}

/// Invariant: Where the window has a rail or a sidebar it carries a second Guide button besides the bar's, and its press opens the guide as the bar's does.
/// Regression: The rail and sidebar without a Guide entry, so the guide's button stood only on the bar.
/// Owner: app
#[test]
fn the_rail_carries_a_guide_that_opens_the_guide() {
    let mut run = Run::start_at(1280, 800, 160);
    let mut rects: Vec<_> = run
        .runtime
        .hits()
        .iter()
        .filter(|h| guide_open(&h.press))
        .map(|h| h.rect)
        .collect();
    rects.sort_by_key(|r| r.x);
    assert!(rects.len() >= 2, "the bar's button and the rail's");
    let rail = rects[0];
    let at = faraday_port::values::Point {
        x: rail.x + rail.w / 2,
        y: rail.y + rail.h / 2,
    };
    run.fixtures.input(&[Scripted::Touch(at)]);
    run.settle();
    let shown = |run: &Run| {
        run.draws_where(guide_close)
            || run.sheets() == 1
            || run.draws_where(|p| {
                matches!(
                    p,
                    Press::App(AppPress::Device(faraday_device::Press::Guide(
                        G::Expand | G::Dismiss
                    )))
                )
            })
    };
    assert!(shown(&run), "the guide is open");
}
