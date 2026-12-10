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

/// Files with its On the stick card shown: on one column, under its tab.
fn on_the_stick(run: &mut Run) {
    go_to(run, faraday_device::Page::FILES, faraday_home::Place::Files);
    run.rest();
    let tab = files_press(|f| *f == FilesPress::Tab(true));
    if run.runtime.hits().iter().any(|h| tab(&h.press)) {
        run.touch_where(tab);
        run.rest();
    }
}

/// Invariant: On Files the On the stick card says that two sticks of this build are in, or that the stick Faraday started from was not found, as the record is told, and says neither once the medium is known; on the small panel and on a wide screen.
/// Regression: The boot medium told by the adapter was read by no screen, so a PC started with two Faraday sticks in, or with its own not found, kept no settings and said nothing.
/// Owner: app
#[test]
fn files_says_when_the_stick_faraday_started_from_is_not_known() {
    let (two, lost) = (EN.files_boot_two, EN.files_boot_not_found);
    for (w, h, dpi) in [(480, 640, 286), (1366, 768, 96)] {
        let mut run = Run::start_at(w, h, dpi);
        run.watch_text();
        on_the_stick(&mut run);
        assert!(
            !says(&run, two) && !says(&run, lost),
            "{w}x{h}: neither at first"
        );
        told(&mut run, BootMedium::Two);
        assert!(says(&run, two), "{w}x{h}: {:?}", run.texts());
        told(&mut run, BootMedium::NotFound);
        assert!(
            says(&run, lost) && !says(&run, two),
            "{w}x{h}: {:?}",
            run.texts()
        );
        told(&mut run, BootMedium::Known);
        assert!(
            !says(&run, two) && !says(&run, lost),
            "{w}x{h}: {:?}",
            run.texts()
        );
    }
}
