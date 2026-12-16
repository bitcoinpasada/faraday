//! The page the device lands on after start with the boot stick in, run whole from a fixture
//! boot stick (a folder named `boot`): Files on the import's list when the stick holds a file to
//! bring in, Home when it holds nothing of the person's.

#![cfg(test)]

use faraday_present::Pressed as _;

use super::{Kit, Run, files_press_visit, go_to};

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
pub(super) fn kit(tag: &str, files: &[(&str, &[u8])]) -> Kit {
    let dir = std::env::temp_dir().join(format!(
        "device-product-boot-landing-{tag}-{}",
        std::process::id()
    ));
    let boot = dir.join("boot");
    std::fs::create_dir_all(&boot).expect("the kit folder");
    for (name, body) in files {
        std::fs::write(boot.join(name), body).expect("the file");
    }
    Kit(dir)
}

/// The small panel's menu, a phone-size window's bar and the wide layout's sidebar.
const SIZES: [(u16, u16, u16); 3] = [(480, 640, 286), (400, 800, 160), (1366, 768, 96)];

fn started(kit: &Kit, (w, h, dpi): (u16, u16, u16)) -> Run {
    let mut run = Run::start_kit(&kit.0, w, h, dpi);
    run.watch_text();
    run.rest();
    run
}

fn anchor(page: faraday_device::Page) -> (&'static str, u32) {
    let a = faraday_device::anchor(page);
    (a.scope, a.n)
}

fn on_files(run: &Run) -> bool {
    run.page() == anchor(faraday_device::Page::FILES)
}

fn on_home(run: &Run) -> bool {
    run.page() == anchor(faraday_device::Page::Home)
}

/// Whether the import's list is drawn: its ticked rows.
fn list_drawn(run: &Run) -> bool {
    run.runtime
        .hits()
        .iter()
        .any(|h| h.press.kind() == "faraday-boot-import.Tick")
}

/// Invariant: A boot stick holding a file to bring in lands the person on Files with the import's list up, whichever the layout; one holding nothing, or only the settings file, lands on Home.
/// Regression: The list stood on Files only once the person opened it, and a boot stick the person never put a file on opened Files at the start.
/// Owner: app
#[test]
fn a_boot_stick_with_a_file_to_bring_in_lands_on_files_and_an_empty_one_on_home() {
    for size in SIZES {
        let tag = size.0.to_string();
        let with = started(
            &kit(&format!("with{tag}"), &[("notes.txt", b"words")]),
            size,
        );
        assert!(on_files(&with), "{size:?}: Files, got {:?}", with.page());
        assert!(list_drawn(&with), "{size:?}: the list: {:?}", with.texts());
        for (name, files) in [
            ("none", Vec::new()),
            ("settings", vec![("faraday-settings.txt", &b""[..])]),
        ] {
            let without = started(&kit(&format!("{name}{tag}"), &files), size);
            assert!(
                on_home(&without),
                "{size:?} with {name}: Home, got {:?}",
                without.page()
            );
            assert!(!list_drawn(&without));
        }
    }
}

/// Invariant: Later on the boot import's list leaves Files for Home, and the stick is still waiting there: Files opened again draws the stick's own card, not the list.
/// Regression: The list's Later did nothing once Files opened itself at the start.
/// Owner: app
#[test]
fn later_on_the_boot_list_goes_home_and_files_opened_again_shows_the_stick() {
    for size in SIZES {
        let mut run = started(
            &kit(&format!("later{}", size.0), &[("notes.txt", b"words")]),
            size,
        );
        assert!(on_files(&run) && list_drawn(&run), "{size:?}");
        run.touch_where(|p| p.kind() == "faraday-boot-import.Later");
        run.rest();
        assert!(on_home(&run), "{size:?}: Home, got {:?}", run.page());
        go_to(
            &mut run,
            faraday_device::Page::FILES,
            faraday_home::Place::Files,
        );
        run.rest();
        assert!(on_files(&run), "{size:?}: Files, got {:?}", run.page());
        assert!(!list_drawn(&run), "{size:?}: the list came back");
        assert!(
            run.runtime
                .hits()
                .iter()
                .any(|h| files_press_visit(|_| true)(&h.press)),
            "{size:?}: the stick's own card: {:?}",
            run.texts()
        );
    }
}
