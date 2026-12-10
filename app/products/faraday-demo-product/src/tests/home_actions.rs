//! Home's first actions in Faraday Demo on the wide layout (`docs/HOME.md` §5): the four pills
//! stand in the menu pane and Tips opens the guide at its Tips page.

use super::Run;
use crate::Press;

fn home(press: faraday_home::Press) -> Press {
    Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
        press,
    )))
}

/// Invariant: In Faraday Demo's wide Home the first actions stand in the menu pane under the top bar, and Tips opens the guide at its Tips page.
/// Regression: The Demo's frame went on carrying the first actions in its bar, or Tips opened nothing in the Demo.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn the_demos_first_actions_stand_in_the_menu_pane_and_tips_opens_its_page() {
    let mut run = Run::start_at(1920, 1080, 160);
    run.runtime.record_ink(true);
    let field = run
        .runtime
        .hits()
        .iter()
        .find(|h| {
            h.press
                == Press::App(faraday_online::Press::Device(faraday_device::Press::Find(
                    faraday_present::SearchPress::Focus,
                )))
        })
        .map(|h| h.rect.y + h.rect.h)
        .expect("the search is drawn in the bar");
    for press in [
        faraday_home::Press::Make,
        faraday_home::Press::Restore,
        faraday_home::Press::Tips,
    ] {
        let at = run
            .runtime
            .hits()
            .iter()
            .find(|h| h.press == home(press.clone()))
            .map(|h| h.rect.y)
            .expect("the pill is drawn");
        assert!(at >= field, "a first action in the top bar");
    }
    run.touch(&home(faraday_home::Press::Tips));
    for _ in 0..5 {
        run.fixtures.advance(100);
        run.settle();
    }
    let texts = faraday_app_test::ink_texts(run.runtime.seen().ink);
    assert!(
        texts.iter().any(|t| t == "Emergency power off"),
        "the Tips page is shown: {texts:?}"
    );
}
