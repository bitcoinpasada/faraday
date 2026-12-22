//! Secure Boot keys made through the backup flow's Make card (BACKUP-FLOW §4.4, `main`'s
//! `flow_make_work` and `sb_build`), written into the plan's vault with their enrolment files put
//! in the Outbox; and the keys sheet that comes over the record's page in the vault (`main`'s
//! `secure_boot_rows`): the owner GUID, PK, KEK and db each on its own labelled row, the backup's
//! row with Continue the backup, and Back up first, which opens the flow in the sheet's place; for
//! keys that wait for no backup the enrolment files, with the Randomness row above their hold.

use faraday_backup_flow::{Entry, Press as B, Step};
use faraday_kernel::FileId;
use faraday_kernel::session::OwnSource;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Input, Key};
use faraday_port::storage::Carry;
use faraday_present::FlowPress;
use faraday_randomness::Press as R;
use faraday_strings::EN;
use faraday_text::Text;

use super::backup_flow_way_in::{backup_flow_page, drawn, started_given};
use super::{Contents, Run, contents, files_press, go_to, open_the_vault, with_a_vault_given};
use crate::{AppPress, Page, Press};

fn flow(p: FlowPress<Step, B>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::BackupFlow(p),
    )))
}

fn is_own(is: impl Fn(&B) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::BackupFlow(FlowPress::Own(b)),
        ))) if is(b))
    }
}

fn forward(run: &mut Run) {
    run.touch(&flow(FlowPress::continue_hit()));
    run.rest();
}

/// The Secure Boot keys flow kept at its Vaults card, the test vault in the outbox: the next
/// process opens on the card.
fn at_the_vaults_card() -> Run {
    let run = started_given(
        Carry {
            inbox: Vec::new(),
            outbox: vec![(
                Text::of("test.kdbx"),
                Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
            )],
            kept: vec![faraday_backup_flow::test_support::kept_secure_boot_at_vaults()],
        },
        Some([7; 32]),
    );
    assert_eq!(run.page(), backup_flow_page(), "the kept flow opens");
    run
}

/// Vault 1 tried with the test vault and unlocked.
pub(super) fn unlock(run: &mut Run) {
    run.scroll_where(is_own(|b| matches!(b, B::UseFile(0, _))));
    let file = run
        .runtime
        .hits()
        .iter()
        .find_map(|h| match &h.press {
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::BackupFlow(FlowPress::Own(B::UseFile(0, file))),
            ))) => Some(*file),
            _ => None,
        })
        .unwrap_or(FileId::minted(0));
    run.touch(&flow(FlowPress::Own(B::UseFile(0, file))));
    run.rest();
    run.typed("test vault");
    run.touch(&flow(FlowPress::Own(B::Unlock(0))));
    run.rest();
}

/// Set the time, shown from a press that needs it: a zone chosen and the time kept.
fn keep_the_time(run: &mut Run) {
    assert_eq!(run.page().0, "settings.SetTime", "Set the time is shown");
    let list = Press::Settings(faraday_settings::Press::ZoneList(true));
    run.scroll_to(&list);
    run.touch(&list);
    run.touch_where(|p| matches!(p, Press::Settings(faraday_settings::Press::Zone(_))));
    run.touch(&Press::Settings(faraday_settings::Press::Keep));
    run.rest();
}

/// The flow walked to its Make card, the owner typed, the time kept and the keys made: the flow
/// at its Lock card.
fn keys_made(owner: &str) -> Run {
    let mut run = at_the_vaults_card();
    run.watch_text();
    unlock(&mut run);
    forward(&mut run);
    run.touch_where(is_own(|b| {
        matches!(b, B::Entry(Entry::Name) | B::EntryAt(Entry::Name, _))
    }));
    run.rest();
    run.typed(owner);
    forward(&mut run);
    keep_the_time(&mut run);
    assert_eq!(run.page(), backup_flow_page(), "the flow is shown again");
    forward(&mut run);
    run
}

/// The vault list, from the navigation where it is drawn, else from Home's place.
pub(super) fn to_vaults(run: &mut Run) {
    let open = Press::App(AppPress::Open(Page::Vaults(faraday_vaults::Page::Vaults)));
    if run.draws_where(|p| *p == open) {
        run.touch(&open);
    } else {
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Vaults),
        ))));
    }
    run.rest();
}

/// The vault's Secure Boot keys, from the vault list: the vault the flow opened, its Secure Boot
/// kind, and its one record pressed.
fn the_record_pressed(run: &mut Run) {
    to_vaults(run);
    open_the_vault(run);
    run.rest();
    press_the_record(run);
}

/// On the open vault: its Secure Boot kind, and its one record.
fn press_the_record(run: &mut Run) {
    run.touch_where(contents(|c| matches!(c, Contents::Kind(5))));
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
}

/// A vault whose Secure Boot keys no flow made here, unlocked, and its record pressed: the sheet
/// is up over keys that wait for no backup.
fn the_sheet_over_kept_keys() -> Run {
    let mut run = with_a_vault_given(
        faraday_testkit::secure_boot_vault().unwrap_or_default(),
        (480, 640, 286),
        Some([7; 32]),
    );
    the_sheet_in(&mut run);
    run
}

/// The vault in the Outbox opened and unlocked, and its Secure Boot record pressed.
fn the_sheet_in(run: &mut Run) {
    run.watch_text();
    to_vaults(run);
    open_the_vault(run);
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
    press_the_record(run);
    assert!(up(run), "the sheet is up: {:?}", run.texts());
}

/// Whether the keys sheet is drawn.
fn up(run: &Run) -> bool {
    run.runtime.hits().iter().any(|h| {
        matches!(
            h.press,
            Press::App(AppPress::Device(faraday_device::Press::Keys(
                faraday_keys_area::Press::SecureBoot(_)
            )))
        )
    })
}

/// Whether `line` is drawn, wrapped or not, the page or the sheet scrolled to its top and then to
/// its foot as a person reads it.
pub(super) fn reads(run: &mut Run, line: &str) -> bool {
    run.watch_text();
    let drawn = |run: &Run| run.texts().join(" ").contains(line);
    if drawn(run) {
        return true;
    }
    // A frame draws again only what moved, so each is read while the page glides.
    for dy in [-40i16; 30].into_iter().chain([40; 40]) {
        let at = run.over_the_page(240, 320);
        run.input(Input::Wheel { at, dx: 0, dy });
        for _ in 0..5 {
            run.fixtures.advance(50);
            run.settle();
            if drawn(run) {
                return true;
            }
        }
    }
    false
}

/// Each of `names` is listed on Files.
pub(super) fn waits_in_the_outbox(run: &mut Run, names: &[&str]) {
    go_to(run, faraday_device::Page::FILES, faraday_home::Place::Files);
    run.rest();
    // On one column the card shown is In Faraday's tab.
    let tab = files_press(|f| matches!(f, faraday_files_area::FilesPress::Tab(false)));
    if run.draws_where(&tab) {
        run.touch_where(&tab);
        run.rest();
    }
    for name in names {
        assert!(
            reads(run, name),
            "{name} waits in the Outbox: {:?}",
            run.texts()
        );
    }
}

/// A press of Add randomness.
fn own(p: R) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        faraday_keys_area::Press::Randomness(p),
    )))
}

fn sheet(p: faraday_secure_boot::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        faraday_keys_area::Press::SecureBoot(p),
    )))
}

/// Invariant: Secure Boot keys made on the backup flow's Make card, with an owner typed and the time kept, move the flow on: it goes to its Lock card naming them by the owner, and their enrolment files wait in the Outbox.
/// Regression: The Make card was refused for good on a Secure Boot keys flow, and the Secure Boot feature's answer was dropped: no keys could be made from a press.
/// Owner: app
#[test]
fn keys_made_on_the_make_card_reach_the_lock_card_and_the_outbox() {
    let mut run = keys_made("Test owner");
    assert!(
        drawn(&run, EN.backup_flow_lock_and_write),
        "the flow is at its Lock card: {:?}",
        run.texts()
    );
    assert!(
        drawn(&run, "Test owner"),
        "the keys are named by their owner: {:?}",
        run.texts()
    );
    waits_in_the_outbox(&mut run, &["PK.auth", "KEK.auth", "db.auth"]);
}

/// Invariant: Pressing a Secure Boot record in the vault brings the keys sheet over its page: the owner GUID, then PK, KEK and db each on its own labelled row, the backup's row reading Not written with Continue the backup, and Back up first in place of the enrolment hold; Back up first opens the backup flow, the sheet gone.
/// Regression: Nothing opened the sheet: a Secure Boot record's page showed its fields with no enrolment or signing, and PK, KEK and db stood under one label; or View contents on a vault the flow had unlocked did nothing, its contents page knowing no such vault.
/// Owner: app
#[test]
fn the_record_brings_the_keys_sheet_and_back_up_first_opens_the_flow() {
    let mut run = keys_made("Sheet owner");
    the_record_pressed(&mut run);
    for line in [
        EN.vault_owner_guid,
        EN.vault_pk,
        EN.vault_kek,
        EN.vault_db,
        EN.backup_flow_row,
        EN.backup_flow_row_none,
        EN.backup_flow_continue,
    ] {
        assert!(
            reads(&mut run, line),
            "the sheet shows {line:?}: {:?}",
            run.texts()
        );
    }
    let first = sheet(faraday_secure_boot::Press::BackUp);
    run.scroll_to(&first);
    assert!(
        run.draws_where(|p| *p == first),
        "Back up first stands in the enrolment hold's place"
    );
    assert!(
        !run.draws_where(|p| *p == sheet(faraday_secure_boot::Press::Enrol)),
        "no enrolment files before the backup"
    );
    run.touch(&first);
    run.rest();
    assert_eq!(run.page(), backup_flow_page(), "the backup flow opens");
    assert!(
        !run.draws_where(|p| *p == first),
        "the sheet is not left over the flow"
    );
}

/// Invariant: The keys sheet goes down by its Back to the vault, by Escape and by Back, leaving the record's page; pressing the record again brings it back.
/// Regression: Escape or Back left the vault with the sheet still drawn over the page shown next, or the sheet came up once only.
/// Owner: app
#[test]
fn the_keys_sheet_goes_down_every_way_and_comes_back() {
    let mut run = the_sheet_over_kept_keys();
    let page = run.page();
    run.touch(&sheet(faraday_secure_boot::Press::Close));
    run.rest();
    assert!(!up(&run), "Back to the vault takes it down");
    run.touch_where(contents(|c| matches!(c, Contents::ItemBack)));
    run.rest();
    press_the_record(&mut run);
    for (way, input) in [("Escape", Input::Key(Key::Escape)), ("Back", Input::Back)] {
        assert!(up(&run), "the record brings it back");
        run.input(input);
        run.rest();
        assert!(!up(&run), "{way} takes it down");
        assert_eq!(run.page(), page, "{way}: the vault stays");
        run.touch_where(contents(|c| matches!(c, Contents::ItemBack)));
        run.rest();
        press_the_record(&mut run);
    }
}

/// Invariant: Keys that wait for no backup offer the enrolment files under a hold: held with the time not yet asked, Set the time opens with the sheet off the screen, and the sheet is up again once the time is kept; held again, the enrolment files wait in the Outbox.
/// Regression: The sheet stayed drawn over Set the time, or did not come back after it, or the hold wrote nothing.
/// Owner: app
#[test]
fn enrolment_files_are_written_from_the_sheet_after_the_time_is_set() {
    let mut run = the_sheet_over_kept_keys();
    let enrol = sheet(faraday_secure_boot::Press::Enrol);
    assert!(
        !reads(&mut run, EN.backup_flow_continue),
        "no backup is waited for"
    );
    run.hold(&enrol);
    run.rest();
    assert!(!up(&run), "the sheet is not over Set the time");
    keep_the_time(&mut run);
    assert!(up(&run), "the sheet is up again: {:?}", run.texts());
    run.hold(&enrol);
    run.rest();
    run.touch(&sheet(faraday_secure_boot::Press::Close));
    run.rest();
    waits_in_the_outbox(&mut run, &["PK.auth", "KEK.auth", "db.auth"]);
}

/// Invariant: The Randomness row above the enrolment hold says what was added and opens Add randomness with the sheet off the screen; Done there brings the sheet back, its row counting what was added.
/// Regression: No row offered the person's own randomness before the hold's draw, the sheet stayed over the page, or leaving the page closed the sheet.
/// Owner: app
#[test]
fn add_randomness_opens_from_the_sheet_and_comes_back_to_it() {
    let mut run = the_sheet_over_kept_keys();
    let add = sheet(faraday_secure_boot::Press::Randomness);
    assert!(reads(&mut run, EN.own_randomness), "{:?}", run.texts());
    assert!(reads(&mut run, EN.own_none), "{:?}", run.texts());
    run.touch(&add);
    run.rest();
    assert!(!up(&run), "the sheet is not over Add randomness");
    for p in [
        own(R::Source(OwnSource::Coins)),
        own(R::Flip(true)),
        own(R::Add),
        own(R::Back),
    ] {
        run.touch(&p);
        run.rest();
    }
    assert!(up(&run), "the sheet is up again: {:?}", run.texts());
    assert!(reads(&mut run, "1 coin flip"), "{:?}", run.texts());
}

/// Invariant: Add randomness left for another page takes the keys sheet down for good: neither that page nor the vaults opened after it show it.
/// Regression: The sheet hidden under Add randomness came up over whichever page was opened next.
/// Owner: app
#[test]
fn the_sheet_does_not_follow_the_person_to_another_page() {
    let mut run = the_sheet_over_kept_keys();
    run.touch(&sheet(faraday_secure_boot::Press::Randomness));
    run.rest();
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    assert!(!up(&run), "not over Files");
    to_vaults(&mut run);
    assert!(!up(&run), "not over the vaults");
}

/// Invariant: An EFI image of the Inbox that is no release's boot program is refused on the Sign page opened from the sheet: the reason stands there with no hold to sign, and Back goes to the images again.
/// Regression: Sign led nowhere from the vault, or any image of the Inbox was offered the hold that signs it.
/// Owner: app
#[test]
fn an_image_that_is_no_releases_is_refused_on_the_sign_page() {
    use faraday_secure_boot::Press as S;
    let mut run = started_given(
        Carry {
            inbox: vec![(
                Text::of("BOOTX64.EFI"),
                Bytes::new(faraday_testkit::test_efi()),
            )],
            outbox: vec![(
                Text::of("test.kdbx"),
                Bytes::new(faraday_testkit::secure_boot_vault().unwrap_or_default()),
            )],
            kept: Vec::new(),
        },
        Some([7; 32]),
    );
    the_sheet_in(&mut run);
    let images = sheet(S::Images);
    run.scroll_to(&images);
    run.touch(&images);
    run.rest();
    assert!(reads(&mut run, "BOOTX64.EFI"), "{:?}", run.texts());
    let pick = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Keys(
                faraday_keys_area::Press::SecureBoot(S::Pick(_))
            )))
        )
    };
    run.touch_where(pick);
    run.rest();
    assert!(
        [
            EN.secureboot_no_running_version,
            EN.secureboot_no_release_sums
        ]
        .iter()
        .any(|why| reads(&mut run, why)),
        "the reason stands: {:?}",
        run.texts()
    );
    assert!(
        !run.draws_where(|p| *p == sheet(S::Sign)),
        "no hold signs it"
    );
    run.touch(&sheet(S::Back));
    run.rest();
    assert!(run.draws_where(pick), "Back goes to the images");
}
