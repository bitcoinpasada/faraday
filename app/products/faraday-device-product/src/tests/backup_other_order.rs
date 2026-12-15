//! Back up's Save into, pressed while a vault opened since keeps the wallet's plan for the other
//! key order (`docs/BACKUP-FLOW.md` §10.2).

#![cfg(test)]

use faraday_backup::Press as BackUp;
use faraday_backup::board::{BoardPress, Ready};
use faraday_plan::Item;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_vault_contents::Press as Contents;

use super::backup_flow_way_in::drawn;
use super::coins_moved::{on_testnet, the_card_from_the_vault, wallets};
use super::{Run, back_up, back_up_continue, contents, go_to, open_the_vault, with_vaults_given};
use crate::{AppPress, Press};

fn own(p: BackUp) -> Press {
    back_up(FlowPress::Own(p))
}

fn forward(run: &mut Run) {
    let forward = back_up_continue();
    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
}

/// The checklist of the swapped wallet's plan, its templates printed and its words typed back,
/// made while no open vault kept a plan for it.
fn past_the_copy() -> Run {
    let [wallet, plan] = faraday_testkit::other_order_vaults().unwrap_or_default();
    let mut run = on_testnet(
        with_vaults_given(
            vec![("wallet.kdbx", wallet), ("plan.kdbx", plan)],
            (1366, 768, 96),
            None,
        ),
        Some([7; 32]),
    );
    the_card_from_the_vault(&mut run);
    let begin = wallets(|w| {
        matches!(
            w,
            faraday_wallets::Press::Act {
                act: faraday_wallets::Act::BackUp,
                ..
            }
        )
    });
    run.wheel_until(&begin, 40);
    run.touch_where(begin);
    run.rest();
    let ready = own(BackUp::Board(Box::new(BoardPress::Plan(
        Ready::PaperAndVault,
    ))));
    run.scroll_to(&ready);
    run.touch(&ready);
    run.rest();
    forward(&mut run);
    run.touch(&own(BackUp::Open(Item::Templates)));
    run.rest();
    forward(&mut run);
    forward(&mut run);
    run.typed(faraday_testkit::test_seeds()[0].words);
    run.input(Input::Key(Key::Enter));
    run.rest();
    run
}

/// Invariant: With the checklist made, a vault opened that keeps the wallet's plan for the other key order refuses the vault item's Save into: pressed or by Enter, the reason is drawn and the item stays to do.
/// Regression: The save went on into the open vault beside a shares plan kept for the other key order, so the wallet had two plan records that disagree (main 4911dc5c9).
/// Owner: app
#[test]
fn save_into_is_refused_over_a_plan_of_the_other_key_order() {
    let mut run = past_the_copy();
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
    if run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
        run.rest();
    }
    go_to(
        &mut run,
        faraday_device::Page::Wallets(faraday_wallets_area::Page::Backup),
        faraday_home::Place::Wallets,
    );
    run.rest();
    let vault = own(BackUp::Open(Item::Vault(0)));
    run.scroll_to(&vault);
    run.touch(&vault);
    run.rest();
    let lead = EN.item_action_save_into.trim_end_matches("{}");
    let to_do = |run: &Run| run.texts().iter().any(|t| t.starts_with(lead));
    assert!(to_do(&run), "Save into: {:?}", run.texts());
    assert!(
        drawn(&run, EN.plan_store_other_key_order),
        "the reason is drawn: {:?}",
        run.texts()
    );
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(to_do(&run), "Enter saved nothing: {:?}", run.texts());
    let save = back_up_continue();
    if super::has(&run, &save) {
        run.touch(&save);
        run.rest();
    }
    assert!(
        to_do(&run) && drawn(&run, EN.plan_store_other_key_order),
        "the press saved nothing: {:?}",
        run.texts()
    );
}
