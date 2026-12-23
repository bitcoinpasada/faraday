//! Restore's first question, the Vault (F351 point 11), and its Keys taking a loaded seed from
//! the pick in Your choices, driven by drawn presses alone.

use faraday_present::FlowPress;
use faraday_present::vault_first::VaultPress as V;
use faraday_restore::{Fingerprint, Press as R, Step};
use faraday_strings::EN;

use super::restore_slot::{onward, opened, restore, words_way};
use super::{ORDINARY, Run, has, shows, with_typed_at};
use crate::{AppPress, Press};

const WIDE: (u16, u16, u16) = (1280, 800, 160);
const SMALL: (u16, u16, u16) = (480, 640, 286);

/// A press of Restore's container: a row of Your choices.
pub(super) fn restore_flow(p: FlowPress<Step, R>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Restore(p),
    )))
}

/// Invariant: Restore opens on the Vault question, its answers drawn (Open a vault on a stick and No) and no Kind; No moves on to Kind.
/// Regression: Restore opens on Kind with no way to name a vault already on a stick before seeds are loaded (F351 point 11).
/// Owner: app
#[test]
fn restore_opens_on_the_vault_question() {
    let mut run = Run::start_at(SMALL.0, SMALL.1, SMALL.2);
    run.watch_text();
    opened(&mut run);
    assert!(shows(&run, EN.vault_first_question), "{:?}", run.texts());
    assert!(
        has(&run, &restore(R::Vault(V::Stick))),
        "Open a vault on a stick"
    );
    let no = restore(R::Vault(V::No));
    assert!(has(&run, &no), "No");
    assert!(
        !has(&run, &restore(R::Kind(0))),
        "Kind waits for the question"
    );
    run.touch(&no);
    run.rest();
    assert!(has(&run, &restore(R::Kind(0))), "No opens Kind");
}

/// Invariant: On a wide window with a seed loaded, Restore's Keys asks "Where does Key 1 come from?" in Your choices over the seed, whose row fills the slot; Make the wallet then makes it, Check showing its first addresses; the Vault row stands in Your choices.
/// Regression: A seed already loaded had to be typed again for Restore's slot, as the card offered only the ways in (F351).
/// Owner: app
#[test]
fn a_loaded_seed_is_picked_for_restores_slot() {
    let mut run = with_typed_at(WIDE, ORDINARY);
    run.watch_text();
    opened(&mut run);
    run.touch(&restore(R::Vault(V::No)));
    run.rest();
    assert!(
        has(&run, &restore_flow(FlowPress::Open(Step::Vault))),
        "the Vault row stands in Your choices"
    );
    run.touch(&restore(R::Kind(0)));
    run.rest();
    run.touch(&restore(R::Seeds));
    run.rest();
    assert!(
        shows(&run, "Where does Key 1 come from?"),
        "{:?}",
        run.texts()
    );
    // The seed of `ORDINARY`, by its fingerprint.
    let held = restore(R::Loaded(Fingerprint([0xbf, 0x45, 0x9b, 0x98])));
    assert!(has(&run, &held), "the loaded seed is offered for the slot");
    run.touch(&held);
    run.rest();
    assert!(!has(&run, &words_way()), "the slot is filled");
    onward(&mut run);
    assert!(
        run.texts().iter().any(|t| t == EN.restore_first_addresses),
        "Check shows the wallet's first addresses"
    );
}
