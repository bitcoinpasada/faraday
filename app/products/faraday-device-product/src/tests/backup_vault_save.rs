//! The passphrase line on Back up's plan, by the presses a person makes: Add a passphrase opens
//! Make a new wallet on its key's passphrase. And the walk to that plan with a vault open.
//!
//! The walk makes a wallet through the whole app, so it takes over a second.

#![cfg(test)]

use faraday_backup::Press as BackUp;
use faraday_create::Press as Create;
use faraday_pass_field::{Press as PassPress, Which};
use faraday_present::{FlowPress, Pressed as _};
use faraday_strings::EN;
use faraday_vault_contents::Press as Contents;

use super::{
    ORDINARY, Run, back_up, back_ups_plan_at, create_flow, has, key_typed_on, make_a_backup_plan,
    making_a_wallet_on, open_the_vault, shows,
};
use crate::{AppPress, Press};

const WIDE: (u16, u16, u16) = (1366, 768, 96);

fn own(p: BackUp) -> Press {
    back_up(FlowPress::Own(p))
}

/// The vault in `run`'s session unlocked, its Load sheet declined; then a key typed in, a wallet made
/// on it, and Back up's plan reached.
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
