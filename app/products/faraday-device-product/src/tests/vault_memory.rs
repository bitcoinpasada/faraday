//! Memory on an open vault weighs the file's steps against the machines ticked, by drawn presses:
//! this computer by what it has free, any other by half its memory; the weakest one's limit, each
//! step that fits or is too large and for which machine, and the next seal's step against the
//! limit. A vault's card on the list says what to do first where a stick is in the way.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

#![cfg(test)]

use faraday_fixture_adapters::Scripted;
use faraday_strings::{EN, fill};
use faraday_vault_contents::Press as Contents;

use super::vault_rekey::{lead, opened_at};
use super::{Kit, Run, contents, files_press_visit, has};
use crate::{AppPress, Page, Press};

/// A window tall enough that Memory's dialog stands whole.
const TALL: (u16, u16, u16) = (480, 1600, 286);

/// The fixture computer's limit, by what it has free (1 GiB): the largest step that fits beside
/// the app.
const HERE_MIB: &str = "512";

fn mib(n: &str) -> String {
    fill(EN.vaults_mib, &[n])
}

fn shows(run: &Run, line: &str) -> bool {
    run.texts().iter().any(|t| t.contains(line))
}

fn memory(run: &mut Run) {
    run.touch_where(contents(|c| matches!(c, Contents::MemoryAsk)));
    run.rest();
    assert!(run.rekey_up(), "Memory's dialog is up");
}

fn press(run: &mut Run, want: Contents) {
    run.touch_where(contents(move |c| *c == want));
    run.rest();
}

fn limit_of(machine: &str, mib_n: &str) -> String {
    fill(EN.vault_memory_limit, &[machine, &mib(mib_n)])
}

/// Invariant: Memory lists the machines with this computer alone ticked at each opening; a machine's row ticks it and the limit line names the weakest one ticked with what it gives a vault, each step too large for it says so, and a next seal's step over that limit is said beside it.
/// Regression: Memory listed the steps alone, with no machine to weigh them for, so a vault was set to a step a Pi it was meant for could not open (main's Memory dialog, `memory_ticks`).
/// Owner: app
#[test]
fn memory_weighs_the_steps_against_the_machines_ticked() {
    let mut run = opened_at(TALL, Some([7; 32]));
    memory(&mut run);
    let here = limit_of(EN.vaults_this_computer_name, HERE_MIB);
    let pi_zero = limit_of(EN.vaults_pi_zero_2_w, "256");
    assert!(shows(&run, &here), "{:?}", run.texts());
    let too_large_here = fill(EN.vault_too_large, &[EN.vaults_this_computer_name]);
    let too_large_pi = fill(EN.vault_too_large, &[EN.vaults_pi_zero_2_w]);
    assert!(shows(&run, &too_large_here), "1 GiB is too large here");
    assert!(!shows(&run, &too_large_pi));

    // The Pi Zero 2 W ticked: it gives a vault half its 512 MB.
    press(&mut run, Contents::MemoryMachine(4));
    assert!(shows(&run, &pi_zero), "{:?}", run.texts());
    assert!(shows(&run, &too_large_pi), "512 MiB is too large for it");
    // Untick this computer too: the Pi stays the weakest; untick the Pi: this computer again.
    press(&mut run, Contents::MemoryHere);
    assert!(shows(&run, &pi_zero));
    press(&mut run, Contents::MemoryMachine(4));
    assert!(shows(&run, &here), "none ticked weighs this computer");
    press(&mut run, Contents::MemoryHere);

    // A step this computer gives, ticked for the Pi as well, is taken all the same.
    press(&mut run, Contents::MemoryMachine(4));
    press(&mut run, Contents::MemoryStep(3));
    assert!(!run.rekey_up(), "a step taken closes the dialog");
    assert!(shows(&run, lead(EN.vault_memory_next_seal)));

    // Opened again: this computer alone, and the next seal's step against the Pi's limit.
    memory(&mut run);
    assert!(
        shows(&run, &here),
        "the ticks start again: {:?}",
        run.texts()
    );
    let mismatch = |run: &Run| shows(run, lead(EN.vault_memory_mismatch));
    assert!(!mismatch(&run), "512 MiB fits this computer");
    press(&mut run, Contents::MemoryMachine(4));
    assert!(mismatch(&run), "{:?}", run.texts());
}

/// Invariant: Memory's press on the step already marked for the next seal changes nothing: the dialog goes and no step is said to have been taken.
/// Regression: Pressing the Memory step the vault already had marked counted a change (main 9783081ca).
/// Owner: app
#[test]
fn the_step_already_marked_changes_nothing() {
    let mut run = opened_at(TALL, Some([7; 32]));
    memory(&mut run);
    assert!(shows(&run, EN.vault_next_seal), "{:?}", run.texts());
    press(&mut run, Contents::MemoryStep(0));
    assert!(!run.rekey_up());
    assert!(
        !shows(&run, lead(EN.vault_memory_next_seal)),
        "{:?}",
        run.texts()
    );
}

/// Invariant: A locked vault's card on the list says to remove the stick before it unlocks while one is in, and says Locked once it is out.
/// Regression: The card said Locked with a stick in, and its Unlock was refused with no word on the card of what to do (main's `look`, `vault_remove_to_unlock`).
/// Owner: app
#[test]
fn a_locked_vaults_card_says_to_remove_the_stick_first() {
    let kit = Kit::with_the_vault_on_a_stick();
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.watch_text();
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::FILES,
    ))));
    run.rest();
    run.touch_where(files_press_visit(|p| {
        matches!(p, faraday_stick_visit::Press::Copy(_))
    }));
    run.rest();
    let to_vaults = |run: &mut Run| {
        let home = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
        if has(run, &home) {
            run.touch(&home);
        }
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Vaults),
        ))));
        run.rest();
    };
    to_vaults(&mut run);
    let remove = fill(EN.vault_remove_to_unlock, &[EN.medium_stick_inline]);
    assert!(shows(&run, &remove), "{:?}", run.texts());
    run.fixtures.input(&[Scripted::Stick(
        faraday_port::storage::StickId(faraday_text::Text::of("stick")),
        false,
    )]);
    run.rest();
    to_vaults(&mut run);
    assert!(!shows(&run, &remove), "{:?}", run.texts());
    assert!(shows(&run, EN.vault_locked), "{:?}", run.texts());
}
