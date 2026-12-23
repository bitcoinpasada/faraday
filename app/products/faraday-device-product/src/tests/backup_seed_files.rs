//! Back up's seeds' files and public files, by the presses a person makes, for a plan a vault
//! kept from before the places kept files (`docs/WALLETS.md` §13, `docs/BACKUP-FLOW.md` §10.2):
//! the seed's **Make** offers its words file on the Secret out sheet, whose hold puts it in the
//! Outbox; the public files' **Make them** puts the software's files there; and the plan reaches
//! Write to sticks' Lock and write, which keeps them for the sticks.
//!
//! Each walk opens a vault and goes through the whole app, so each takes over a second.

#![cfg(test)]

use faraday_backup::Press as BackUp;
use faraday_plan::Item;
use faraday_port::event::{Input, Key};
use faraday_port::storage::Carry;
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::backup_files_make::kept_names;
use super::backup_flow_way_in::{after_the_lock, backup_flow_page, drawn, kept_by, lock_now};
use super::backup_key_sticks::the_kept_file;
use super::backup_sticks_read_back::{put_in_after_another, sticks_put_in, with_sticks_out};
use super::coins_moved::{on_testnet, the_card_from_the_vault, wallets};
use super::public_files::{open_sheet_of_the_card, sheet};
use super::{Run, back_up, back_up_continue, go_to, has, with_a_vault_given};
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

fn secrets(p: faraday_secrets::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Secrets(p)))
}

/// The Spending wallet's card, from the vault that keeps its plan, and its Back up begun there:
/// the board of the kept plan, then its checklist.
fn at_the_checklist() -> Run {
    let mut run = on_testnet(
        with_a_vault_given(
            faraday_testkit::files_plan_vault().unwrap_or_default(),
            (1366, 768, 96),
            None,
        ),
        Some([7; 32]),
    );
    the_card_from_the_vault(&mut run);
    begin_back_up(&mut run);
    run
}

/// Back up begun from the wallet's card, past the board of the kept plan to its checklist.
pub(super) fn begin_back_up(run: &mut Run) {
    let back_up = wallets(|w| {
        matches!(
            w,
            faraday_wallets::Press::Act {
                act: faraday_wallets::Act::BackUp,
                ..
            }
        )
    });
    run.wheel_until(&back_up, 40);
    run.touch_where(back_up);
    run.rest();
    // The board of the kept plan: Make the checklist.
    forward(run);
}

/// Invariant: On the device, a plan kept by a vault with the seed's words file and the public files on the stick of files lists both on Back up's checklist; the seeds' Make opens the Secret out sheet with the seed's warning, which Escape puts away with nothing made, whose Save without encryption and hold put the words file in the Outbox, say that it waits for the stick unprotected and mark the item done; Make them marks the public files done; the plan then reaches Write to sticks, whose Lock and write keeps both for the sticks, and the sticks written hold them whole, the seed's words in the one and the picture on another; at Done none of its files waits for a stick, and the lock after it keeps nothing of the words file.
/// Regression: The seeds' files had no Make and never read done, so a plan holding them never reached Lock and write; then the words file, once written, stayed in the Outbox over every later lock.
/// Owner: app
#[test]
fn a_plan_with_seed_files_and_public_files_reaches_lock_and_write() {
    let mut run = at_the_checklist();
    let seeds = own(BackUp::Open(Item::SeedFiles));
    assert!(
        has(&run, &seeds),
        "the seeds' files item: {:?}",
        run.texts()
    );
    assert!(
        drawn(&run, EN.item_title_not_made),
        "its row says Not made: {:?}",
        run.texts()
    );
    run.scroll_to(&seeds);
    run.touch(&seeds);
    run.rest();
    assert!(
        drawn(&run, EN.item_action_make),
        "its Make: {:?}",
        run.texts()
    );
    // Make: the seed's file on the Secret out sheet. Escape puts it away, nothing made.
    forward(&mut run);
    assert!(
        drawn(&run, EN.secrets_seed_warning),
        "the sheet says what the seed gives: {:?}",
        run.texts()
    );
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert!(
        !drawn(&run, EN.secrets_seed_warning) && drawn(&run, EN.item_action_make),
        "the sheet is put away and the item is still to make: {:?}",
        run.texts()
    );
    // Make again.
    forward(&mut run);
    assert!(
        drawn(&run, EN.secrets_seed_warning),
        "Make opens the sheet again: {:?}",
        run.texts()
    );
    let unprotected = secrets(faraday_secrets::Press::Unprotected);
    run.scroll_to(&unprotected);
    run.touch(&unprotected);
    run.rest();
    run.hold(&secrets(faraday_secrets::Press::Hold));
    assert!(
        !drawn(&run, EN.item_action_make) && drawn(&run, EN.item_action_continue),
        "the item is done: {:?}",
        run.texts()
    );
    // And where the secret went is told.
    let told = run.texts().join(" ");
    assert!(
        told.contains("-words.txt waits for the stick, unprotected"),
        "{told}"
    );
    // On to the public files: Make them, then each item left settled.
    forward(&mut run);
    assert!(
        drawn(&run, EN.item_action_make_them),
        "the public files' Make them: {:?}",
        run.texts()
    );
    for _ in 0..6 {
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
    assert!(
        names.iter().any(|n| n.ends_with("-words.txt")),
        "the seed's words file waits for the stick: {names:?}"
    );
    // The plan's form is the QR picture: the descriptor goes as it, with no text file beside it.
    assert!(
        names.iter().any(|n| n == "spending-descriptor.png")
            && !names.iter().any(|n| n == "spending-descriptor.txt"),
        "and the descriptor's picture: {names:?}"
    );
    let next = after_the_lock(&run);
    assert_eq!(next.page(), backup_flow_page(), "the backup flow opens");
    // The sticks written: the seed's file and the public files, never on one stick.
    let (_kit, mut next) = sticks_put_in(&run, &["stick", "stick2", "stick3"]);
    let (words_on, words) = the_kept_file(&run, &next, "-words.txt");
    let said = String::from_utf8(words.clone()).expect("a text file");
    let seed = faraday_testkit::test_seeds()[0].words;
    assert!(said.contains(seed), "the seed's words are in its file");
    let (picture_on, _) = the_kept_file(&run, &next, "-descriptor.png");
    assert_ne!(words_on, picture_on, "never on one stick");
    // Done, then locked again: nothing the lock keeps is the seed's file or says its hash, and of
    // the plan's files none waits For the stick (the vault is on no stick of this plan).
    if !drawn(&next, EN.backup_flow_done_button) {
        super::backup_flow_make::forward(&mut next);
    }
    assert!(
        drawn(&next, EN.backup_flow_done_button),
        "{:?}",
        next.texts()
    );
    lock_now(&mut next);
    let kept = kept_by(&next);
    assert_eq!(kept_names(&next), ["test.kdbx"]);
    let hash = faraday_crypto::sha256(&words);
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    for (name, bytes) in kept.inbox.iter().chain(&kept.kept) {
        let says = |what: &[u8]| bytes.expose().windows(what.len()).any(|w| w == what);
        assert!(
            !says(&words) && !says(&hash) && !says(hex.as_bytes()),
            "{name:?} keeps something of the seed's file"
        );
    }
}

/// Invariant: the seed's words file offered on the Secret out sheet, its key's words already in the open vault, reads "In" the vault by name and offers no way to save them there again, on the sheet or on the hold that follows; the way out unprotected stays.
/// Regression: the sheet offered Put it in a vault whatever the vault held, so a press on it was refused as already held (main 04fe34ba7, 0cd32bb13).
/// Owner: app
#[test]
fn a_seed_the_vault_holds_is_not_offered_to_it_again() {
    let mut run = at_the_checklist();
    let seeds = own(BackUp::Open(Item::SeedFiles));
    run.scroll_to(&seeds);
    run.touch(&seeds);
    run.rest();
    forward(&mut run);
    assert!(drawn(&run, EN.secrets_seed_warning), "{:?}", run.texts());
    let held = faraday_strings::fill(EN.secret_out_in_vault, &["Files vault"]);
    assert!(drawn(&run, &held), "{:?}", run.texts());
    let save = secrets(faraday_secrets::Press::Vault);
    assert!(!has(&run, &save), "{:?}", run.texts());
    let unprotected = secrets(faraday_secrets::Press::Unprotected);
    run.scroll_to(&unprotected);
    run.touch(&unprotected);
    run.rest();
    assert!(has(&run, &secrets(faraday_secrets::Press::Hold)));
    assert!(!has(&run, &save), "{:?}", run.texts());
}

/// After the lock, the vault unlocked again from Vaults and what it holds loaded; Back on the
/// wallet's backup flow, which Wallets opens on, to Wallets start, and the wallet's card.
pub(super) fn the_card_past_the_flow(run: &mut Run) {
    run.touch(&Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    ))));
    run.rest();
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::List(
                faraday_vault_list::Press::Open(_)
            ))
        )
    });
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    // A vault of one wallet and its seeds loads them with nothing asked.
    run.rest();
    let start = faraday_device::Page::Wallets(faraday_wallets_area::Page::WalletsStart);
    go_to(run, start, faraday_home::Place::Wallets);
    run.rest();
    run.touch(&Press::App(AppPress::Device(
        faraday_device::Press::Wallets(faraday_wallets_area::Press::BackupFlow(FlowPress::Back)),
    )));
    run.rest();
    go_to(run, start, faraday_home::Place::Wallets);
    run.rest();
    run.touch_where(wallets(|w| matches!(w, faraday_wallets::Press::Open(_))));
    run.rest();
}

/// Lock and write pressed on the files plan's checklist, the seed's words file held for and the public
/// files made.
fn locked_with_the_files() -> Run {
    let mut run = at_the_checklist();
    let seeds = own(BackUp::Open(Item::SeedFiles));
    run.scroll_to(&seeds);
    run.touch(&seeds);
    run.rest();
    forward(&mut run);
    let unprotected = secrets(faraday_secrets::Press::Unprotected);
    run.scroll_to(&unprotected);
    run.touch(&unprotected);
    run.rest();
    run.hold(&secrets(faraday_secrets::Press::Hold));
    for _ in 0..8 {
        if drawn(&run, EN.backup_flow_lock_and_write) {
            break;
        }
        forward(&mut run);
    }
    forward(&mut run);
    run
}

/// Invariant: After Write to sticks' Lock and write, the vault unlocked again and Back up begun on the wallet once more, the seeds' files and the public files the lock kept for the sticks read done: neither offers its Make again.
/// Regression: The wallet's backup flow carried the person's marks across the lock but not the items done by their files, so coming back to Back up showed the public files to make again.
/// Owner: app
#[test]
fn the_files_items_stay_done_across_the_lock() {
    let run = locked_with_the_files();
    let mut next = after_the_lock(&run);
    the_card_past_the_flow(&mut next);
    begin_back_up(&mut next);
    let open = own(BackUp::Open(Item::SeedFiles));
    next.scroll_to(&open);
    next.touch(&open);
    next.rest();
    assert!(
        drawn(&next, EN.item_action_continue) && !drawn(&next, EN.item_action_make),
        "the seeds' files are done: {:?}",
        next.texts()
    );
    // Continue: on to the public files, done too.
    forward(&mut next);
    assert!(
        drawn(&next, EN.item_title_the_public)
            && drawn(&next, EN.item_action_continue)
            && !drawn(&next, EN.item_action_make_them),
        "the public files are done: {:?}",
        next.texts()
    );
}

/// What the lock after it keeps, once the vault of `carry` is unlocked and the descriptor's picture made
/// again on the wallet's Public files. No stick is taken while a vault is open.
fn with_the_picture_made_again(carry: Carry) -> Carry {
    let (_kit, mut next) = with_sticks_out(carry, &["stick"]);
    the_card_past_the_flow(&mut next);
    open_sheet_of_the_card(&mut next);
    let png = sheet(faraday_public_files::Press::Png(
        faraday_public_files::CodeRow::File(faraday_public_files::PublicFile::Descriptor),
    ));
    next.scroll_where(&png);
    next.touch_where(&png);
    next.rest();
    next.touch_where(sheet(faraday_public_files::Press::Close));
    next.rest();
    lock_now(&mut next);
    kept_by(&next)
}

/// The hash the backup flow keeps of the plan's file `name`, of these `bytes`, made another one: the
/// file made again is then other bytes than the plan's, as another version of Faraday may make it.
fn as_another_was_handed_over(carry: &mut Carry, name: &str, bytes: &[u8]) {
    let hex = |sha: [u8; 32]| sha.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let line = |sha| format!("wpub\t{name}\t{}\n", hex(sha));
    let (was, now) = (line(faraday_crypto::sha256(bytes)), line([7; 32]));
    let says = |b: &faraday_port::bytes::Bytes| {
        let mut parts = b.expose().windows(was.len());
        parts.position(|w| w == was.as_bytes())
    };
    let kept = carry.kept.iter_mut().find_map(|(_, b)| Some((says(b)?, b)));
    let (at, record) = kept.expect("the flow keeps the file's hash");
    let mut text = record.expose().clone();
    text[at..at + now.len()].copy_from_slice(now.as_bytes());
    *record = faraday_port::bytes::Bytes::new(text);
}

/// Invariant: Another file under a public file's name after Lock and write is written to no stick; the picture made again on the wallet's Public files, once its vault is unlocked, is the plan's own from then on, whatever its bytes were at Lock and write, and is written after the next lock.
/// Regression: The name alone was asked, so any file under it was written as the plan's and the backup read done; refused with no way to make the plan's file again, the backup could not be finished.
/// Owner: app
#[test]
fn a_public_file_replaced_after_the_lock_is_made_again() {
    const PICTURE: &str = "spending-descriptor.png";
    let run = locked_with_the_files();
    let sticks = ["stick", "stick2", "stick3"];
    for (other_handed, again) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut carry = kept_by(&run);
        let picture = carry.outbox.iter_mut().find(|(n, _)| n.as_str() == PICTURE);
        let picture = picture.expect("the picture waits for the stick");
        let made = picture.1.expose().clone();
        if other_handed {
            as_another_was_handed_over(&mut carry, PICTURE, &made);
        } else {
            // The same picture still, with a byte after it.
            picture.1 = faraday_port::bytes::Bytes::new([&made[..], &[0]].concat());
        }
        if again {
            carry = with_the_picture_made_again(carry);
        }
        let (_kit, mut next) = with_sticks_out(carry, &sticks);
        put_in_after_another(&mut next, &sticks);
        let written = next.fixtures.written().iter();
        let on: Vec<_> = written
            .filter(|(_, n, _)| n.as_str() == PICTURE)
            .map(|(id, n, _)| next.fixtures.on_stick(id, n.as_str()))
            .collect();
        let want = again.then_some(Some(&made[..]));
        assert!(
            on.iter().copied().eq(want),
            "{other_handed} {again}: {:?}",
            next.texts()
        );
    }
}
