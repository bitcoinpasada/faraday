//! What the Lock sheet says of the system's randomness, run whole: while the seed is late its
//! seals wait for it, and once a minute has passed without one the system gives none (F102,
//! `docs/OWN-RANDOMNESS.md` §3.5).

use faraday_port::event::Input;
use faraday_strings::EN;

use super::lock_truth::press_lock;
use super::with_a_vault_change;

/// Invariant: With an open vault holding a change and no answer from the system, the Lock sheet says the seals wait for randomness while the seed may still come, and says the system gives no randomness once a minute has passed without it, never both.
/// Regression: The Lock sheet said "Waiting for randomness" for ever on a system that gives none, so the person waited for a seal that could never be made.
/// Owner: app
/// Holds: main `faraday/faraday-core/src/screens/sheets.rs:615` (`randomness_gives_none` on the Lock sheet).
#[test]
fn the_lock_sheet_says_the_system_gives_no_randomness_after_a_minute() {
    let mut run = with_a_vault_change();
    press_lock(&mut run);
    assert_eq!(run.sheets(), 1, "the Lock sheet asks");
    let drawn = run.texts().join(" ");
    assert!(
        drawn.contains(EN.waiting_for_randomness) && !drawn.contains(EN.no_randomness),
        "the seed may still come: {drawn}"
    );
    // The sheet stays open across the minute: the line switches under the person's eyes.
    run.fixtures.advance(60_000);
    run.rest();
    assert_eq!(run.sheets(), 1, "the sheet is still open");
    let drawn = run.texts().join(" ");
    assert!(
        drawn.contains(EN.no_randomness) && !drawn.contains(EN.waiting_for_randomness),
        "a minute passed on the open sheet: {drawn}"
    );
    run.input(Input::Back);
    assert_eq!(run.sheets(), 0, "Back puts the sheet away");

    press_lock(&mut run);
    assert_eq!(run.sheets(), 1, "the Lock sheet asks");
    let drawn = run.texts().join(" ");
    assert!(
        drawn.contains(EN.no_randomness) && !drawn.contains(EN.waiting_for_randomness),
        "a minute without a seed: {drawn}"
    );
    assert!(run.fixtures.kept().is_none(), "nothing locked");
}
