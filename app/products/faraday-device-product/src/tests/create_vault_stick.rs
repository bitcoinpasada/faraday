//! Make a new wallet's Vault question with nothing loaded: Open a vault on a stick, driven by
//! drawn presses through the vault owner's pages and back.

use faraday_create::{NewKind, Press as C};
use faraday_port::event::Input;
use faraday_present::vault_first::VaultPress as V;

use super::{Press, Run, create_press, has, open_the_vault, vaults_list_page, with_the_vault};
use crate::AppPress;

/// The question's answer that names a vault open in Faraday, where it is drawn.
fn open_vault(run: &Run) -> Option<Press> {
    run.runtime
        .hits()
        .iter()
        .map(|h| h.press.clone())
        .find(|p| {
            matches!(
                p,
                Press::App(AppPress::Device(faraday_device::Press::Wallets(
                    faraday_wallets_area::Press::Create(faraday_present::FlowPress::Own(C::Vault(
                        V::Open(_)
                    )))
                )))
            )
        })
}

/// Invariant: With nothing loaded, Make a new wallet's Open a vault on a stick shows Vaults; the vault unlocked there with its passphrase, Back comes back to the question, which offers that vault as an answer, and the answer moves on to Kind.
/// Regression: The press was refused as not built, so a vault on a stick could be named for a new wallet only by leaving the flow before it was begun (main's Use a vault I already have).
/// Owner: app
#[test]
fn a_vault_on_a_stick_is_opened_from_the_question_and_answers_it() {
    let mut run = with_the_vault((1280, 800, 160));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    assert!(open_vault(&run).is_none(), "no vault is open yet");
    run.touch(&create_press(C::Vault(V::Stick)));
    run.rest();
    assert_eq!(run.page(), vaults_list_page());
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
    for _ in 0..4 {
        if has(&run, &create_press(C::Vault(V::No))) {
            break;
        }
        run.input(Input::Back);
        run.rest();
    }
    let vault = open_vault(&run).expect("the question offers the vault opened");
    run.touch(&vault);
    run.rest();
    assert!(
        has(&run, &create_press(C::Kind(NewKind::Multi.index()))),
        "the answer moves on to Kind"
    );
}
