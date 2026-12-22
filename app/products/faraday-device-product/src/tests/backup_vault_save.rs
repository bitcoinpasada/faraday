//! Back up's vault item and the passphrase line on its plan, by the presses a person makes: the
//! vault item's Save into writes what the plan wants into the open vault, and Add a passphrase
//! opens Make a new wallet on its key's passphrase.

#![cfg(test)]

use faraday_backup::Press as BackUp;
use faraday_backup::board::{BoardPress, Ready};
use faraday_create::Press as Create;
use faraday_pass_field::{Press as PassPress, Which};
use faraday_plan::Item;
use faraday_port::event::{Input, Key};
use faraday_present::{FlowPress, Pressed as _};
use faraday_strings::EN;
use faraday_vault_contents::Press as Contents;

use super::{
    ORDINARY, Run, back_up, back_up_continue, back_ups_plan_at, create_flow, has, key_typed_on,
    make_a_backup_plan, making_a_wallet_on, open_the_vault, shows, with_the_vault,
};
use crate::{AppPress, Press};

const WIDE: (u16, u16, u16) = (1366, 768, 96);

fn own(p: BackUp) -> Press {
    back_up(FlowPress::Own(p))
}

/// The test vault, open on Vaults' list, its Load sheet declined; then a key typed in, a wallet
/// made on it, and Back up's plan reached.
fn at_the_plan_with_a_vault_open() -> Run {
    at_the_plan_from(with_the_vault(WIDE))
}

/// [`at_the_plan_with_a_vault_open`] from `run`, started with the test vault in the session.
pub(super) fn at_the_plan_from(run: Run) -> Run {
    planned(making_a_wallet_on(key_typed_on(
        vault_unlocked(run),
        ORDINARY,
    )))
}

/// The test vault of `run` unlocked from Vaults' list, its Load sheet declined.
pub(super) fn vault_unlocked(mut run: Run) -> Run {
    run.touch(&Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    ))));
    run.rest();
    open_the_vault(&mut run);
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.rest();
    if run.draws_where(super::contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(super::contents(|c| matches!(c, Contents::LoadNotNow)));
        run.rest();
    }
    run
}

/// Make a new wallet's key chosen in `run`: the wallet made, and Back up's plan reached.
pub(super) fn planned(mut run: Run) -> Run {
    let forward = create_flow(FlowPress::continue_hit());
    for _ in 0..3 {
        run.scroll_to(&forward);
        run.touch(&forward);
        run.rest();
    }
    make_a_backup_plan(&mut run);
    assert!(
        has(&run, &back_up(FlowPress::ChoicesOpen)),
        "Back up's plan"
    );
    run
}

/// Invariant: A vault item of Back up's checklist names the open vault on its Save into, and the press writes what the plan wants into it: the item reads Done, Save into goes, and the key's row on Vaults reads "In a vault".
/// Regression: The vault item's Continue taking the step on with nothing written, or the save routed nowhere, so the checklist said done and the vault held nothing.
/// Owner: app
#[test]
fn save_into_writes_the_plans_things_into_the_open_vault() {
    let mut run = at_the_plan_with_a_vault_open();
    run.watch_text();
    let two_vaults = own(BackUp::Board(Box::new(BoardPress::Plan(Ready::TwoVaults))));
    run.scroll_to(&two_vaults);
    run.touch(&two_vaults);
    run.rest();
    run.scroll_to(&back_up_continue());
    run.touch(&back_up_continue());
    run.rest();
    // The items before the vault's, as a person does them: the templates printed, then the copy
    // checked by its words typed back.
    let forward = back_up_continue();
    run.touch(&own(BackUp::Open(Item::Templates)));
    run.rest();
    for _ in 0..2 {
        run.scroll_to(&forward);
        run.touch(&forward);
        run.rest();
    }
    run.typed(ORDINARY);
    run.input(Input::Key(Key::Enter));
    run.rest();
    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
    // The vault item's own action names the open vault.
    let lead = EN.item_action_save_into.trim_end_matches("{}");
    let saves = |run: &Run| {
        run.texts()
            .into_iter()
            .any(|t| t.strip_prefix(lead).is_some_and(|name| !name.is_empty()))
    };
    // The copy's Continue goes on to the next item; else its row is opened.
    let vault = own(BackUp::Open(Item::Vault(0)));
    if !saves(&run) {
        run.scroll_to(&vault);
        run.touch(&vault);
        run.rest();
    }
    let done = |run: &Run, n: &str| {
        let line = EN
            .backup_items_done
            .replacen("{}", n, 1)
            .replacen("{}", "7", 1);
        shows(run, &line)
    };
    assert!(saves(&run), "Save into names the vault: {:?}", run.texts());
    assert!(done(&run, "2"), "{:?}", run.texts());
    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
    assert!(!saves(&run), "Save into is gone: {:?}", run.texts());
    assert!(done(&run, "3"), "the vault item is done: {:?}", run.texts());
    run.touch(&Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    ))));
    run.rest();
    run.watch_text();
    assert!(
        shows(&run, EN.session_mark_in_a_vault),
        "the key is in the vault: {:?}",
        run.texts()
    );
}

/// Invariant: Back up's plan for a key with no passphrase says a passphrase kept apart is recommended and offers Add a passphrase; the press opens Make a new wallet on that key with two boxes, and the typed passphrase added makes a key with a passphrase and closes the boxes; the wallet made of that key says to back it up before it receives.
/// Regression: The line missing, the button routed nowhere, or Add taking the passphrase but leaving the slot on the key without one; or the wallet shows its addresses with the passphrase written nowhere.
/// Owner: app
#[test]
fn add_a_passphrase_on_the_plan_opens_create_and_adds_it() {
    let mut run = back_ups_plan_at(WIDE);
    run.watch_text();
    assert!(
        shows(&run, EN.plan_passphrase_apart),
        "the line: {:?}",
        run.texts()
    );
    run.touch(&own(BackUp::AddPassphrase));
    run.rest();
    run.watch_text();
    let boxes = |run: &Run| {
        [Which::First, Which::Again]
            .into_iter()
            .filter(|w| run.draws_where(pass_box(*w)))
            .count()
    };
    assert_eq!(boxes(&run), 2, "two pass boxes: {:?}", run.texts());
    // The key in the slot is a row under Keys in Your choices, by its fingerprint.
    let fingerprints = |run: &Run| -> Vec<String> {
        run.texts()
            .into_iter()
            .filter(|t| t.len() == 8 && t.chars().all(|c| c.is_ascii_hexdigit()))
            .collect()
    };
    let before = fingerprints(&run);
    assert!(!before.is_empty(), "the slot's key: {:?}", run.texts());
    for which in [Which::First, Which::Again] {
        run.touch_where(pass_box(which));
        run.typed("correct horse");
    }
    // Typed on a hardware keyboard, the passphrase is shown once before it is used.
    let add = create_flow(FlowPress::Own(Create::SlotPassAdd));
    run.touch(&add);
    run.rest();
    assert_eq!(boxes(&run), 2, "the eye is asked for: {:?}", run.texts());
    run.touch(&create_flow(FlowPress::Own(Create::SlotPass(
        PassPress::Eye,
    ))));
    run.rest();
    run.touch(&add);
    run.rest();
    run.watch_text();
    assert_eq!(boxes(&run), 0, "the boxes are gone: {:?}", run.texts());
    let after = fingerprints(&run);
    assert_ne!(before, after, "the slot reads another key");
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
    run.watch_text();
    assert!(shows(&run, EN.glance_back_up_before), "{:?}", run.texts());
}

fn pass_box(which: Which) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Create(FlowPress::Own(Create::SlotPass(
                    PassPress::Box(w)
                )))
            ))) if *w == which
        )
    }
}
