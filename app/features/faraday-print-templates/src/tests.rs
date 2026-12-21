//! The templates' rules: the places a template counts are the places its PDF prints.

use faraday_app_test::{TestView, test_compute};
use faraday_kernel::{Carried, Feature};
use faraday_strings::EN;

use crate::{Msg, Press, PrintTemplates, State};

/// A press as the page takes it: refused, or made.
fn press(state: &mut State, view: &TestView, p: Press) -> bool {
    let msg = Msg::Press(p);
    if view.showing(|v, _| PrintTemplates::refuses(state, &msg, v)).is_some() {
        return false;
    }
    let _ = PrintTemplates::update(state, msg, &view.ctx());
    true
}

/// Invariant: More stops at a count of places, and the template's PDF has a place line for each place counted.
/// Regression: More rose without end while the PDF printed no more than its places page holds (main f3c81f060).
/// Owner: app
#[test]
fn more_stops_where_every_place_counted_is_printed() {
    let view = TestView::demo();
    let mut state = PrintTemplates::start(&mut Carried::empty(), &view.ctx()).0;
    let mut presses = 0;
    while press(&mut state, &view, Press::More) {
        presses += 1;
        assert!(presses < 100, "More is never refused");
    }
    let pdf = faraday_paper::pdf::sheet(test_compute(), &state.sheet()).expect("a PDF");
    let label = format!("({})", EN.pdf_place);
    let lines = pdf.windows(label.len()).filter(|w| *w == label.as_bytes()).count();
    assert!(state.places > 2, "More added no place");
    assert_eq!(lines, state.places);
}
