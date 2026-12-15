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
