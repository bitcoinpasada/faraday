//! In Faraday Demo the last stick pulled with Files shown unlocks the vault sealed for the visit,
//! run whole by the stick put in and pulled (`docs/FLOWS.md`, "Pulling the stick"; `main`'s
//! `visit_pulled`).

use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_port::bytes::Bytes;
use faraday_port::storage::{Carry, StickId};
use faraday_text::Text;

use super::{Press, Run};

/// The Unlock card's own press.
fn unlock() -> Press {
    Press::Vaults(faraday_vaults::Press::Unlock(
        faraday_vault_unlock::Press::Unlock,
    ))
}

/// Invariant: In Faraday Demo, a stick put in over a clean session shows Files, and pulling it unlocks the vault waiting in the Outbox for the stick: its Unlock card comes up where none stood while the stick was in.
/// Regression: The Demo dropped the pull, so a vault sealed for a stick's visit stayed shut with nothing on screen to open it (main's visit_unlocks).
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn pulling_the_stick_unlocks_the_vault_in_the_demo() {
    // The kit folder goes when the test ends, failed or not.
    struct Kit(std::path::PathBuf);
    impl Drop for Kit {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let kit = Kit(std::env::temp_dir().join(format!("demo-product-pull-{}", std::process::id())));
    std::fs::create_dir_all(kit.0.join("stick")).expect("the kit folder");
    let stick = StickId(Text::of("stick"));
    let mut fixtures = Fixtures::demo(&kit.0);
    fixtures.display_of(1024, 600, 170);
    fixtures.carrying(Carry {
        inbox: Vec::new(),
        outbox: vec![(
            Text::of("test.kdbx"),
            Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
        )],
        kept: Vec::new(),
    });
    let mut run = Run::start_fixtures(fixtures);
    run.fixtures.input(&[Scripted::Stick(stick.clone(), true)]);
    run.settle();
    for _ in 0..6 {
        run.fixtures.advance(100);
        run.settle();
    }
    assert!(!run.on_screen(&unlock()), "no Unlock while the stick is in");
    run.fixtures.input(&[Scripted::Stick(stick, false)]);
    run.settle();
    for _ in 0..6 {
        run.fixtures.advance(100);
        run.settle();
    }
    assert!(run.on_screen(&unlock()), "the Unlock card is up");
}
