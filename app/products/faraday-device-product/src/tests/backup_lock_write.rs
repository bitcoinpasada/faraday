//! Back up's Write to sticks and its Lock and write, by the presses a person makes: the checklist
//! goes to the wallet's backup flow, the lock follows at once, and the next process opens on the
//! backup flow's Write card with the plan's sticks and the checklist kept (`docs/BACKUP-FLOW.md`
//! §10.2, §4.5).

#![cfg(test)]

use faraday_backup::Press as BackUp;
use faraday_backup::board::{BoardPress, Ready, Thing, Zone};
use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_plan::Item;
use faraday_port::event::{Input, Key};
use faraday_port::storage::StickId;
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_text::Text;

use super::backup_flow_way_in::{after_the_lock, backup_flow_page, drawn, kept_by};
use super::backup_vault_save::at_the_plan_from;
use super::{ORDINARY, Run, back_up, back_up_continue};
use crate::{AppPress, Page, Press};

fn own(p: BackUp) -> Press {
    back_up(FlowPress::Own(p))
}

pub(super) fn forward(run: &mut Run) {
    let forward = back_up_continue();
    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
}

/// Back up's checklist for a key kept on paper and in a vault on a stick, every item but Write to
/// sticks done as a person does them: the templates printed, the words typed back, Save into the
/// open vault, the envelopes ready. Write to sticks is open.
pub(super) fn at_write_to_sticks() -> Run {
    at_write_to_sticks_with(faraday_testkit::test_vault().unwrap_or_default())
}

/// [`at_write_to_sticks`], saved into the vault file `vault`.
pub(super) fn at_write_to_sticks_with(vault: Vec<u8>) -> Run {
    write_to_sticks_from(at_save_into(
        vec![("test.kdbx", vault)],
        Ready::PaperAndVault,
    ))
}

/// From the vault item's Save into to Write to sticks open, every item before it done.
pub(super) fn write_to_sticks_from(mut run: Run) -> Run {
    // Save into; on to the envelopes; the envelopes ready.
    for _ in 0..3 {
        forward(&mut run);
    }
    open(&mut run, Item::Sticks);
    run
}

/// The checklist's item `item` open.
pub(super) fn open(run: &mut Run, item: Item) {
    let row = own(BackUp::Open(item));
    if super::has(run, &row) {
        run.scroll_to(&row);
        run.touch(&row);
        run.rest();
    }
}

/// Back up's checklist for the ready plan `ready`, the first of the vault files `vaults` open, on
/// the first vault's Save into: the templates printed and the words typed back.
pub(super) fn at_save_into(vaults: Vec<(&str, Vec<u8>)>, ready: Ready) -> Run {
    let run = super::with_vaults_given(vaults, (1366, 768, 96), Some([7; 32]));
    save_into_from(at_the_plan_from(run), ORDINARY, ready)
}

/// [`at_save_into`] from Back up's plan on `run`, for the key of `words`.
pub(super) fn save_into_from(mut run: Run, words: &str, ready: Ready) -> Run {
    run.watch_text();
    let plan = own(BackUp::Board(Box::new(BoardPress::Plan(ready))));
    run.scroll_to(&plan);
    run.touch(&plan);
    run.rest();
    // The wallet sheet taken off the paper: the vault keeps the description.
    for p in [
        BoardPress::Customize,
        BoardPress::Off(Zone::Paper(0), Thing::Whole),
    ] {
        let p = own(BackUp::Board(Box::new(p)));
        run.scroll_to(&p);
        run.touch(&p);
        run.rest();
    }
    forward(&mut run);
    run.touch(&own(BackUp::Open(Item::Templates)));
    run.rest();
    forward(&mut run);
    forward(&mut run);
    run.typed(words);
    run.input(Input::Key(Key::Enter));
    run.rest();
    forward(&mut run);
    open(&mut run, Item::Vault(0));
    run
}

/// Invariant: Write to sticks' Lock and write, once every other item is done, locks at once with no Lock sheet, and the next process opens on the wallet's backup flow at its Write card, a row for the vault's stick, with the backup named by the wallet.
/// Regression: The item had no Lock and write, or the checklist was not handed to the backup flow, so nothing came back after the lock and the backup could never be written.
/// Owner: app
#[test]
fn lock_and_write_hands_the_checklist_to_the_backup_flow() {
    let mut run = at_write_to_sticks();
    assert!(
        drawn(&run, EN.backup_flow_lock_and_write),
        "Write to sticks' foot: {:?}",
        run.texts()
    );
    assert!(run.fixtures.kept().is_none());
    forward(&mut run);
    assert_eq!(run.sheets(), 0, "no Lock sheet asks: {:?}", run.texts());
    assert!(run.fixtures.kept().is_some(), "the lock kept the carry");
    let next = after_the_lock(&run);
    assert_eq!(next.page(), backup_flow_page(), "the backup flow opens");
    assert!(
        drawn(&next, EN.medium_write_the_sticks),
        "on Write: {:?}",
        next.texts()
    );
    assert!(
        drawn(&next, "Place 1"),
        "a row for the vault's stick at its place: {:?}",
        next.texts()
    );
}

/// Invariant: After Back up's Lock and write, a stick put in at Write and confirmed as the plan's takes the vault's file, which is then listed as written.
/// Regression: The flow kept only the vault's number over the lock, not which vault it was, so no sealed file was found for it and its stick could never be written.
/// Owner: app
#[test]
fn the_vault_of_the_plan_is_written_to_its_stick_after_the_lock() {
    let mut run = at_write_to_sticks();
    forward(&mut run);
    let kit = super::Kit::with_an_empty_stick();
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(kept_by(&run));
    let mut next = Run::start_with(fixtures, 480, 640);
    let stick = || StickId(Text::of("stick"));
    next.fixtures.input(&[Scripted::Stick(stick(), false)]);
    next.settle();
    next.watch_text();
    next.fixtures.input(&[Scripted::Stick(stick(), true)]);
    next.settle();
    next.rest();
    super::backup_flow_make::forward(&mut next);
    for _ in 0..20 {
        next.settle();
        next.rest();
    }
    let vaults = next
        .fixtures
        .written()
        .iter()
        .filter(|(_, name, _)| name.as_str().ends_with(".kdbx"))
        .count();
    assert_eq!(vaults, 1, "the vault's file: {:?}", next.texts());
}

/// Invariant: After Back up's Lock and write, Home's row of the backup left is named by the wallet, and its Resume opens that backup.
/// Regression: The row read Make a new wallet, which nothing on the screen said was the backup to finish (main d10ebf773).
/// Owner: app
#[test]
fn after_the_lock_homes_row_says_whose_backup_is_left() {
    let mut run = at_write_to_sticks();
    forward(&mut run);
    let mut next = after_the_lock(&run);
    let resume = |p: &Press| {
        let going = faraday_kernel::session::Going::Create;
        super::session_press(p) == Some(&faraday_present::SessionPress::Resume(going))
    };
    let home = faraday_device::Page::Home;
    next.touch(&Press::App(AppPress::Open(Page::Device(home))));
    next.rest();
    let lines = next.page_lines();
    let backup_of = EN.sidebar_flow_backup_wallet.replace("{}", "");
    assert!(lines.iter().any(|l| l.starts_with(&backup_of)), "{lines:?}");
    next.scroll_where(resume);
    next.touch_where(resume);
    next.rest();
    assert_eq!(next.page(), backup_flow_page(), "{:?}", next.texts());
}

/// Invariant: With a wallet's backup and Secure Boot keys' backup both left part way, each row on Home opens its own backup, whichever was open last.
/// Regression: Both rows opened the backup shown last, so the wallet's row opened the Secure Boot keys' and the other way round.
/// Owner: app
#[test]
fn each_backup_left_is_opened_by_its_own_row() {
    use faraday_kernel::session::Going;
    let mut run = at_write_to_sticks();
    forward(&mut run);
    let mut next = after_the_lock(&run);
    // Secure Boot keys' backup begun beside it: its first card done.
    super::backup_flow_way_in::press_the_tile(&mut next);
    super::backup_flow_make::forward(&mut next);
    let wallets = EN.sidebar_flow_backup_wallet.replace("{}", "");
    let keys = EN.backup_flow_kind_sb;
    for (going, its) in [
        (Going::Create, wallets.as_str()),
        (Going::Keys, keys),
        (Going::Create, wallets.as_str()),
    ] {
        let home = faraday_device::Page::Home;
        next.touch(&Press::App(AppPress::Open(Page::Device(home))));
        next.rest();
        let resume = |p: &Press| {
            super::session_press(p) == Some(&faraday_present::SessionPress::Resume(going))
        };
        next.scroll_where(resume);
        next.touch_where(resume);
        next.rest();
        assert_eq!(next.page(), backup_flow_page(), "{:?}", next.texts());
        let headed = |t: &String| t.starts_with(its) && t.contains("Step");
        assert!(
            next.texts().iter().any(headed),
            "{going:?}: {:?}",
            next.texts()
        );
    }
}
