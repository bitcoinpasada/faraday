//! Check a multisig setup's Setup card, pressed as drawn: the check opens on it, with its Scan,
//! and Back or Escape from it leaves (`docs/FLOWS.md`, Check a multisig setup).

use faraday_port::event::{Input, Key};
use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::{Run, go_to};
use crate::{AppPress, Press};

/// The small panel and a wide window.
const SIZES: [(u16, u16, u16); 2] = [(480, 640, 286), (1280, 800, 160)];

pub(super) fn multisig_page() -> (&'static str, u32) {
    let page = faraday_device::anchor(faraday_device::Page::Checks(
        faraday_checks_area::Page::MultisigCheck,
    ));
    (page.scope, page.n)
}

/// The Check page (Home's Check place, or the wide window's own way to it), then its Check a
/// multisig setup row.
pub(super) fn open_the_check(run: &mut Run) {
    go_to(
        run,
        faraday_device::Page::Checks(faraday_checks_area::Page::Check),
        faraday_home::Place::Check,
    );
    run.touch(&Press::App(AppPress::Device(
        faraday_device::Press::Checks(faraday_checks_area::Press::Check(
            faraday_kernel::Tool::MultisigCheck,
        )),
    )));
    run.watch_text();
    assert_eq!(
        run.page(),
        multisig_page(),
        "Check a multisig setup is open"
    );
}

fn shows(run: &Run, want: &str) -> bool {
    run.texts().iter().any(|t| t == want)
}

/// Invariant: Check a multisig setup opens on its Setup card, the first of two, which offers its Scan and not the seed's ways; Back or Escape from it leaves the page. On the small panel and a wide window.
/// Regression: The multisig check opened on the Seed card, so a seed was asked for before any setup could be brought, or the Setup card could not be left.
/// Owner: app
#[test]
fn the_check_opens_on_its_setup_card_and_back_leaves() {
    for size in SIZES {
        for out in [Input::Back, Input::Key(Key::Escape)] {
            let mut run = Run::start_at(size.0, size.1, size.2);
            open_the_check(&mut run);
            assert!(
                run.texts().iter().any(|t| t.contains("Step 1 of 2")),
                "{size:?}: {:?}",
                run.texts()
            );
            assert!(shows(&run, EN.mscheck_scan), "{size:?}: {:?}", run.texts());
            // The card's one way in, its Scan, is the flow's one own press drawn.
            let kinds: Vec<&str> = run.runtime.hits().iter().map(|h| h.press.kind()).collect();
            assert!(
                kinds.contains(&"faraday-present.Own"),
                "{size:?}: {kinds:?}"
            );
            assert!(!shows(&run, EN.entry_type_the_words), "{size:?}");
            run.input(out);
            run.rest();
            assert_ne!(
                run.page(),
                multisig_page(),
                "{size:?}: Back leaves the page"
            );
        }
    }
}
