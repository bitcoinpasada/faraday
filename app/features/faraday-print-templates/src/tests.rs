//! The blank templates' rules (`docs/STARTER.md` §3.8): which choices hold together, that each
//! choice is in the PDF made, and that the places a template counts are the places it prints.

use faraday_app_test::{TestView, test_compute};
use faraday_kernel::{Carried, Feature, route};
use faraday_paper::blank::{BlankCopy, sheet_blank};
use faraday_port::Text;
use faraday_port::ask::Failure;
use faraday_strings::EN;

use crate::{CodexCopy, CopyOnto, Msg, Press, PrintTemplates, State, Template};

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

/// A page at its start, then each press in order.
fn after(presses: &[Press]) -> State {
    let view = TestView::demo();
    let cx = view.ctx();
    let mut state = <PrintTemplates as Feature>::start(&mut Carried::empty(), &cx).0;
    for press in presses {
        let _ = route::<PrintTemplates>(&mut state, Msg::Press(press.clone()), &cx);
    }
    state
}

/// Invariant: A codex32 length that no longer holds a choice puts it back: the Codex32QR grids go back to the string off 48 characters, the worksheets to none at 127, and neither comes back with the length.
/// Regression: A card of 74 or 127 characters is printed with the 48-character grid, or a 127-character one with worksheets the booklet does not have.
/// Owner: app
#[test]
fn a_length_that_no_longer_holds_a_choice_puts_it_back() {
    let codex = Press::Template(Template::Codex32);
    let chosen = [
        codex.clone(),
        Press::CodexCopy(CodexCopy::Both),
        Press::Worksheets(true),
    ];
    let then = |more: &[Press]| {
        let mut presses = chosen.to_vec();
        presses.extend_from_slice(more);
        after(&presses).sheet()
    };
    let plain = |more: &[Press]| {
        let mut presses = vec![codex.clone()];
        presses.extend_from_slice(more);
        after(&presses).sheet()
    };
    // At 74 the grid goes and the worksheets stay.
    assert_eq!(
        then(&[Press::Length(74)]),
        plain(&[Press::Length(74), Press::Worksheets(true)])
    );
    // At 127 both go, neither can be asked for, and back at 48 neither returns.
    let asked = [
        Press::Length(127),
        Press::CodexCopy(CodexCopy::Grids),
        Press::Worksheets(true),
    ];
    assert_eq!(then(&asked), plain(&[Press::Length(127)]));
    let mut back = asked.to_vec();
    back.push(Press::Length(48));
    assert_eq!(then(&back), plain(&[]));
}

/// Invariant: Each choice of each form is in the PDF made: the word count and what is copied, the codex32 length, copy and worksheets, the Krux code's size, and the places.
/// Regression: The sheet file writes a field the PDF writer does not read, so the template is made at its default whatever was chosen.
/// Owner: app
#[test]
fn each_choice_changes_the_pdf_made() {
    let made = |presses: &[Press]| {
        let sheet = after(presses).sheet();
        faraday_paper::pdf::sheet(test_compute(), &sheet).expect("a PDF")
    };
    let words = Press::Template(Template::Words);
    let codex = Press::Template(Template::Codex32);
    let krux = Press::Template(Template::Krux);
    for (form, choice) in [
        (&words, Press::WordCount(12)),
        (&words, Press::Copy(CopyOnto::SeedQr)),
        (&words, Press::Copy(CopyOnto::Both)),
        (&words, Press::More),
        (&codex, Press::Length(74)),
        (&codex, Press::CodexCopy(CodexCopy::Codex32Qr)),
        (&codex, Press::CodexCopy(CodexCopy::Both)),
        (&codex, Press::CodexCopy(CodexCopy::Grids)),
        (&codex, Press::Worksheets(true)),
        (&codex, Press::More),
        (&krux, Press::Size(25)),
        (&krux, Press::More),
    ] {
        let chosen = [form.clone(), choice];
        assert!(
            made(std::slice::from_ref(form)) != made(&chosen),
            "{}",
            after(&chosen).sheet()
        );
    }
}

/// Invariant: What the page says of a save goes when a choice changes or the page is opened again, so Open it never offers a file the choices no longer make.
/// Regression: The Saved line and Open it stayed under the choices of another template.
/// Owner: app
#[test]
fn what_was_said_of_a_save_goes_with_a_choice_or_a_new_visit() {
    let view = TestView::demo();
    let cx = view.ctx();
    let mut state = after(&[]);
    let told = |state: &mut State, msg: Msg| {
        let _ = route::<PrintTemplates>(state, msg, &cx);
    };
    let saved = || Msg::Saved(Ok(Text::of("/downloads/a.pdf")));
    for next in [Msg::Press(Press::Template(Template::Krux)), Msg::Shown] {
        told(&mut state, Msg::Press(Press::Save));
        told(&mut state, saved());
        // A print leaves what was said of the save.
        told(&mut state, Msg::Press(Press::Print));
        told(&mut state, Msg::Printed(Ok(Text::of("a.pdf"))));
        assert!(state.saved.is_some());
        told(&mut state, next);
        assert!(state.saved.is_none() && !state.failed);
    }
    // A refused save is said, with nothing to open, until the next choice.
    told(&mut state, Msg::Press(Press::Save));
    told(&mut state, Msg::Saved(Err(Failure::Unavailable)));
    assert!(state.saved.is_none() && state.failed);
    told(&mut state, Msg::Press(Press::Fewer));
    assert!(!state.failed);
}
