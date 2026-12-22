//! The blank templates' rules (`docs/STARTER.md` §3.8): which choices hold together, the file
//! each makes, and that the places a template counts are the places its PDF prints.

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
/// Regression: The Starter offered no codex32 template, so a person could not print a blank card for a share.
/// Owner: app
#[test]
fn a_length_that_no_longer_holds_a_choice_puts_it_back() {
    let both = [
        Press::Template(Template::Codex32),
        Press::CodexCopy(CodexCopy::Both),
        Press::Worksheets(true),
    ];
    let mut at_74 = both.to_vec();
    at_74.push(Press::Length(74));
    let state = after(&at_74);
    assert_eq!(
        state.file_name(),
        "faraday-blank-template-codex32-74-chars-string-worksheets.pdf"
    );
    let mut at_127 = at_74.clone();
    at_127.push(Press::Length(127));
    let state = after(&at_127);
    assert_eq!(
        state.file_name(),
        "faraday-blank-template-codex32-127-chars-string.pdf"
    );
    // Not at 127: the grid and the worksheets are refused there, and back at 48 they are not
    // there to find again.
    let mut asked = at_127.clone();
    asked.extend([Press::CodexCopy(CodexCopy::Grids), Press::Worksheets(true)]);
    assert_eq!(after(&asked).file_name(), state.file_name());
    asked.push(Press::Length(48));
    assert_eq!(
        after(&asked).file_name(),
        "faraday-blank-template-codex32-48-chars-string.pdf"
    );
}

/// Invariant: Each form's choices make the file name of main's template: the words by count and copy, codex32 by length, copy and worksheets, a Krux code by size.
/// Regression: The Starter named every blank template as the BIP-39 words' one.
/// Owner: app
#[test]
fn each_choice_makes_main_s_file_name() {
    let name = |presses: &[Press]| after(presses).file_name();
    for words in [12, 24] {
        for (copy, part) in [
            (CopyOnto::Words, "words"),
            (CopyOnto::SeedQr, "seedqr"),
            (CopyOnto::Both, "words-seedqr"),
        ] {
            assert_eq!(
                name(&[Press::WordCount(words), Press::Copy(copy)]),
                format!("faraday-blank-template-{words}-words-{part}.pdf")
            );
        }
    }
    let codex = Press::Template(Template::Codex32);
    for (copy, part) in [
        (CodexCopy::String, "string"),
        (CodexCopy::Codex32Qr, "codex32qr"),
        (CodexCopy::Both, "string-codex32qr"),
        (CodexCopy::Grids, "codex32qr-4"),
    ] {
        assert_eq!(
            name(&[codex.clone(), Press::CodexCopy(copy)]),
            format!("faraday-blank-template-codex32-48-chars-{part}.pdf")
        );
    }
    assert_eq!(
        name(&[codex, Press::Worksheets(true)]),
        "faraday-blank-template-codex32-48-chars-string-worksheets.pdf"
    );
    let krux = Press::Template(Template::Krux);
    for side in [25, 29, 33, 37] {
        assert_eq!(
            name(&[krux.clone(), Press::Size(side)]),
            format!("faraday-blank-template-krux-code-{side}x{side}.pdf")
        );
    }
    // A size that is none of the four changes nothing.
    assert_eq!(
        name(&[krux, Press::Size(31)]),
        "faraday-blank-template-krux-code-33x33.pdf"
    );
}

/// The pages of a PDF this writer made.
fn pages(pdf: &[u8]) -> usize {
    String::from_utf8_lossy(pdf)
        .matches("/Type /Page /Parent")
        .count()
}

/// Invariant: Each form's choices make a PDF of the pages main's template of that form has.
/// Regression: A form's sheet file named a kind or a field the PDF writer does not read, so its template was not made or was made at its default size.
/// Owner: app
#[test]
fn each_form_makes_its_pdf() {
    let made = |presses: &[Press]| {
        let sheet = after(presses).sheet();
        pages(&faraday_paper::pdf::sheet(test_compute(), &sheet).expect("a PDF"))
    };
    assert_eq!(made(&[]), 3);
    assert_eq!(made(&[Press::Template(Template::Krux)]), 2);
    assert_eq!(made(&[Press::Template(Template::Codex32)]), 2);
    // The choice is in the file made: no two sizes make the same one.
    let sizes: Vec<Vec<u8>> = [25, 29, 33, 37]
        .iter()
        .map(|&n| {
            let sheet = after(&[Press::Template(Template::Krux), Press::Size(n)]).sheet();
            faraday_paper::pdf::sheet(test_compute(), &sheet).expect("a PDF")
        })
        .collect();
    for (i, pdf) in sizes.iter().enumerate() {
        assert!(!sizes[..i].contains(pdf));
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
    for next in [
        Msg::Press(Press::Template(Template::Krux)),
        Msg::Press(Press::Size(29)),
        Msg::Press(Press::More),
        Msg::Shown,
    ] {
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
