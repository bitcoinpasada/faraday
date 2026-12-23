//! What a stick pulled does to the Lock sheet it raised (the stick visit's `Pulled`, 09 manifest).

use faraday_fixture_adapters::Scripted;

use super::{Kit, ORDINARY, Run, key_typed_on};

/// Invariant: The Lock sheet a stick raised over a held key goes when the stick is pulled; the person is told "Stick removed", and the sheet does not come back.
/// Regression: The device composite dropped the visit's Pulled, so the Lock sheet stayed up over the page after its stick was out.
/// Owner: app
#[test]
fn the_lock_sheet_a_stick_raised_goes_when_the_stick_is_pulled() {
    let kit = Kit::with_an_empty_stick();
    let stick = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.fixtures.input(&[Scripted::Stick(stick.clone(), false)]);
    run.settle();
    let mut run = key_typed_on(run, ORDINARY);
    run.watch_text();
    run.fixtures.input(&[Scripted::Stick(stick.clone(), true)]);
    run.settle();
    run.rest();
    assert_eq!(run.sheets(), 1, "the Lock sheet is up with the stick in");
    run.fixtures.input(&[Scripted::Stick(stick, false)]);
    run.settle();
    run.rest();
    assert_eq!(run.sheets(), 0, "the stick is out: {:?}", run.texts());
    let said = faraday_text::Text::fill(
        faraday_strings::EN.sticks_changed_removed_only,
        &[faraday_strings::EN.medium_stick],
    );
    // Notes are said one at a time, and the key added is still being said: the page comes to rest
    // under Add sooner than it did, so the stick is pulled that much earlier in that note's time.
    for _ in 0..10 {
        if run.texts().iter().any(|t| t == said.as_str()) {
            break;
        }
        run.rest();
    }
    assert!(
        run.texts().iter().any(|t| t == said.as_str()),
        "removed is said: {:?}",
        run.texts()
    );
}
