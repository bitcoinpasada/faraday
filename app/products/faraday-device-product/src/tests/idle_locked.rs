//! What the process after an idle lock opens on: the Locked sheet, whether or not the boot stick
//! was in across the lock (05 §7.4, "what was locked"; FLOWS, "Locking").

#![cfg(test)]

use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_port::storage::{Carry, Files};
use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::{Kit, ORDINARY, Run, key_typed_on};

const SIZE: (u16, u16, u16) = (480, 640, 286);

fn sheet_drawn(run: &Run) -> bool {
    run.texts().iter().any(|t| t.as_str() == EN.locked_locked)
}

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn kit(tag: &str, boot: bool) -> Kit {
    let dir = std::env::temp_dir().join(format!(
        "device-product-idle-locked-{tag}-{}",
        std::process::id()
    ));
    let stick = dir.join("boot");
    std::fs::create_dir_all(if boot { &stick } else { &dir }).expect("the kit folder");
    if boot {
        std::fs::write(stick.join("notes.txt"), b"words").expect("the file");
    }
    Kit(dir)
}

/// The process after a lock, on the same kit: it starts from what the lock kept.
fn after(kit: &Kit, locked: &Run) -> Run {
    let kept = locked.fixtures.kept().expect("the lock kept the carry");
    let again = |files: &Files| -> Files {
        files
            .iter()
            .map(|(name, bytes)| {
                (
                    name.clone(),
                    faraday_port::bytes::Bytes::new(bytes.expose().clone()),
                )
            })
            .collect()
    };
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(SIZE.0, SIZE.1, SIZE.2);
    fixtures.carrying(Carry {
        inbox: again(&kept.inbox),
        outbox: again(&kept.outbox),
        kept: again(&kept.kept),
    });
    let mut run = Run::start_with(fixtures, SIZE.0, SIZE.1);
    run.watch_text();
    run.rest();
    run
}

/// The boot stick put in, or pulled.
fn plug(run: &mut Run, put_in: bool) {
    let boot = faraday_port::storage::StickId(faraday_text::Text::of("boot"));
    run.fixtures.input(&[Scripted::Stick(boot, put_in)]);
    run.settle();
    run.rest();
}

/// A key typed in, the boot stick (where there is one) put in over it, and the device left alone
/// until the idle timer locks it.
fn left_until_it_locks(kit: &Kit, boot: bool) -> Run {
    let mut run = Run::start_kit(&kit.0, SIZE.0, SIZE.1, SIZE.2);
    run.watch_text();
    if boot {
        plug(&mut run, false);
    }
    let mut run = key_typed_on(run, ORDINARY);
    if boot {
        plug(&mut run, true);
    }
    for _ in 0..90 {
        if run.fixtures.kept().is_some() {
            return run;
        }
        run.fixtures.advance(60_000);
        run.settle();
    }
    panic!("no idle lock came: {:?}", run.texts());
}

/// Invariant: After the idle timer locks with a key typed in, the next process opens on the Locked sheet and stays up, with the boot stick in as without one.
/// Regression: With the boot stick in, the process after an idle lock ended at once and drew nothing.
/// Owner: app
#[test]
fn the_process_after_an_idle_lock_opens_on_the_locked_sheet_with_the_boot_stick_in() {
    for boot in [false, true] {
        let kit = kit(if boot { "boot" } else { "none" }, boot);
        let locked = left_until_it_locks(&kit, boot);
        let run = after(&kit, &locked);
        assert!(
            sheet_drawn(&run),
            "boot stick in: {boot}: {:?}",
            run.texts()
        );
    }
}

/// Invariant: A boot stick first seen by the process after an idle lock lists its files there and the process stays up, under the Locked sheet, for the whole idle time again.
/// Regression: The idle time the lock carried counted toward the next lock, so a stick first listed after an idle lock locked the device again at once, over and over, with nothing on the screen.
/// Owner: app
#[test]
fn a_boot_stick_first_seen_after_an_idle_lock_does_not_lock_the_device_again() {
    let none = kit("late-none", false);
    let locked = left_until_it_locks(&none, false);
    let with = kit("late-boot", true);
    let mut run = after(&with, &locked);
    assert!(sheet_drawn(&run), "{:?}", run.texts());
    run.fixtures.advance(60_000);
    run.settle();
    run.rest();
    assert!(sheet_drawn(&run), "a minute on: {:?}", run.texts());
    run.touch_where(|p| p.kind() == "faraday-power.Away");
    run.rest();
    assert!(
        run.draws_where(|p| p.kind() == "faraday-boot-import.Tick"),
        "the stick's files are listed: {:?}",
        run.texts()
    );
}
