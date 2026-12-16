//! Make a new wallet's first question, the Vault (F351 point 10), driven by drawn presses alone:
//! with nothing loaded, and with a key loaded, where a vault on a stick brings the warning.

use faraday_create::{NewKind, Press as C, Step};
use faraday_present::FlowPress as F;
use faraday_present::Pressed as _;
use faraday_present::vault_first::VaultPress as V;

use super::{ORDINARY, Run, create_flow, create_press, has, shows, with_typed_at};
use crate::{AppPress, Press};

const WIDE: (u16, u16, u16) = (1280, 800, 160);
const SMALL: (u16, u16, u16) = (480, 640, 286);

/// Make a new wallet opened by Home's tile, at rest.
pub(super) fn make(run: &mut Run) {
    let make = Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    )));
    if !has(run, &make) {
        run.touch(&Press::App(AppPress::Open(crate::Page::Device(
            faraday_device::Page::Home,
        ))));
    }
    run.touch(&make);
    run.rest();
    run.watch_text();
}

fn vault(p: V) -> Press {
    create_press(C::Vault(p))
}

fn kind() -> Press {
    create_press(C::Kind(NewKind::NativeSegwit.index()))
}

/// Invariant: With nothing loaded, Make a new wallet opens on the Vault question, its answers drawn (Open a vault on a stick and No) and no Kind; No moves on to Kind, and Back from Kind returns to the question.
/// Regression: Make a new wallet opens on Kind with no way to name a vault already on a stick before keys are loaded (F351 point 10).
/// Owner: app
#[test]
fn make_a_new_wallet_opens_on_the_vault_question() {
    let mut run = Run::start_at(SMALL.0, SMALL.1, SMALL.2);
    make(&mut run);
    assert!(has(&run, &vault(V::Stick)), "Open a vault on a stick");
    assert!(has(&run, &vault(V::No)), "No");
    assert!(!has(&run, &kind()), "Kind waits for the Vault question");
    run.touch(&vault(V::No));
    run.rest();
    assert!(has(&run, &kind()), "No opens Kind");
    run.touch_where(|p| p.kind() == "faraday-present.Back" || *p == Press::App(AppPress::Back));
    run.rest();
    assert!(has(&run, &vault(V::No)), "Back returns to the question");
}

/// Invariant: With a key loaded, Open a vault on a stick shows the warning in place of the question: Continue without it and Lock and start again are drawn, No is not; Lock and start again, not built, leaves the warning standing; Continue without it moves on to Kind, and the Vault row stands in Your choices.
/// Regression: With a key in memory the flow offers to read a vault's stick, or leaves the person no way on but Cancel, or the answer is not a row of Your choices (F351 point 10).
/// Owner: app
#[test]
fn with_a_key_loaded_a_vault_on_a_stick_brings_the_warning() {
    let mut run = with_typed_at(WIDE, ORDINARY);
    make(&mut run);
    run.touch(&vault(V::Stick));
    run.rest();
    assert!(has(&run, &vault(V::Without)), "Continue without it");
    assert!(has(&run, &vault(V::LockAgain)), "Lock and start again");
    assert!(!has(&run, &vault(V::No)), "the question's own answers go");
    assert!(shows(&run, faraday_strings::EN.vault_first_without));
    run.touch(&vault(V::LockAgain));
    run.rest();
    assert!(
        has(&run, &vault(V::Without)),
        "the warning stands: the lock is not built"
    );
    run.touch(&vault(V::Without));
    run.rest();
    assert!(has(&run, &kind()), "Continue without it opens Kind");
    assert!(
        has(&run, &create_flow(F::Open(Step::Vault))),
        "the Vault row stands in Your choices"
    );
}
