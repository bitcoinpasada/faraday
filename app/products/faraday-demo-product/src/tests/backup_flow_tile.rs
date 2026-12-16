//! Tools' Secure Boot keys tile in Faraday Demo, which runs in Practice: the tile is not dimmed
//! and opens the backup flow, whose Make alone Practice refuses (DEMO §4, FLOWS).

#![cfg(test)]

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

/// Invariant: In Faraday Demo, at the Make card with the vault open, Enter in the owner's field makes no GPG key and no Secure Boot keys, as Make's button makes none: no time is asked for and the card says Not made, not that it is making one.
/// Regression: Practice refused Make's button only; Enter made a GPG key, and left the Secure Boot keys' card waiting for keys that never came.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
fn enter_makes_no_key_in_the_demo() {
    use super::messages_samples::texts;
    use faraday_backup_flow::{Entry, Press as B, test_support as kept};
    use faraday_fixture_adapters::Scripted;
    use faraday_port::bytes::Bytes;
    use faraday_port::event::{Input, Key};
    use faraday_present::FlowPress;
    use faraday_strings::EN;
    use faraday_text::Text;

    let own = |is: fn(&B) -> bool| {
        move |p: &Press| {
            matches!(p, Press::App(faraday_online::Press::Device(
                faraday_device::Press::Wallets(faraday_wallets_area::Press::BackupFlow(
                    FlowPress::Own(b),
                )),
            )) if is(b))
        }
    };
    let on = |p: &Press| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(
                faraday_device::Press::Wallets(faraday_wallets_area::Press::BackupFlow(
                    FlowPress::Forward(_),
                ))
            ))
        )
    };
    let typed = |run: &mut Run, text: &str| {
        run.fixtures.input(&[Scripted::Text(Text::of(text))]);
        run.settle();
    };
    for flow in [kept::kept_gpg_at_vaults(1), kept::kept_secure_boot_in(1)] {
        let mut run = Run::start_carrying(Some(faraday_port::storage::Carry {
            inbox: Vec::new(),
            outbox: vec![(
                Text::of("test.kdbx"),
                Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
            )],
            kept: vec![flow],
        }));
        run.touch_where(&own(|b| matches!(b, B::UseFile(0, _))));
        typed(&mut run, "test vault");
        run.touch_where(&own(|b| matches!(b, B::Unlock(0))));
        run.touch_where(&on);
        let name = own(|b| matches!(b, B::Entry(Entry::Name) | B::EntryAt(Entry::Name, _)));
        run.touch_where(&name);
        typed(&mut run, "Demo owner");
        run.runtime.record_ink(true);
        run.input(Input::Key(Key::Enter));
        let flow = faraday_device::anchor(faraday_device::Page::Wallets(
            faraday_wallets_area::Page::BackupFlow,
        ));
        assert_eq!(run.page(), (flow.scope, flow.n), "no time is asked for");
        let lines = texts(&run);
        let says = |line: &str| lines.iter().any(|t| t == line);
        assert!(
            says(EN.backup_flow_not_made) && !says(EN.backup_flow_making),
            "no key is made, and none is waited for: {lines:?}"
        );
    }
}
