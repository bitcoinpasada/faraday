//! The page Faraday Demo lands on at the start with the boot stick in (a folder named `boot`):
//! Files on the import's list when the stick holds a file to bring in, Home when it holds nothing
//! of the person's.

#![cfg(test)]

use std::path::PathBuf;

use faraday_fixture_adapters::Fixtures;
use faraday_present::Pressed as _;

use super::Run;

/// The kit folder goes when the test ends, failed or not.
struct Kit(PathBuf);

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
impl Drop for Kit {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn kit(tag: &str, files: &[(&str, &[u8])]) -> Kit {
    let dir = std::env::temp_dir().join(format!(
        "demo-product-boot-landing-{tag}-{}",
        std::process::id()
    ));
    let boot = dir.join("boot");
    std::fs::create_dir_all(&boot).expect("the kit folder");
    for (name, body) in files {
        std::fs::write(boot.join(name), body).expect("the file");
    }
    Kit(dir)
}

fn started(kit: &Kit) -> Run {
    let mut fixtures = Fixtures::demo(&kit.0);
    fixtures.display_of(1024, 600, 170);
    Run::start_fixtures(fixtures)
}

fn anchor(page: faraday_device::Page) -> (&'static str, u32) {
    let a = faraday_device::anchor(page);
    (a.scope, a.n)
}

fn list_drawn(run: &Run) -> bool {
    run.runtime
        .hits()
        .iter()
        .any(|h| h.press.kind() == "faraday-boot-import.Tick")
}

/// Invariant: Faraday Demo with a boot stick holding a file to bring in lands on Files with the import's list up; with a boot stick holding nothing, or only the settings file, it lands on Home.
/// Regression: The Demo opened Files at the start for a boot stick it should have left Home for, and never opened the list for one with a file.
/// Owner: app
#[test]
fn the_demo_lands_on_files_for_a_file_to_bring_in_and_on_home_for_none() {
    let with = started(&kit("with", &[("notes.txt", b"words")]));
    assert_eq!(with.page(), anchor(faraday_device::Page::FILES));
    assert!(list_drawn(&with));
    for (name, files) in [
        ("none", Vec::new()),
        ("settings", vec![("faraday-settings.txt", &b""[..])]),
    ] {
        let without = started(&kit(name, &files));
        assert_eq!(without.page(), anchor(faraday_device::Page::Home), "{name}");
        assert!(!list_drawn(&without), "{name}");
    }
}
