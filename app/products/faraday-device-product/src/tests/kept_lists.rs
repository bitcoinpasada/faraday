//! What the Lock and Power sheets say each open vault keeps (`docs/VAULT.md` §6), run whole: a
//! Lock names what it does to each vault (seals one with changes, has nothing more to seal in one
//! sealed in the Outbox) and keeps the files for the stick; a power-off keeps a vault copied in
//! from a stick by that stick ("On {label} · current") and loses one with changes; a mode change
//! names the backup under way it drops (03 §7.4).

use std::path::Path;
use std::sync::Arc;

use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_runtime::{Runtime, Workers};
use faraday_strings::{EN, fill};
use faraday_vault_contents::Press as Contents;

use super::backup_flow_way_in::started_from;
use super::lock_truth::press_lock;
use super::{
    Kit, NoWake, ORDINARY, Run, contents, files_press_visit, has, key_typed_on, lock_sheet,
    open_the_vault, with_the_vault,
};
use crate::{AppPress, Device, Page, Press};

/// Power, from the bar where it is drawn, else from the ⋮ menu.
fn press_power(run: &mut Run) {
    let power = Press::App(AppPress::Power);
    if !has(run, &power) {
        run.touch(&Press::App(AppPress::More));
        run.rest();
    }
    run.touch(&power);
    run.rest();
}

/// What the sheet draws under its "Kept" heading, up to the next heading, its wrapped lines
/// joined by spaces.
fn kept(run: &Run) -> String {
    run.texts()
        .into_iter()
        .skip_while(|t| t != EN.kept_sections_kept)
        .skip(1)
        .take_while(|t| t != EN.kept_sections_wiped && t != EN.lock_ask_then)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Unlocks the vault whose card Vaults' list shows, by its test passphrase, Load declined.
fn unlock(run: &mut Run) {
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
    if run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    }
    run.rest();
}

/// Vaults' list, by Home's place.
fn to_vaults(run: &mut Run) {
    let home = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
    if has(run, &home) {
        run.touch(&home);
    }
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    run.rest();
}

/// A note added on the open vault's contents page by its own Add: a change a seal would write.
fn add_a_note(run: &mut Run) {
    run.touch_where(contents(|c| matches!(c, Contents::Kind(2))));
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::Add)));
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::FormFocus(0))));
    run.typed("a note");
    run.rest();
    let save = Press::Vaults(faraday_vaults::Press::Contents(Contents::FormSave));
    run.scroll_to(&save);
    run.touch(&save);
    run.rest();
}

/// The test vault in the session, as [`with_the_vault`] starts it, with the system's randomness
/// answering from the start.
fn with_the_vault_seeded() -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.randomness([7; 32]);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: vec![(
            faraday_text::Text::of("test.kdbx"),
            faraday_port::bytes::Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
        )],
        kept: Vec::new(),
    });
    let mut run = Run {
        runtime: Runtime::new(Device, Arc::new(NoWake), Workers::Inline),
        fixtures,
        last: Vec::new(),
        size: (480, 640),
    };
    run.settle();
    run.watch_text();
    run
}

/// Invariant: A Lock asked with the test vault open (sealed in the Outbox, no changes) and a key kept nowhere names the vault under Kept as "Already sealed, no changes since, nothing more to seal" and keeps the file for the stick; with a change and the randomness in, the vault reads "Sealed with all its items before the lock".
/// Regression: The Lock sheet had no Kept section: it named no open vault the lock keeps, and listed the file for the stick it carries as wiped.
/// Owner: app
#[test]
fn the_lock_sheet_keeps_each_open_vault_by_what_the_lock_does() {
    let mut run = with_the_vault((480, 640, 286));
    to_vaults(&mut run);
    unlock(&mut run);
    let mut run = key_typed_on(run, ORDINARY);
    run.watch_text();
    press_lock(&mut run);
    assert_eq!(run.sheets(), 1, "the Lock sheet asks for the key");
    let lines = kept(&run);
    assert!(
        lines.contains(&format!("\u{b7} {}", EN.vaults_lock_sealed_already)),
        "{lines:?} in {:?}",
        run.texts()
    );
    assert!(
        lines.contains(&format!("1 {}", EN.vaults_file)),
        "the file for the stick is kept: {lines:?}"
    );

    // The system's randomness in from the start, so the seal has what it takes.
    let mut run = with_the_vault_seeded();
    to_vaults(&mut run);
    unlock(&mut run);
    add_a_note(&mut run);
    press_lock(&mut run);
    assert_eq!(run.sheets(), 1, "the Lock sheet asks for the change");
    let lines = kept(&run);
    assert!(
        lines.contains(&format!("\u{b7} {}", EN.vaults_lock_seals)),
        "{lines:?} in {:?}",
        run.texts()
    );
    assert!(
        !run.texts()
            .iter()
            .any(|t| t.contains(EN.vaults_changes_not_sealed))
    );
}

/// Invariant: The test vault copied in from the stick and unlocked is kept by the Power sheet as "On stick · current"; once it holds a change, the Power sheet lists it under Wiped as "Changes not sealed" and keeps it no more.
/// Regression: The Power sheet's Kept line read "Already written, nothing to seal" for every vault, a Lock's words, where a power-off says which stick holds the vault.
/// Owner: app
#[test]
fn the_power_sheet_keeps_a_vault_by_the_stick_it_came_from_and_wipes_its_changes() {
    let kit = Kit::with_the_vault_on_a_stick();
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.watch_text();
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::FILES,
    ))));
    run.rest();
    run.touch_where(files_press_visit(|p| {
        matches!(p, faraday_stick_visit::Press::Copy)
    }));
    run.rest();
    run.fixtures.input(&[Scripted::Stick(
        faraday_port::storage::StickId(faraday_text::Text::of("stick")),
        false,
    )]);
    run.rest();
    to_vaults(&mut run);
    unlock(&mut run);
    press_power(&mut run);
    let on = fill(EN.vaults_on_current, &["stick"]);
    let lines = kept(&run);
    assert!(lines.contains(&on), "{lines:?} in {:?}", run.texts());
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Away,
    ))));
    run.rest();

    // A change: the power-off loses it.
    add_a_note(&mut run);
    press_power(&mut run);
    assert!(
        run.texts().join(" ").contains(EN.vaults_changes_not_sealed),
        "{:?}",
        run.texts()
    );
    assert!(!kept(&run).contains(&on), "{:?}", run.texts());
}

/// Invariant: With a backup under way (its key made, not all written), the Lock sheet a mode change asks names it in the error tone, "Lock loses a key made and not yet written".
/// Regression: The mode change's Lock sheet said nothing of the backup under way, and the move dropped it unannounced.
/// Owner: app
#[test]
fn a_mode_change_names_the_backup_under_way_it_drops() {
    let (name, body) = faraday_backup_flow::test_support::kept_secure_boot_at_lock();
    let mut run = started_from(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: Vec::new(),
        kept: vec![(name, body)],
    });
    let lines = lock_sheet(&mut run);
    let loses = fill(EN.lock_sheet_loses, &[EN.flow_loss_backup_key]);
    assert!(lines.contains(&loses), "{lines:?}");
}

/// Invariant: A vault file no open vault came from is named on the Power sheet by where its bytes are: copied in from the stick, it is kept as "test.kdbx · On stick · current"; in the Outbox alone, it is listed under Wiped as "test.kdbx · Never written".
/// Regression: The sheets named only the open vaults, so a locked vault file was named nowhere, and a power-off lost one never written unannounced (`main`'s `kept_wiped_now` listed every vault file seen).
/// Owner: app
#[test]
fn the_sheets_name_a_vault_file_that_is_not_open() {
    let kit = Kit::with_the_vault_on_a_stick();
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.watch_text();
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::FILES,
    ))));
    run.rest();
    run.touch_where(files_press_visit(|p| {
        matches!(p, faraday_stick_visit::Press::Copy)
    }));
    run.rest();
    run.fixtures.input(&[Scripted::Stick(
        faraday_port::storage::StickId(faraday_text::Text::of("stick")),
        false,
    )]);
    run.rest();
    press_power(&mut run);
    let on = format!(
        "test.kdbx \u{b7} {}",
        fill(EN.vaults_on_current, &["stick"])
    );
    assert!(kept(&run).contains(&on), "{:?}", run.texts());

    let never = format!("test.kdbx \u{b7} {}", EN.vaults_never_written);
    let mut run = key_typed_on(with_the_vault((480, 640, 286)), ORDINARY);
    run.watch_text();
    press_power(&mut run);
    assert!(!kept(&run).contains(&never), "{:?}", run.texts());
    assert!(
        run.texts().join(" ").contains(&never),
        "the power-off loses it: {:?}",
        run.texts()
    );
}
