//! Make a new wallet's Vault question with nothing loaded: Open a vault on a stick, driven by
//! drawn presses through the vault owner's pages and back.

use faraday_create::{NewKind, Press as C};
use faraday_port::event::Input;
use faraday_present::Pressed as _;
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

/// Invariant: With a locked vault among the session's files, the question where a key comes from offers Unlock on it by name; left with Cancel or unlocked there with its passphrase, Make a new wallet's Keys card comes back by itself; once unlocked it offers the vault's keys in place of its Unlock, and one pressed is loaded.
/// Regression: The Keys card named no locked vault, so a key kept in one was reached only by leaving the wallet being made; or the person was left on the vault's page, the wallet being made out of sight.
/// Owner: app
#[test]
fn a_locked_vault_is_unlocked_from_a_slot_and_its_keys_stand_there() {
    let unlock = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Create(faraday_present::FlowPress::Own(
                    C::UnlockVault(_)
                ))
            )))
        )
    };
    let vaults_key = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Create(faraday_present::FlowPress::Own(C::SlotVault(
                    0,
                    _
                )))
            )))
        )
    };
    let mut run = with_the_vault((1280, 800, 160));
    run.watch_text();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    for press in [C::Vault(V::No), C::Kind(NewKind::Multi.index())] {
        run.touch(&create_press(press));
        run.rest();
    }
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
    run.scroll_where(unlock);
    assert!(
        run.texts().iter().any(|t| t.starts_with("Unlock ")),
        "the vault is named: {:?}",
        run.texts()
    );
    let create = faraday_create::ANCHORS[0];
    run.touch_where(unlock);
    run.rest();
    assert_ne!(run.page(), (create.scope, create.n), "Unlock is up");
    run.input(Input::Back);
    run.rest();
    assert_eq!(run.page(), (create.scope, create.n), "Keys is back");
    run.scroll_where(unlock);
    run.touch_where(unlock);
    run.rest();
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
    assert_eq!(run.page(), (create.scope, create.n), "Keys is back");
    run.scroll_where(vaults_key);
    assert!(
        !run.runtime.hits().iter().any(|h| unlock(&h.press)),
        "an open vault is not offered to unlock"
    );
    run.touch_where(vaults_key);
    run.rest();
    // The vault's key is one of the published samples, which Mainnet does not keep: its sheet
    // names the key the press loaded.
    assert!(
        run.texts().iter().any(|t| t == "9a6a2580"),
        "the vault's key is loaded for the slot: {:?}",
        run.texts()
    );
}

/// Invariant: A vault unlocked on the way to a key leaves its page off the way: Forward opens nothing over the question that asked for it.
/// Regression: The Unlock gone to on the way stayed on the trail, so the mouse's forward button opened it again with no vault to unlock (main 3f3b64116)
/// Owner: app
#[test]
fn an_unlock_made_on_the_way_is_not_opened_again_by_forward() {
    let mut run = with_the_vault((1280, 800, 160));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    for press in [C::Vault(V::No), C::Kind(NewKind::Multi.index())] {
        run.touch(&create_press(press));
        run.rest();
    }
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Create(faraday_present::FlowPress::Own(
                    C::UnlockVault(_)
                ))
            )))
        )
    });
    run.rest();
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
    let create = faraday_create::ANCHORS[0];
    assert_eq!(run.page(), (create.scope, create.n), "Keys is back");
    run.input(Input::Forward);
    run.rest();
    assert_eq!(run.page(), (create.scope, create.n), "nothing to open");
}
