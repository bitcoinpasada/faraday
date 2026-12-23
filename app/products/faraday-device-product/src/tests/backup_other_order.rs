//! Back up's Save into, pressed while a vault opened since keeps the wallet's plan for the other
//! key order (`docs/BACKUP-FLOW.md` §10.2).
//!
//! The walk opens two vaults over three processes, so it takes over a second.

#![cfg(test)]

use faraday_backup::Press as BackUp;
use faraday_backup::board::{BoardPress, Ready};
use faraday_plan::Item;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_vault_contents::Press as Contents;

use super::coins_moved::{on_testnet, the_card_from_the_vault, wallets};
use super::{Run, back_up, back_up_continue, contents, go_to, with_vaults_given};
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
            vec![("plan.kdbx", plan), ("wallet.kdbx", wallet)],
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
    templates_and_copy(&mut run);
    run
}

/// The checklist's templates printed, and test key 1's words typed back on its copy.
pub(super) fn templates_and_copy(run: &mut Run) {
    run.touch(&own(BackUp::Open(Item::Templates)));
    run.rest();
    forward(run);
    forward(run);
    run.typed(faraday_testkit::test_seeds()[0].words);
    run.input(Input::Key(Key::Enter));
    run.rest();
    forward(run);
}

/// Whether the reason is drawn at the step's foot, which this small panel keeps under the list of
/// items: wheeled down to, then back to the head.
fn says_why(run: &mut Run) -> bool {
    let at = run.over_the_page(240, 320);
    let mut says = false;
    for _ in 0..48 {
        run.input(Input::Wheel { at, dx: 0, dy: 40 });
        run.rest();
        says |= run
            .texts()
            .join(" ")
            .contains(EN.plan_store_other_key_order);
    }
    for _ in 0..48 {
        run.input(Input::Wheel { at, dx: 0, dy: -40 });
    }
    run.rest();
    says
}

/// Invariant: With the checklist made, a vault opened that keeps the wallet's plan for the other key order refuses the vault item's Save into: pressed or by Enter, the reason is drawn at the step's foot and the item stays to do.
/// Regression: The save went on into the open vault beside a shares plan kept for the other key order, so the wallet had two plan records that disagree (main 4911dc5c9).
/// Owner: app
#[test]
fn save_into_is_refused_over_a_plan_of_the_other_key_order() {
    let mut run = past_the_copy();
    run.touch(&Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    ))));
    run.rest();
    // The first vault's contents, as they were left: back to the list.
    if run.draws_where(contents(|c| matches!(c, Contents::Back))) {
        run.touch_where(contents(|c| matches!(c, Contents::Back)));
        run.rest();
    }
    // The vault still locked: the one with no Lock on its card.
    use faraday_vault_list::Press as List;
    let listed = |run: &Run| -> Vec<List> {
        run.runtime
            .hits()
            .iter()
            .filter_map(|h| match &h.press {
                Press::Vaults(faraday_vaults::Press::List(l)) => Some(l.clone()),
                _ => None,
            })
            .collect()
    };
    let all = listed(&run);
    let plan = all
        .iter()
        .find(|l| matches!(l, List::Open(f) if !all.iter().any(|o| matches!(o, List::Lock(g) if g == f))))
        .map(|l| Press::Vaults(faraday_vaults::Press::List(l.clone())))
        .expect("the plan's vault is listed");
    run.touch(&plan);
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
    // Wallets stands where it was left: on Back up's checklist.
    go_to(
        &mut run,
        faraday_device::Page::Wallets(faraday_wallets_area::Page::WalletsStart),
        faraday_home::Place::Wallets,
    );
    run.rest();
    let lead = EN.item_action_save_into.trim_end_matches("{}");
    let to_do = |run: &Run| run.texts().iter().any(|t| t.starts_with(lead));
    if !to_do(&run) {
        let vault = own(BackUp::Open(Item::Vault(0)));
        assert!(
            super::has(&run, &vault),
            "the vault item: {:?}",
            run.texts()
        );
        run.scroll_to(&vault);
        run.touch(&vault);
        run.rest();
    }
    assert!(to_do(&run), "Save into: {:?}", run.texts());
    assert!(!says_why(&mut run), "nothing is refused before a press");
    // The press, then Enter: each is refused with the reason, and the item stays to do.
    run.touch(&back_up_continue());
    run.rest();
    assert!(to_do(&run), "the press saved nothing: {:?}", run.texts());
    assert!(says_why(&mut run), "the press says why");
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(to_do(&run), "Enter saved nothing: {:?}", run.texts());
    assert!(says_why(&mut run), "Enter says why");
}
