//! What Faraday Demo shows after an idle lock: the Locked sheet, with the boot stick in as without
//! one, as on the device (05 §7.4, "what was locked").

#![cfg(test)]

use std::sync::Arc;

use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_runtime::{Runtime, Workers};
use faraday_strings::EN;

use super::{NoWake, Run};
use crate::{Demo, DemoOptions};

/// The kit folder with a boot stick in it that holds a file to bring in; it goes when the test
/// ends, failed or not.
struct Kit(std::path::PathBuf);

impl Kit {
    #[expect(
        clippy::disallowed_methods,
        reason = "the fixture stick is a folder the test makes and takes away"
    )]
    fn with_a_boot_stick() -> Kit {
        let dir =
            std::env::temp_dir().join(format!("demo-product-idle-locked-{}", std::process::id()));
        let boot = dir.join("boot");
        std::fs::create_dir_all(&boot).expect("the kit folder");
        std::fs::write(boot.join("notes.txt"), b"words").expect("the file");
        Kit(dir)
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
impl Drop for Kit {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The boot stick put in, or pulled.
fn plug(run: &mut Run, put_in: bool) {
    let boot = faraday_port::storage::StickId(faraday_port::Text::of("boot"));
    run.fixtures.input(&[Scripted::Stick(boot, put_in)]);
    run.settle();
}

#[expect(
    clippy::disallowed_methods,
    reason = "the test reads the text the page drew"
)]
fn start(kit: &Kit) -> Run {
    let mut fixtures = Fixtures::demo(&kit.0);
    fixtures.display_of(1024, 600, 170);
    let demo = Demo::new(DemoOptions {
        text: None,
        transfer: false,
    });
    let mut run = Run {
        runtime: Runtime::new(demo, Arc::new(NoWake), Workers::Inline),
        fixtures,
        last: Vec::new(),
    };
    run.settle();
    run.runtime.record_ink(true);
    run
}

/// Invariant: After the idle timer locks Faraday Demo with samples loaded and the boot stick in, the Locked sheet is drawn.
/// Regression: With a stick in, the idle lock's mark did not reach the app built after it, so the Demo stood on Home with its samples gone and no word that it had locked. The device's bug, held by its product's own idle_locked.rs: the Demo rebuilds in the same process, so this test holds the Demo's sheet and passed before the fix too.
/// Owner: app
#[test]
fn the_demo_after_an_idle_lock_shows_the_locked_sheet_with_the_boot_stick_in() {
    let kit = Kit::with_a_boot_stick();
    let mut run = start(&kit);
    plug(&mut run, false);
    run.load_samples();
    plug(&mut run, true);
    let mut seen = Vec::new();
    for _ in 0..40 {
        run.fixtures.advance(60_000);
        run.settle();
        seen = faraday_app_test::ink_texts(run.runtime.seen().ink);
        if seen.iter().any(|t| t == EN.locked_locked) {
            break;
        }
    }
    assert!(seen.iter().any(|t| t == EN.locked_locked), "{seen:?}");
}
