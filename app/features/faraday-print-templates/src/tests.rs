//! The blank templates' choices: which hold together, and the file each makes (`docs/STARTER.md`
//! §3.8).

use faraday_app_test::TestView;
use faraday_kernel::{Carried, Feature, route};

use crate::{CodexCopy, CopyOnto, Msg, Press, PrintTemplates, State, Template};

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
/// Regression: The Starter offered no codex32 template, so a person could not print a blank card for a share (main's blank templates).
/// Owner: app
#[test]
fn a_length_that_no_longer_holds_a_choice_puts_it_back() {
    let both = [
        Press::Form(Template::Codex32),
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
    assert_eq!(
        name(&[Press::WordCount(12), Press::Copy(CopyOnto::Both)]),
        "faraday-blank-template-12-words-words-seedqr.pdf"
    );
    let codex = Press::Form(Template::Codex32);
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
    let krux = Press::Form(Template::Krux);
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

/// Invariant: A blank template's places are from one to thirteen, the rows the places page holds, and More past thirteen is refused with the sheet not growing.
/// Regression: The Places list kept counting past the 13 rows the PDF's places page holds, and More never stopped (main f3c81f060).
/// Owner: app
#[test]
fn the_places_run_from_one_to_thirteen() {
    let more = vec![Press::More; 20];
    assert_eq!(after(&more).places, 13);
    let fewer = vec![Press::Fewer; 20];
    assert_eq!(after(&fewer).places, 1);
}
