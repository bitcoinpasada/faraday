//! Back up's Scan my copy of a SeedQR and of a codex32 string, run whole by the presses the
//! product draws and the fixture's stick and camera: pressed with a stick in it waits under the
//! one Pull sheet, and the camera comes on once the stick is out (`docs/SCANNING.md` §1, F357
//! point 2).
//!
//! Each test makes a wallet or a set by its presses, so each takes over a second.

use faraday_backup::Press as B;
use faraday_backup::board::{BoardPress, Ready, Thing, Zone};
use faraday_fixture_adapters::Fixtures;
use faraday_plan::Item;
use faraday_port::event::{Input, Key};

use super::backup_kef_paper::{board, own, plug, press, pull_sheet};
use super::create_codex32::{HAND_MADE, on_keys_from, on_the_way_from, typing};
use super::{Kit, Run, back_up_continue, back_ups_plan_on, create_continue, has};
use crate::{AppPress, Press};

/// The device with a stick out, for a kit that has one, and a camera listed.
fn with_a_camera(kit: &Kit) -> Run {
    let mut run = Run::start_kit(&kit.0, 1366, 768, 96);
    plug(&mut run, false);
    run.fixtures.camera(&["Camera"]);
    run.settle();
    // The stick's visit was on Files.
    run.touch(&super::nav_badges::home());
    run.rest();
    run
}

/// [`with_a_camera`], the test vault in Files unlocked and its Load sheet declined.
fn with_a_vault_open(kit: &Kit) -> Run {
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(1366, 768, 96);
    fixtures.randomness([7; 32]);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: vec![(
            faraday_text::Text::of("test.kdbx"),
            faraday_port::bytes::Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
        )],
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, 1366, 768);
    // The pull brings up Unlock for the vault that waits.
    plug(&mut run, false);
    run.fixtures.camera(&["Camera"]);
    run.settle();
    run.typed(faraday_testkit::VAULT_PASSPHRASE);
    run.touch(&Press::Vaults(faraday_vaults::Press::Unlock(
        faraday_vault_unlock::Press::Unlock,
    )));
    run.rest();
    run.touch_where(super::contents(|c| {
        matches!(c, super::Contents::LoadNotNow)
    }));
    run.rest();
    run.touch(&super::nav_badges::home());
    run.rest();
    run
}

/// `scan`, drawn, pressed with a stick in: the Pull sheet with the camera off, and the camera on
/// once the stick is out. The stick puts a string shown away to its list: `back_to_it` opens it.
fn waits_for_the_stick(run: &mut Run, scan: &B, back_to_it: impl Fn(&mut Run)) {
    let scan = own(scan.clone());
    assert!(has(run, &scan), "Scan my copy: {:?}", run.texts());
    plug(run, true);
    back_to_it(run);
    press(run, &scan);
    assert!(pull_sheet(run), "the Pull sheet: {:?}", run.texts());
    assert!(!run.fixtures.camera_running(), "the camera stays off");
    plug(run, false);
    assert!(!pull_sheet(run), "it goes with the stick");
    assert!(
        run.fixtures.camera_running(),
        "the camera is on once the stick is out: {:?}",
        run.texts()
    );
}

/// Invariant: Scan my copy of a seed's SeedQR copy, pressed with a stick in, opens the Pull sheet with the camera off, and the camera comes on once the stick is pulled.
/// Regression: The SeedQR copy's scan opened the camera with a stick in, where the Krux code's waited (F357 point 2).
/// Owner: app
#[test]
fn scan_my_copy_of_a_seedqr_waits_for_the_stick_to_be_out() {
    let kit = Kit::with_an_empty_stick();
    let mut run = back_ups_plan_on(with_a_camera(&kit));
    for p in [
        BoardPress::Plan(Ready::PaperOnly),
        BoardPress::Customize,
        BoardPress::Form(Zone::Paper(0), Thing::Seed(0), 1),
    ] {
        press(&mut run, &board(p));
    }
    press(&mut run, &back_up_continue());
    press(&mut run, &own(B::Open(Item::Templates)));
    press(&mut run, &back_up_continue());
    waits_for_the_stick(&mut run, &B::CopyScan, |_| ());
}

/// The shares A, C and D of a set, by index: the bech32 values of `a`, `c` and `d`. The first two
/// are typed and the third made from them.
const SHARES: [usize; 3] = [29, 24, 13];

/// The codex32 item's string `a`, a share of a rotated set and so one made here, open to be typed
/// back, with the test vault open.
pub(super) fn a_string_made_here_open(kit: &Kit) -> Run {
    // Only with a vault open is a set rotated.
    let mut run = with_a_vault_open(kit);
    run = on_the_way_from(on_keys_from(run), "hand", 2);
    typing(&mut run, HAND_MADE[0]);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Keys(
        super::KeysPress::AddKey(faraday_add_key::Press::Part),
    ))));
    typing(&mut run, HAND_MADE[1]);
    run.input(Input::Key(Key::Enter));
    run.rest();
    // The codex32 cards make the rest of the set, and what they lock in fills the slot.
    super::create_codex32::rest_made(&mut run);
    press(
        &mut run,
        &super::create_codex32::sheet(faraday_codex_shares::Press::Next),
    );
    // Check's It matches, then Back up now: the plan opens filled with the set's strings.
    for _ in 0..2 {
        press(&mut run, &create_continue());
    }
    press(&mut run, &back_up_continue());
    press(&mut run, &own(B::Open(Item::Templates)));
    press(&mut run, &back_up_continue());
    // The set is rotated: the old strings destroyed, a new set made here.
    press(&mut run, &own(B::SetRotate));
    press(&mut run, &back_up_continue());
    for j in SHARES {
        press(&mut run, &own(B::SetDestroyed(j)));
    }
    typing(&mut run, "cash");
    press(&mut run, &own(B::SetMake));
    if !has(&run, &own(B::ScanCopy)) {
        open_string(&mut run);
    }
    run
}

fn open_string(run: &mut Run) {
    press(run, &own(B::OpenString(SHARES[0])));
}

/// Invariant: Scan my copy of a codex32 string made here (a share of a rotated set), pressed with a stick in, opens the Pull sheet with the camera off, and the camera comes on once the stick is pulled.
/// Regression: The codex32 strings' scan opened the camera with a stick in, where the Krux code's waited (F357 point 2).
/// Owner: app
#[test]
fn scan_my_copy_of_a_codex32_string_waits_for_the_stick_to_be_out() {
    let kit = Kit::with_an_empty_stick();
    let mut run = a_string_made_here_open(&kit);
    waits_for_the_stick(&mut run, &B::ScanCopy, open_string);
}
