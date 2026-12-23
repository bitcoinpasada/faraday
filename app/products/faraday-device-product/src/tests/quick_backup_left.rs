//! The quick paper backup left half way (`docs/BACKUP-FLOW.md` §19.7): Home's lead and the session
//! pane's row open it again on the screen that was left.
//!
//! The walk makes a key, locks and starts again, so it takes over a second.

use faraday_present::{FlowPress, Pressed as _, SessionPress};
use faraday_strings::EN;

use super::backup_release::{key_back_at, locked_with, press};
use super::*;

/// The page's lines but Back's, which names where the page was opened from.
fn lines(run: &mut Run) -> Vec<String> {
    let mut lines = run.page_lines();
    lines.retain(|l| !l.starts_with("Back to "));
    lines
}

/// Invariant: Continue the backup of the key, on Home on the small panel and in the session pane on a wide window, opens the quick paper backup on Make a copy, where it was left.
/// Regression: Home's lead opened the Wallets page and the pane's row the key's details, so the backup under way had to be looked for.
/// Owner: app
#[test]
fn continue_the_backup_opens_the_screen_that_was_left() {
    for size in [(480, 640, 286), (1366, 768, 96)] {
        let (words, carry) = locked_with(|_| Vec::new());
        let run = key_back_at(size, Path::new(""), &words, carry);
        let mut run = making_a_wallet_on(run);
        for _ in 0..3 {
            press(&mut run, &create_flow(FlowPress::continue_hit()));
        }
        let left = run.page();
        let says = lines(&mut run);
        assert!(
            says.iter().any(|l| l.contains(EN.quick_more_ways)),
            "{says:?}"
        );
        run.touch(&Press::App(AppPress::Open(crate::Page::Device(
            faraday_device::Page::Home,
        ))));
        run.rest();
        assert_ne!(run.page(), left);
        run.touch_where(|p| {
            p.kind() == "faraday-home.FinishBackup"
                || session_press(p).is_some_and(|s| matches!(s, SessionPress::FinishBackup(_)))
        });
        run.rest();
        assert_eq!(run.page(), left, "{size:?}: {:?}", run.texts());
        assert_eq!(lines(&mut run), says, "{size:?}");
    }
}
