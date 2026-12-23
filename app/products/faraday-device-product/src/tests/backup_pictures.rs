//! Back up's split sheets and public files as pictures, and the account key files, by the presses a
//! person makes, for a 2-of-3 whose plan a vault kept (`docs/WALLETS.md` §13), read off the stick.
//!
//! The walk goes over three processes and draws every picture, so it takes over a second.

#![cfg(test)]

use faraday_fixture_adapters::Scripted;
use faraday_port::storage::StickId;
use faraday_strings::EN;
use faraday_text::Text;

use super::backup_flow_make::forward_press;
use super::backup_flow_way_in::drawn;
use super::backup_key_sticks::the_kept_file;
use super::backup_other_order::templates_and_copy;
use super::backup_seed_files::begin_back_up;
use super::backup_sticks_read_back::{sticks_put_in, written_names};
use super::coins_moved::{on_testnet, the_card_from_the_vault};
use super::secure_boot_keys::reads;
use super::{Run, back_up_continue, with_a_vault_given};

fn forward(run: &mut Run) {
    let forward = back_up_continue();
    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
}

/// Invariant: On the device, Make them on a split plan's sheets puts each share's picture beside its sheet and its text, and on its public files, with the QR picture chosen, puts the multisig config's and BIP 129 record's pictures with no text beside them, and the loaded key's account key and signed key record; both items are then done, the plan reaches Lock and write, and its one stick, once written, holds every one of those files whole.
/// Regression: The checklist made text files only: no picture of a form chosen or of a share was drawn, and no account key file was made; or the files were made and kept, and no stick was given one.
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
    templates_and_copy(&mut run);
    // The shares are the next item, then the public files.
    for title in [EN.item_title_the_shares, EN.item_title_the_public] {
        assert!(drawn(&run, title), "{title}: {:?}", run.texts());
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
        // Continue: on to the next item.
        forward(&mut run);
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
    // The one stick the plan has, the stick of files, holds every file as the lock kept it.
    let (_kit, mut next) = sticks_put_in(&run, &["one"]);
    let on = |end: &str| the_kept_file(&run, &next, end);
    for k in 1..=3 {
        for end in ["pdf", "txt", "png"] {
            let _ = on(&format!("savings-share-{k}-of-3.{end}"));
        }
    }
    for picture in ["savings-multisig-config.png", "savings-bsms.png"] {
        let _ = on(picture);
    }
    // The one loaded key's account key and its signed record; no text beside the pictures.
    let names = written_names(&next).concat();
    let keys: Vec<_> = names.iter().filter(|n| n.starts_with("xpub-")).collect();
    assert_eq!(keys.len(), 2, "{names:?}");
    assert!(keys.iter().any(|n| n.ends_with("-bsms.txt")), "{names:?}");
    assert_eq!(names.len(), 13, "and nothing else: {names:?}");
    // Pulled, the backup is done.
    let stick = StickId(Text::of("one"));
    next.fixtures.input(&[Scripted::Stick(stick, false)]);
    next.settle();
    next.rest();
    if !reads(&mut next, EN.backup_flow_done_button) {
        next.touch(&forward_press());
        next.rest();
    }
    assert!(
        reads(&mut next, EN.backup_flow_done_button),
        "every stick is written: {:?}",
        next.texts()
    );
}
