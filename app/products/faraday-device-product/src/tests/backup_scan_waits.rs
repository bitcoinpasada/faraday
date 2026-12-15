//! Back up's Scan my copy of a SeedQR and of a codex32 string, run whole by the presses the
//! product draws and the fixture's stick and camera: pressed with a stick in it waits under the
//! one Pull sheet, and the camera comes on once the stick is out (`docs/SCANNING.md` §1, F357
//! point 2).

use faraday_backup::Press as B;
use faraday_backup::board::{BoardPress, Ready, Thing, Zone};
use faraday_codex_shares::Press as S;
use faraday_plan::Item;
use faraday_present::{FlowPress, Pressed as _};

use super::backup_kef_paper::{board, own, plug, press, pull_sheet};
use super::create_codex32::{locked_in, on_keys_from, on_the_way_from, sheet};
use super::{Kit, Run, back_up_continue, back_ups_plan_on, create_flow, has, make_a_backup_plan};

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

/// `scan`, drawn, pressed with a stick in: the Pull sheet with the camera off, and the camera on
/// once the stick is out.
fn waits_for_the_stick(run: &mut Run, scan: &B) {
    let scan = own(scan.clone());
    assert!(has(run, &scan), "Scan my copy: {:?}", run.texts());
    plug(run, true);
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
    waits_for_the_stick(&mut run, &B::CopyScan);
}

/// Invariant: Scan my copy of a codex32 string made here, pressed with a stick in, opens the Pull sheet with the camera off, and the camera comes on once the stick is pulled.
/// Regression: The codex32 strings' scan opened the camera with a stick in, where the Krux code's waited (F357 point 2).
/// Owner: app
#[test]
fn scan_my_copy_of_a_codex32_string_waits_for_the_stick_to_be_out() {
    let kit = Kit::with_an_empty_stick();
    let mut run = on_the_way_from(on_keys_from(with_a_camera(&kit)), "cash", 0);
    for _ in 0..52 {
        for face in [1, 2, 1, 2, 1, 2, 1, 2, 1, 2] {
            run.touch(&sheet(S::Face(face)));
        }
    }
    run.rest();
    locked_in(&mut run, &[None, None, None]);
    press(&mut run, &sheet(S::Next));
    // Check's It matches, then the wallet's Back up now.
    let forward = create_flow(FlowPress::continue_hit());
    for _ in 0..2 {
        press(&mut run, &forward);
    }
    make_a_backup_plan(&mut run);
    press(&mut run, &board(BoardPress::Plan(Ready::PaperOnly)));
    press(&mut run, &back_up_continue());
    press(&mut run, &own(B::Open(Item::Templates)));
    press(&mut run, &back_up_continue());
    let open = own(B::Open(Item::Codex32(0)));
    if has(&run, &open) {
        press(&mut run, &open);
    }
    run.touch_where(|p| p.kind() == "faraday-backup.OpenString");
    run.rest();
    waits_for_the_stick(&mut run, &B::ScanCopy);
}
