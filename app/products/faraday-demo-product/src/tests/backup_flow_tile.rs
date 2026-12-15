//! Tools' Secure Boot keys tile in Faraday Demo, which runs in Practice: the tile is not dimmed
//! and opens the backup flow, whose Make alone Practice refuses (DEMO §4, FLOWS).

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

/// Invariant: In Faraday Demo, which runs in Practice, Tools' Secure Boot keys tile opens the backup flow, refused at no gate: Practice refuses only its Make.
/// Regression: Practice refused the tile itself, so the Demo never showed the screen DEMO §4 opens with only its Make dimmed.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn the_secure_boot_keys_tile_opens_the_flow_in_the_demo() {
    let mut run = Run::start();
    run.touch_where(&is_tools);
    let tile = Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(faraday_kernel::Tool::SecureBoot),
    )));
    // Down the long page until the tile stands whole, clear of the window's foot (600 high), where
    // the centre of a tile partly below it, and so the touch, is off the screen; the page still
    // glides, so the run rests before the touch.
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
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
    run.runtime.record_ink(true);
    run.touch(&tile);
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
    let flow = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::BackupFlow,
    ));
    assert_eq!(run.page(), (flow.scope, flow.n), "the backup flow opens");
    let texts = faraday_app_test::ink_texts(run.runtime.seen().ink);
    assert!(
        texts
            .iter()
            .any(|t| t.contains(faraday_strings::EN.backup_flow_card_where)),
        "the flow stands on Where: {texts:?}"
    );
    assert!(
        !texts
            .iter()
            .any(|t| t.contains(faraday_strings::EN.practice_refused)),
        "no refusal at the tile: {texts:?}"
    );
}

/// Invariant: In Faraday Demo, Back from a GPG key's flow a lock brought back, with nothing before it in the new process, leaves for Tools, where these flows begin.
/// Regression: After the lock, the flow opened over the Home the restart starts on, so its Back led to Home, not Tools (main aedbdbd62).
/// Owner: app
#[test]
fn back_from_a_flow_brought_back_by_a_lock_lands_on_tools_in_the_demo() {
    let mut run = Run::start_carrying(Some(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: Vec::new(),
        kept: vec![faraday_backup_flow::test_support::kept_gpg_at_vaults(2)],
    }));
    let flow = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::BackupFlow,
    ));
    assert_eq!(run.page(), (flow.scope, flow.n), "the kept flow opens");
    for _ in 0..8 {
        if run.page() != (flow.scope, flow.n) {
            break;
        }
        run.input(faraday_port::event::Input::Back);
        for _ in 0..4 {
            run.fixtures.advance(100);
            run.settle();
        }
    }
    let on_tools = run.runtime.hits().iter().any(|h| {
        matches!(
            h.press,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
                faraday_tools_area::Press::Catalog(_)
            )))
        )
    });
    assert!(on_tools, "Back leaves to Tools");
}
