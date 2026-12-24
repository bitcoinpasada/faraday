//! What crosses a lock, run whole by drawn presses: a change of mode the person chose says all that
//! it wipes and keeps nothing but the mode, a plain Lock keeps the files and seals the vault, and an
//! empty session's move to another network keeps everything (05 §7.3, `docs/MODES.md` §2).
//!
//! A test here can take over a second in a debug build: it starts the whole app and works out a
//! vault's key.

use faraday_files_area::{FilesPress, Offer};
use faraday_kernel::session::Going;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Input, Key};
use faraday_port::storage::{Carry, Files};
use faraday_present::{Pressed as _, SessionPress};
use faraday_runtime::{Phase, Workers};
use faraday_strings::{EN, fill};
use faraday_text::Text;
use faraday_vault_contents::Press as Contents;

use super::backup_flow_made::{KINDS, ready, until};
use super::backup_flow_make::forward;
use super::backup_flow_way_in::{
    after_the_lock, backup_flow_page, drawn, kept_by, started_from, started_given,
};
use super::card_ways::{carded_at_decode, way_pressed};
use super::decode_ways::{TALL, with_inbox};
use super::inbox_loader::{go, kit, on_files, pulled};
use super::lock_truth::{idle_for, press_lock};
use super::restore_load_wallet::{
    DESCRIPTION, TESTNET, on_the_descriptions_slots, restore, restore_page,
};
use super::restore_slot::onward;
use super::vaults_marks::to_vaults;
use super::{
    ORDINARY, ORDINARY_TOO, Run, changing_the_vault, contents, files_press, go_to, has,
    key_typed_on, lock_sheet, open_the_vault, session_press,
};
use crate::{AppPress, Page, Press};

fn power(p: faraday_power::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Power(p)))
}

fn file(name: &str, bytes: &[u8]) -> (Text, Bytes) {
    (Text::of(name), Bytes::new(bytes.to_vec()))
}

fn names(files: &Files) -> Vec<&str> {
    files.iter().map(|(name, _)| name.as_str()).collect()
}

/// A device with a wallet's description from the stick (a lock keeps it: it holds no secret), a
/// file for it beside the test vault's, and that vault open with a change the lock has the
/// randomness to seal.
fn with_files_and_a_changed_vault() -> Run {
    let vault = faraday_testkit::test_vault().unwrap_or_default();
    let carry = Carry {
        inbox: vec![file("testnet.txt", TESTNET.as_bytes())],
        outbox: vec![file("test.kdbx", &vault), file("other.txt", b"another")],
        kept: Vec::new(),
    };
    let mut run = started_given(carry, Some([7; 32]));
    let home = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
    if has(&run, &home) {
        run.touch(&home);
        run.rest();
    }
    let vaults = Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    )));
    run.scroll_to(&vaults);
    run.touch(&vaults);
    changing_the_vault(run)
}

/// A key typed in and saved into the one open vault by its contents' Add: nothing seals it.
fn a_key_saved(run: Run, words: &str) -> Run {
    let mut run = key_typed_on(run, words);
    to_vaults(&mut run);
    open_the_vault(&mut run);
    run.rest();
    for press in [
        (|c: &Contents| matches!(c, Contents::Add)) as fn(&Contents) -> bool,
        |c| matches!(c, Contents::SaveKey(_, _, false)),
    ] {
        run.scroll_where(contents(press));
        run.touch_where(contents(press));
        run.rest();
    }
    run
}

/// Whether the sheet says of something named `what` that it is nowhere else.
fn lost(sheet: &str, what: &str) -> bool {
    sheet.contains(&format!("{what} \u{b7} {}", EN.vaults_nowhere_else))
}

/// Invariant: With a vault brought in from a stick, its key and its wallet loaded, and a second key saved into it, the sheet of a change of mode says of the first key and the wallet that they are in the vault, of the vault that its changes are not sealed, and of the second key that it is nowhere else.
/// Regression: The sheet read "in {vault}" for the second key, which was only among the changes the change of mode drops, so the one copy went with the sheet saying it was safe.
/// Owner: app
#[test]
fn a_key_saved_into_an_open_vault_is_not_said_to_be_safe_in_it() {
    let vault = faraday_testkit::wallet_vault(ORDINARY, DESCRIPTION).expect("a vault");
    let kit = kit("mode-keeps", &[("a.kdbx", vault.as_slice())]);
    let mut run = on_files(Workers::Inline, &kit, (480, 640, 286));
    until(&mut run, "the import's list", |run| run.draws_where(go()));
    run.touch_where(go());
    run.rest();
    pulled(&mut run);
    let field = |run: &Run| run.draws_where(|p| p.kind() == "faraday-boot-import.Submit");
    until(&mut run, "the vault's field", field);
    // The one wallet and its key load by themselves.
    for c in faraday_testkit::VAULT_PASSPHRASE.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.input(Input::Key(Key::Enter));
    run.settle();
    run.rest();
    assert!(!field(&run), "unlocked: {:?}", run.texts());

    let mut run = a_key_saved(run, ORDINARY_TOO);
    let sheet = lock_sheet(&mut run).join(" ");
    let vault = fill(EN.vaults_kept_in_vault, &["Wallet vault"]);
    let first = fill(EN.vaults_seed_n, &["bf459b98"]);
    for kept in [first.as_str(), "Kept"] {
        assert!(
            sheet.contains(&format!("{kept} \u{b7} {vault}")),
            "{kept}: {sheet}"
        );
    }
    assert!(sheet.contains(EN.vaults_changes_not_sealed), "{sheet}");
    assert_eq!(
        sheet.matches(EN.vaults_nowhere_else).count(),
        1,
        "the second key alone: {sheet}"
    );
}

/// The name the test vault goes by.
const VAULT: &str = "Test vault";

/// Invariant: A vault never written to a stick, with a key saved in it, is named whole on the sheet of a change of mode as nowhere else, and so is its key.
/// Regression: The sheet named only the vault's changes as not sealed, as if an earlier copy stayed, and read "in {vault}" for its key.
/// Owner: app
#[test]
fn a_vault_never_written_is_named_as_lost_whole_with_its_key() {
    let mut run = a_key_saved(with_files_and_a_changed_vault(), ORDINARY);
    let sheet = lock_sheet(&mut run).join(" ");
    assert!(lost(&sheet, VAULT), "{sheet}");
    assert!(
        lost(&sheet, &fill(EN.vaults_seed_n, &["bf459b98"])),
        "{sheet}"
    );
    assert!(!sheet.contains(EN.vaults_changes_not_sealed), "{sheet}");
    let vault = fill(EN.vaults_kept_in_vault, &[VAULT]);
    assert!(!sheet.contains(&vault), "{sheet}");
}

/// Invariant: A wallet's description scanned, filed and loaded from its file is on no stick: the sheet of a change of mode says of the file and of the wallet that they are nowhere else.
/// Regression: The sheet read "in Files" for the wallet and "1 file from the stick" for its file, and the change dropped both.
/// Owner: app
#[test]
fn a_scanned_wallet_in_files_is_not_said_to_be_safe_there() {
    let mut run = with_inbox(TALL, &[]);
    carded_at_decode(&mut run, DESCRIPTION.as_bytes());
    way_pressed(&mut run);
    on_the_descriptions_slots(&mut run);
    onward(&mut run);
    run.hold(&restore(faraday_restore::Press::Confirm));
    run.rest();
    run.watch_text();
    let sheet = lock_sheet(&mut run).join(" ");
    let file = format!("1 {}", EN.vaults_file);
    assert!(lost(&sheet, &file), "{sheet}");
    assert_eq!(
        sheet.matches(EN.vaults_nowhere_else).count(),
        2,
        "the file and the wallet: {sheet}"
    );
    assert!(!sheet.contains(EN.vaults_in_files), "{sheet}");
}

/// Invariant: An idle lock over the open sheet of a change of mode is a plain lock: it keeps the files and does not change the mode.
/// Regression: The lock took the mode that was only asked about, and with it wiped every file while nobody was there to say yes.
/// Owner: app
#[test]
fn an_idle_lock_over_the_sheet_of_a_change_of_mode_keeps_the_files() {
    let mut run = with_files_and_a_changed_vault();
    lock_sheet(&mut run);
    idle_for(&mut run, 31);
    until(&mut run, "the lock keeps", |run| {
        run.fixtures.kept().is_some()
    });
    let kept = kept_by(&run);
    assert_eq!(names(&kept.inbox), ["testnet.txt"]);
    assert!(names(&kept.outbox).contains(&"other.txt"));
    let next = after_the_lock(&run);
    let testnet = next.texts().iter().any(|t| t == EN.wallet_testnet);
    assert!(!testnet, "still on Mainnet: {:?}", next.texts());
}

/// Invariant: The Lock sheet of a change of mode names an open vault that no stick has and the files, those for the stick and those no stick is known to have, as wiped, and keeps nothing; Not now leaves the vault open with its changes, so that a plain Lock still seals it and keeps every file.
/// Regression: The sheet listed the vault as sealed and kept, or said nothing of the files from the stick, and the change then wiped them; or asking for the mode sealed or closed the vault before the person said yes.
/// Owner: app
#[test]
fn a_change_of_mode_says_what_it_wipes_and_not_now_leaves_it_all() {
    let mut run = with_files_and_a_changed_vault();
    let sheet = lock_sheet(&mut run).join(" ");
    for line in [
        EN.kept_sections_wiped,
        "Test vault \u{b7} nowhere else",
        "2 files for the stick",
        "1 file \u{b7} nowhere else",
    ] {
        assert!(sheet.contains(line), "{line}: {sheet}");
    }
    assert!(!sheet.contains(EN.vaults_lock_seals), "{sheet}");

    run.touch(&power(faraday_power::Press::Away));
    run.rest();
    assert_eq!(run.sheets(), 0, "Not now puts the sheet away");
    assert!(run.fixtures.kept().is_none(), "nothing locked");

    press_lock(&mut run);
    let sheet = run.texts().join(" ");
    assert!(sheet.contains(EN.vaults_lock_seals), "still open: {sheet}");
    run.touch(&power(faraday_power::Press::Lock));
    until(&mut run, "the lock keeps", |run| {
        run.fixtures.kept().is_some()
    });
    let kept = kept_by(&run);
    assert_eq!(names(&kept.inbox), ["testnet.txt"]);
    let before = faraday_testkit::test_vault().unwrap_or_default();
    let outbox = names(&kept.outbox);
    assert!(outbox.contains(&"other.txt"), "{outbox:?}");
    assert!(
        kept.outbox
            .iter()
            .any(|(name, bytes)| name.as_str().ends_with(".kdbx") && *bytes.expose() != before),
        "the vault is sealed with its change"
    );
}

/// Invariant: Lock and use on the sheet of a change of mode carries no file and no entry but the mode and the input counts, and the next start's Files lists none.
/// Regression: The files from the stick and for it, and what a feature had carried, crossed the change of mode, whose sheet says that it keeps nothing but the mode.
/// Owner: app
#[test]
fn a_change_of_mode_keeps_nothing_but_the_mode() {
    let mut run = with_files_and_a_changed_vault();
    lock_sheet(&mut run);
    run.touch(&power(faraday_power::Press::Lock));
    until(&mut run, "the lock keeps", |run| {
        run.fixtures.kept().is_some()
    });
    let kept = kept_by(&run);
    assert!(kept.inbox.is_empty() && kept.outbox.is_empty());
    let entries = names(&kept.kept);
    assert!(entries.contains(&"settings.mode"), "{entries:?}");
    let listed = ["settings.mode", "devices.input-counts"];
    assert!(entries.iter().all(|n| listed.contains(n)), "{entries:?}");

    let mut next = after_the_lock(&run);
    go_to(
        &mut next,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    let lines = next.page_lines().join(" ");
    for name in ["testnet.txt", "other.txt", "test.kdbx"] {
        assert!(!lines.contains(name), "{name}: {lines}");
    }
}

/// Invariant: Where Secure Boot keys wait to be written, Load the wallet on a description of another network still moves the empty session: the files stay, and after the move Home's row opens the backup on its Write card.
/// Regression: The move was refused for the backup under way, or it dropped the backup and the files with no word of it.
/// Owner: app
#[test]
fn a_move_keeps_the_files_and_a_backup_under_way_goes_on() {
    let mut run = ready(KINDS[1], 1);
    forward(&mut run);
    forward(&mut run);
    until(&mut run, "the lock keeps", |run| {
        run.fixtures.kept().is_some()
    });
    let mut carry = kept_by(&run);
    carry.inbox.push(file("testnet.txt", TESTNET.as_bytes()));
    let outbox: Vec<String> = names(&carry.outbox).iter().map(|n| (*n).into()).collect();
    assert!(!outbox.is_empty(), "the vault waits for its stick");

    let mut run = started_from(carry);
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    run.touch_where(files_press(|f| {
        matches!(f, FilesPress::Found(Offer::LoadWallet(_)))
    }));
    run.rest();
    assert_eq!(run.runtime.phase(), Phase::Ended, "the move locks");
    let kept = kept_by(&run);
    assert_eq!(names(&kept.outbox), outbox);
    assert!(names(&kept.inbox).contains(&"testnet.txt"));

    let mut next = after_the_lock(&run);
    for _ in 0..5 {
        next.rest();
    }
    assert_eq!(next.page(), restore_page(), "what the move is for");
    next.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    next.rest();
    let resume = |p: &Press| session_press(p) == Some(&SessionPress::Resume(Going::Keys));
    next.scroll_where(resume);
    next.touch_where(resume);
    next.rest();
    assert_eq!(next.page(), backup_flow_page(), "{:?}", next.texts());
    assert!(
        drawn(&next, EN.medium_write_the_sticks),
        "on Write: {:?}",
        next.texts()
    );
}
