//! The templates' rules: the places a template counts are the places its PDF prints.

use faraday_app_test::{TestView, test_compute};
use faraday_kernel::{Carried, Feature};
use faraday_paper::blank::{BlankCopy, sheet_blank};
use faraday_strings::EN;

use crate::{Msg, Press, PrintTemplates, State};

/// A press as the page takes it: refused, or made.
fn press(state: &mut State, view: &TestView, p: Press) -> bool {
    let msg = Msg::Press(p);
    if view
        .showing(|v, _| PrintTemplates::refuses(state, &msg, v))
        .is_some()
    {
        return false;
    }
    let _ = PrintTemplates::update(state, msg, &view.ctx());
    true
}

/// Invariant: More stops where the template's places page is full, and the PDF has a place line for each place counted.
/// Regression: More stopped at nine places while the places page holds more, or rose past what the PDF prints (main f3c81f060).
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
    let label = format!("({})", EN.pdf_place);
    let lines = |sheet: &str| {
        let pdf = faraday_paper::pdf::sheet(test_compute(), sheet).expect("a PDF");
        pdf.windows(label.len())
            .filter(|w| *w == label.as_bytes())
            .count()
    };
    // What the places page holds: the lines of a sheet asking for far more.
    let full = lines(&sheet_blank(24, BlankCopy::Words, None, "mainnet", 1000));
    assert_eq!(state.places, full, "More stopped short of a full page");
    assert_eq!(lines(&state.sheet()), state.places);
}
