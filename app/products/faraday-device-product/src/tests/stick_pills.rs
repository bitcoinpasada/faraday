//! The stick pills a device draws while the backup flow on screen uses sticks (`docs/BACKUP-FLOW.md`
//! §16), over the device product's frame as a person meets them: opened from Tools' Secure Boot
//! keys tile, the flow shows the boot stick's pill and one for each stick it uses, and Home shows
//! none.

use faraday_strings::EN;

use super::Run;
use super::backup_flow_way_in::press_the_tile;

/// Invariant: While the backup flow is on screen a device draws a pill for the boot stick and one for each stick the flow uses, each out until its stick is in, on the small panel, the rail's window and the sidebar's, and none is drawn on Home.
/// Regression: Nothing filled the frame's pills, so no window showed which sticks a backup flow waits for.
/// Owner: app
#[test]
fn the_flow_on_screen_draws_a_pill_for_each_stick_it_uses() {
    for size in [
        (480u16, 640u16, 286u16),
        (1024, 600, 170),
        (1920, 1080, 160),
    ] {
        let mut run = Run::start_at(size.0, size.1, size.2);
        run.watch_text();
        assert!(
            !run.texts()
                .iter()
                .any(|t| t.starts_with(EN.stick_pill_boot)),
            "{size:?}: none on Home"
        );
        press_the_tile(&mut run);
        for pill in ["Boot stick · out", "Stick 2 · out", "Stick 3 · out"] {
            assert!(
                run.texts().iter().any(|t| t == pill),
                "{size:?}: {pill} in {:?}",
                run.texts()
            );
        }
    }
}

/// The y of the topmost control standing at the window's left edge, in pixels: the rail's, or
/// the sidebar's where the window is wide enough for one.
fn rail_top(run: &Run) -> Option<i32> {
    run.runtime
        .hits()
        .iter()
        .filter(|h| h.rect.x < 40 && h.rect.w < 600)
        .map(|h| h.rect.y)
        .min()
}

/// Invariant: Beside the rail the strip of stick pills stands over the page and not over the rail, which keeps its place and its edge's line to the window's top: the rail's first control stands where it does on Home.
/// Regression: The strip took the window's whole top and pushed the rail down under it, so its line stopped short of the top while a flow used sticks.
/// Owner: app
#[test]
fn the_rail_keeps_its_place_under_the_strip_of_pills() {
    for size in [(1024u16, 600u16, 170u16), (1920, 1080, 160)] {
        let mut run = Run::start_at(size.0, size.1, size.2);
        let home = rail_top(&run).expect("the rail is drawn");
        press_the_tile(&mut run);
        assert_eq!(
            rail_top(&run),
            Some(home),
            "{size:?}: the rail stands where it did on Home"
        );
    }
}

/// Invariant: The boot stick's pill and the two the flow uses stand on one row over the page at 1024x600, as on `main`, where the strip took the window's width.
/// Regression: The strip beside the rail took the page's width, which wrapped three pills to a second row where `main` drew one.
/// Owner: app
#[test]
fn three_stick_pills_stand_on_one_row_at_1024_by_600() {
    let mut run = Run::start_at(1024, 600, 170);
    run.watch_text();
    press_the_tile(&mut run);
    let pills = ["Boot stick · out", "Stick 2 · out", "Stick 3 · out"];
    let ys = faraday_app_test::ink_text_tops(run.runtime.seen().ink, &pills);
    assert_eq!(ys.len(), 3, "the three pills are drawn: {:?}", run.texts());
    assert!(ys.iter().all(|y| *y == ys[0]), "one row: {ys:?}");
}
