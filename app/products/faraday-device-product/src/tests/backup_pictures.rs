//! Back up's split sheets and public files as pictures, and the account key files, by the presses a
//! person makes, for a 2-of-3 whose plan a vault kept (`docs/WALLETS.md` §13).

#![cfg(test)]

use faraday_backup::Press as BackUp;
use faraday_plan::Item;
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::backup_files_make::kept_names;
use super::backup_flow_way_in::drawn;
use super::backup_seed_files::begin_back_up;
use super::coins_moved::{on_testnet, the_card_from_the_vault};
use super::{Run, back_up, back_up_continue, has, with_a_vault_given};

fn forward(run: &mut Run) {
    let forward = back_up_continue();
    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
}

/// Invariant: On the device, Make them on a split plan's sheets puts each share's picture beside its sheet and its text, and on its public files, with the QR picture chosen, puts the multisig config's and BIP 129 record's pictures with no text beside them, and the loaded key's account key and signed key record; both items are then done and the plan reaches Lock and write, which keeps every file for the sticks.
/// Regression: The checklist made text files only: no picture of a form chosen or of a share was drawn, and no account key file was made.
/// Owner: app
#[test]
fn the_shares_and_the_chosen_form_go_out_as_pictures_with_the_account_keys() {
    let mut run = on_testnet(
        with_a_vault_given(
            faraday_testkit::shares_plan_vault().unwrap_or_default(),
            (1366, 768, 96),
            None,
        ),
        Some([7; 32]),
    );
    the_card_from_the_vault(&mut run);
    begin_back_up(&mut run);
    for item in [Item::Sheets, Item::PublicFiles] {
        let row = back_up(FlowPress::Own(BackUp::Open(item)));
        assert!(has(&run, &row), "{item:?} is listed: {:?}", run.texts());
        run.scroll_to(&row);
        run.touch(&row);
        run.rest();
        assert!(
            drawn(&run, EN.item_action_make_them),
            "Make them: {:?}",
            run.texts()
        );
        forward(&mut run);
        assert!(
            !drawn(&run, EN.item_action_make_them),
            "the item is done: {:?}",
            run.texts()
        );
    }
    for _ in 0..8 {
        if drawn(&run, EN.backup_flow_lock_and_write) {
            break;
        }
        forward(&mut run);
    }
    assert!(
        drawn(&run, EN.backup_flow_lock_and_write),
        "Write to sticks: {:?}",
        run.texts()
    );
    forward(&mut run);
    let names = kept_names(&run);
    let kept = |n: &str| names.iter().any(|x| x == n);
    for k in 1..=3 {
        for end in ["pdf", "txt", "png"] {
            assert!(
                kept(&format!("savings-share-{k}-of-3.{end}")),
                "share {k}'s {end}: {names:?}"
            );
        }
    }
    for what in ["multisig-config", "bsms"] {
        assert!(kept(&format!("savings-{what}.png")), "{what}: {names:?}");
        assert!(!kept(&format!("savings-{what}.txt")), "{what}: {names:?}");
    }
    let keys: Vec<&String> = names.iter().filter(|n| n.starts_with("xpub-")).collect();
    assert_eq!(keys.len(), 2, "the one loaded key's two files: {names:?}");
    assert!(keys.iter().any(|n| n.ends_with("-bsms.txt")), "{names:?}");
}
