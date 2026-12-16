//! Save into on a vault item of Back up for a key that is a BIP-85 child: what the vault keeps of
//! its origin is asked, by the presses a person makes.

#![cfg(test)]

use faraday_backup::board::{BoardPress, Ready};
use faraday_backup::{KeepPress, Press as BackUp};
use faraday_bip85::Press as Child;
use faraday_create::Press as Create;
use faraday_keys_area::Press as KeysPress;
use faraday_plan::Item;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_vault_contents::Press as Contents;

use super::backup_vault_save::vault_unlocked;
use super::{
    ORDINARY, Run, at_child_value, back_up, back_up_continue, contents, key_typed_on, keys_press,
    open_keys_page, with_the_vault,
};
use crate::{AppPress, Press};

fn own(p: BackUp) -> Press {
    back_up(FlowPress::Own(p))
}

fn child(p: Child) -> impl Fn(&Press) -> bool {
    keys_press(move |k| matches!(k, KeysPress::Bip85(FlowPress::Own(c)) if *c == p))
}

/// The words of the first 24-word child of [`ORDINARY`].
fn child_words() -> String {
    let c = faraday_app_test::test_compute();
    let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
    keys.add_words(c, ORDINARY, "parent", None).expect("a key");
    let child = keys
        .bip85_child(
            c,
            0,
            faraday_keys::bip85::App::Words(24),
            0,
            faraday_keys::Reveal::Bip85Child,
        )
        .expect("a child");
    child.as_str().to_owned()
}

/// Save into pressed on the vault item of Back up's checklist, for a wallet made on a key recorded as a child of
/// [`ORDINARY`], with the test vault open.
fn at_the_childs_save_into() -> Run {
    let mut run = key_typed_on(vault_unlocked(with_the_vault((1600, 1100, 160))), ORDINARY);
    open_keys_page(&mut run, faraday_kernel::Tool::Bip85);
    at_child_value(&mut run, 0);
    for p in [Child::Load, Child::Record(true), Child::Wallet] {
        run.touch_where(child(p));
        run.rest();
    }
    // Make a new wallet stands on its keys, the child in the slot: it says the key is a child once.
    run.watch_text();
    let forward = super::create_flow(FlowPress::continue_hit());
    let noticed = super::create_press(Create::NoticeOk);
    for _ in 0..3 {
        for p in [&noticed, &forward] {
            if run.draws_where(|d| d == p) {
                run.scroll_to(p);
                run.touch(p);
                run.rest();
            }
        }
    }
    super::make_a_backup_plan(&mut run);
    let two_vaults = own(BackUp::Board(Box::new(BoardPress::Plan(Ready::TwoVaults))));
    let forward = back_up_continue();
    for p in [&two_vaults, &forward] {
        run.scroll_to(p);
        run.touch(p);
        run.rest();
    }
    assert!(
        super::has(&run, &own(BackUp::Open(Item::Templates))),
        "{:?}",
        run.texts()
    );
    run.touch(&own(BackUp::Open(Item::Templates)));
    run.rest();
    for _ in 0..2 {
        run.scroll_to(&forward);
        run.touch(&forward);
        run.rest();
    }
    run.typed(&child_words());
    run.input(Input::Key(Key::Enter));
    run.rest();
    // The copy checked, its Continue opens the vault's item, whose Continue is Save into.
    for _ in 0..2 {
        run.scroll_to(&forward);
        run.touch(&forward);
        run.rest();
    }
    run
}

/// Invariant: Save into on a vault item whose seed is a BIP-85 child asks first what the vault keeps; Escape puts the question away with nothing saved; its Save with the origin unticked saves the key, whose page in the vault then offers no origin to take off.
/// Regression: The origin went into the vault with the seed and the person never asked, so a vault meant to hold one key named the key it came from.
/// Owner: app
#[test]
fn save_into_asks_before_a_child_seeds_origin_goes_into_a_vault() {
    let mut run = at_the_childs_save_into();
    let forward = back_up_continue();
    let tick = own(BackUp::Keep(KeepPress::Tick(0, 0)));
    let save = own(BackUp::Keep(KeepPress::Save));
    assert!(
        run.draws_where(|p| *p == tick),
        "the question: {:?}",
        run.texts()
    );
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert!(!run.draws_where(|p| *p == save), "put away");

    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
    run.touch(&tick);
    run.touch(&save);
    run.rest();
    assert!(!run.draws_where(|p| *p == save), "answered");

    run.touch(&Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    ))));
    run.rest();
    super::open_the_vault(&mut run);
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::Kind(0))));
    run.rest();
    // The vault's own key is first; the one saved is after it.
    run.touch_where(contents(|c| matches!(c, Contents::Item(n) if *n > 0)));
    run.rest();
    assert!(
        run.draws_where(contents(|c| matches!(c, Contents::ItemBack))),
        "the key's page: {:?}",
        run.texts()
    );
    assert!(
        !run.draws_where(contents(|c| matches!(c, Contents::TrimAsk(_)))),
        "its origin stayed out: {:?}",
        run.texts()
    );
}
