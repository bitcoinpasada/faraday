//! Tools' Secure Boot keys tile in Faraday Demo, which runs in Practice: the backup flow it opens
//! on the device is never shown (BACKUP-FLOW §5), and Practice's refusal says why.

use super::Run;
use crate::Press;

fn is_tools(p: &Press) -> bool {
    use faraday_device::{Page, Press as D};
    use faraday_online::Press as O;
    matches!(
        p,
        Press::App(O::Open(faraday_online::Page::Device(Page::Tools(
            faraday_tools_area::Page::Catalog
        )))) | Press::App(O::Device(D::Home(faraday_home::Press::Place(
            faraday_home::Place::Tools
        ))))
    )
}

/// Invariant: In Faraday Demo, which runs in Practice, Tools' Secure Boot keys tile opens no backup flow and says that Practice makes no such key.
/// Regression: The Demo showed the backup flow of Secure Boot keys, which it never makes, or the tile did nothing and said nothing.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn the_secure_boot_keys_tile_opens_no_flow_in_the_demo() {
    let mut run = Run::start();
    run.touch_where(&is_tools);
    let tile = Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(faraday_kernel::Tool::SecureBoot),
    )));
    // Down the long page until the tile stands whole, clear of the window's foot (600 high),
    // where a touch does not reach it.
    for _ in 0..80 {
        let whole = run
            .runtime
            .hits()
            .iter()
            .find(|h| h.press == tile)
            .is_some_and(|h| h.rect.h >= 40 && h.rect.y + h.rect.h < 600);
        if whole {
            break;
        }
        run.input(faraday_port::event::Input::Wheel {
            at: faraday_port::values::Point { x: 600, y: 320 },
            dx: 0,
            dy: 40,
        });
        for _ in 0..4 {
            run.fixtures.advance(100);
            run.settle();
        }
    }
    run.runtime.record_ink(true);
    run.touch(&tile);
    let flow = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::BackupFlow,
    ));
    assert_ne!(run.page(), (flow.scope, flow.n), "no backup flow opens");
    let texts = faraday_app_test::ink_texts(run.runtime.seen().ink);
    assert!(
        texts
            .iter()
            .any(|t| t.contains(faraday_strings::EN.practice_refused)),
        "Practice's refusal is said: {texts:?}"
    );
}
