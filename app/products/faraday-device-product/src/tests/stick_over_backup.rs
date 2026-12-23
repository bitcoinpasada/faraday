//! A stick arriving while the backup flow is on screen is the flow's: the visit does not take the
//! person to Files (BACKUP-FLOW, "Never the stick visit").

use super::backup_flow_make::forward;
use super::backup_flow_way_in::{backup_flow_page, press_the_tile};
use super::backup_kef_paper::plug;
use super::{Kit, Run, files_press_visit};

/// Invariant: A stick that arrives while the backup flow brings in its sticks leaves the person on the flow; the same stick arriving on Tools shows its visit on Files.
/// Regression: The stick visit's Show was acted on over the backup flow, pulling the person to Files mid-backup, where `main` dropped it.
/// Owner: app
#[test]
fn a_stick_arriving_over_the_backup_flow_leaves_the_flow_shown() {
    let kit = Kit::with_an_empty_stick();
    for on_the_flow in [true, false] {
        let mut run = Run::start_kit(&kit.0, 480, 640, 286);
        plug(&mut run, false);
        press_the_tile(&mut run);
        forward(&mut run);
        assert_eq!(run.page(), backup_flow_page());
        if !on_the_flow {
            super::backup_flow_way_in::leave_by_back(&mut run);
        }
        let page = run.page();
        plug(&mut run, true);
        assert_eq!(run.page() == page, on_the_flow, "{:?}", run.page());
        assert_eq!(
            run.draws_where(files_press_visit(|_| true)),
            !on_the_flow,
            "the visit"
        );
    }
}
