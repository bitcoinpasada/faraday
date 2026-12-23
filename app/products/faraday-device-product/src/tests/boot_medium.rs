//! Files says when the medium Faraday started from is not known (`docs/STICK-IDENTITY.md` §5.2):
//! two sticks of this build were in, or the one it started from was not found, as the device's
//! adapter reads the record and tells it.

use faraday_files_area::FilesPress;
use faraday_fixture_adapters::Scripted;
use faraday_port::storage::BootMedium;
use faraday_strings::EN;

use super::{Run, files_press, go_to};

fn says(run: &Run, line: &str) -> bool {
    run.texts().iter().any(|t| t.contains(line))
}

fn told(run: &mut Run, medium: BootMedium) {
    run.fixtures.input(&[Scripted::BootMedium(medium)]);
    run.settle();
    run.rest();
}

/// Files, on a wide screen or on the small panel's one column; there `stick` picks the tab (On
/// {stick}, else In Faraday).
fn on_files(run: &mut Run, stick: bool) {
    go_to(run, faraday_device::Page::FILES, faraday_home::Place::Files);
    run.rest();
    let tab = files_press(|f| *f == FilesPress::Tab(stick));
    if run.runtime.hits().iter().any(|h| tab(&h.press)) {
        run.touch_where(tab);
        run.rest();
    }
}

/// Invariant: Files says that two sticks of this build are in, or that the stick Faraday started from was not found, as the record is told, across both panes of a wide screen and over both tabs, In Faraday and On the stick, of the small panel's one column, and says neither once the medium is known.
/// Regression: The boot medium told by the adapter was read by no screen, so a PC started with two Faraday sticks in, or with its own not found, kept no settings and said nothing; then the line stood inside On the stick's card and was gone with the other tab.
/// Owner: app
#[test]
fn files_says_when_the_stick_faraday_started_from_is_not_known() {
    let (two, lost) = (EN.files_boot_two, EN.files_boot_not_found);
    // The Pi's panel over both its tabs, and a wide screen, which has no tabs.
    let (small, wide) = ((480, 640, 286), (1366, 768, 96));
    for ((w, h, dpi), stick) in [(small, true), (small, false), (wide, true)] {
            let mut run = Run::start_at(w, h, dpi);
            run.watch_text();
            on_files(&mut run, stick);
            assert!(
                !says(&run, two) && !says(&run, lost),
                "{w}x{h}: neither at first"
            );
            told(&mut run, BootMedium::Two);
            assert!(
                says(&run, two),
                "{w}x{h}, stick tab {stick}: {:?}",
                run.texts()
            );
            told(&mut run, BootMedium::NotFound);
            assert!(
                says(&run, lost) && !says(&run, two),
                "{w}x{h}, stick tab {stick}: {:?}",
                run.texts()
            );
            told(&mut run, BootMedium::Known);
            assert!(
                !says(&run, two) && !says(&run, lost),
                "{w}x{h}, stick tab {stick}: {:?}",
                run.texts()
            );
    }
}
