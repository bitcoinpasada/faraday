//! The destination badges in Faraday Demo: its navigation is filled by the same fill as the
//! device's (`faraday-device`'s `badges`), so the vaults open are a count on Vaults.

use super::{Run, at_the_entries};
use crate::Press;

fn vaults() -> Press {
    Press::App(faraday_online::Press::Open(faraday_online::Page::Vaults(
        faraday_kernel::vaults::Page::Vaults,
    )))
}

/// Turns the ink record on and lets a few frames pass, so what the frame drew can be read.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the badges the frame drew"
)]
fn watch_ink(run: &mut Run) {
    run.runtime.record_ink(true);
    for _ in 0..5 {
        run.fixtures.advance(100);
        run.settle();
    }
}

/// The counts drawn inside the Vaults destination's box.
fn counts_on_vaults(run: &Run) -> Vec<String> {
    let hit = run
        .runtime
        .hits()
        .iter()
        .filter(|h| h.press == vaults())
        .max_by_key(|h| h.layer)
        .expect("the Vaults destination is drawn");
    // The badge sits on the icon's corner, above the box the rail presses.
    let m = 16;
    faraday_app_test::ink_in(
        run.runtime.seen().ink,
        (
            hit.rect.x - m,
            hit.rect.y - m,
            hit.rect.w + 2 * m,
            hit.rect.h + 2 * m,
        ),
    )
    .0
    .into_iter()
    .filter(|t| t.chars().all(|c| c.is_ascii_digit()))
    .collect()
}

/// Invariant: Faraday Demo's Vaults destination carries the count of the vaults open, and none while the only vault is locked.
/// Regression: The Demo's frame built its destinations with no badge, so what was open showed nowhere on its navigation.
/// Owner: app
#[test]
fn the_demos_vaults_destination_carries_the_vaults_open() {
    let mut locked = Run::with_a_vault(faraday_testkit::vault_of_codes(3).unwrap_or_default());
    watch_ink(&mut locked);
    assert!(
        counts_on_vaults(&locked).is_empty(),
        "the vault is locked: no badge"
    );
    let mut open = at_the_entries();
    watch_ink(&mut open);
    assert_eq!(counts_on_vaults(&open), vec!["1".to_string()]);
}
