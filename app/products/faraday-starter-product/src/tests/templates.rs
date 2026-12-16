//! The Starter's blank templates and the files dropped on its window, as a person does them: the
//! Form row, Save, Print and Open it, and a file dropped where Transfer is not shown.

use std::path::Path;

use faraday_fixture_adapters::Fixtures;
use faraday_make_stick::{Boot, Making, Press as Own};
use faraday_port::Text;
use faraday_port::ask::Failure;
use faraday_port::host::Openable;
use faraday_print_templates::{CodexCopy, CopyOnto, Press as Tpl, Template};
use faraday_starter::{Page, Tool};
use faraday_strings::EN;

use super::Run;
use super::make_stick::{outside, start, to_what};
use crate::Press;

const DOWNLOADS: &str = "/downloads";

fn tpl(p: Tpl) -> impl Fn(&Press) -> bool {
    outside(faraday_starter::Press::Templates(p))
}

/// A run at the Blank templates page of a computer whose Downloads folder is empty.
fn at_templates() -> Run {
    let mut fixtures = Fixtures::starter(Path::new(""));
    fixtures.downloads(&[]);
    let mut run = Run::start_with(fixtures);
    run.record_ink();
    run.touch_where(outside(faraday_starter::Press::Open(Page::Tools)));
    run.touch_where(outside(faraday_starter::Press::Tool(Tool::Templates)));
    run
}

/// The pages of a PDF this writer made.
fn pages(pdf: &[u8]) -> usize {
    String::from_utf8_lossy(pdf)
        .matches("/Type /Page /Parent")
        .count()
}

/// Whether the window says a line that starts as `line` does with `first` at its `{}`.
fn says_starting(run: &Run, line: &str, first: &str) -> bool {
    let start = line.replace("{}", first);
    let start = start.split("{}").next().unwrap_or_default().to_owned();
    run.texts().iter().any(|t| t.starts_with(&start))
}

/// Invariant: A codex32 template with the worksheets saves under main's name with the pages its choices make; a second save is named "(2)" over the same bytes, Print hands the viewer those bytes as a sheet that holds no secret, and Open it asks the system to open the saved file.
/// Regression: The Starter's blank templates had only the BIP-39 words' sheet, no Form row, and Open it after a save did not exist.
/// Owner: app
#[test]
fn a_codex32_template_saves_prints_and_opens() {
    let mut run = at_templates();
    run.fixtures.opens(Ok(()));
    run.touch_where(tpl(Tpl::Form(Template::Codex32)));
    run.touch_where(tpl(Tpl::Length(74)));
    run.touch_where(tpl(Tpl::Worksheets(true)));
    run.touch_where(tpl(Tpl::Save));
    let name = "faraday-blank-template-codex32-74-chars-string-worksheets.pdf";
    assert_eq!(run.fixtures.saved(), [name]);
    let pdf = run.fixtures.download(name).expect("saved").to_vec();
    assert!(pdf.starts_with(b"%PDF"));
    assert_eq!(pages(&pdf), 9);
    let path = format!("{DOWNLOADS}/{name}");
    assert!(run.says(EN.starter_tpl_saved, &path), "{:?}", run.texts());
    run.touch_where(tpl(Tpl::Save));
    let second = "faraday-blank-template-codex32-74-chars-string-worksheets (2).pdf";
    assert_eq!(run.fixtures.saved(), [name, second]);
    assert_eq!(run.fixtures.download(second), Some(&pdf[..]));
    // Print makes the same bytes, and the viewer's job holds no secret.
    run.touch_where(tpl(Tpl::Print));
    assert_eq!(run.fixtures.printed(), [(Text::of(name), false)]);
    assert_eq!(run.fixtures.printed_pdfs(), [pdf.clone()]);
    // Open it, after the print has cleared the saved line, is offered by the next save only.
    assert!(!run.on_screen_where(tpl(Tpl::Open)));
    run.touch_where(tpl(Tpl::Save));
    assert!(run.on_screen_where(tpl(Tpl::Open)));
    run.touch_where(tpl(Tpl::Open));
    let third =
        format!("{DOWNLOADS}/faraday-blank-template-codex32-74-chars-string-worksheets (3).pdf");
    assert_eq!(run.fixtures.opened(), [Openable::File(Text::of(&third))]);
    assert!(
        !says_starting(&run, EN.starter_tpl_not_opened, ""),
        "{:?}",
        run.texts()
    );
    // A viewer that does not open it is said.
    run.fixtures.opens(Err(Failure::Unavailable));
    run.touch_where(tpl(Tpl::Open));
    assert!(
        says_starting(&run, EN.starter_tpl_not_opened, ""),
        "{:?}",
        run.texts()
    );
}

/// Invariant: Each form's choices save under their own name: the words by count and copy, a Krux code by size, and a codex32 length that no longer holds the grid saves as the string.
/// Regression: Every blank template saved under the words' name whatever the Form row said.
/// Owner: app
#[test]
fn each_form_saves_under_its_own_name() {
    let mut run = at_templates();
    for (words, copy) in [(12, CopyOnto::Both), (24, CopyOnto::SeedQr)] {
        run.touch_where(tpl(Tpl::WordCount(words)));
        run.touch_where(tpl(Tpl::Copy(copy)));
        run.touch_where(tpl(Tpl::Save));
    }
    run.touch_where(tpl(Tpl::Form(Template::Krux)));
    run.touch_where(tpl(Tpl::Size(29)));
    run.touch_where(tpl(Tpl::Save));
    run.touch_where(tpl(Tpl::Form(Template::Codex32)));
    run.touch_where(tpl(Tpl::CodexCopy(CodexCopy::Grids)));
    run.touch_where(tpl(Tpl::Length(127)));
    run.touch_where(tpl(Tpl::Save));
    assert_eq!(
        run.fixtures.saved(),
        [
            "faraday-blank-template-12-words-words-seedqr.pdf",
            "faraday-blank-template-24-words-seedqr.pdf",
            "faraday-blank-template-krux-code-29x29.pdf",
            "faraday-blank-template-codex32-127-chars-string.pdf",
        ]
    );
    let krux = run
        .fixtures
        .download("faraday-blank-template-krux-code-29x29.pdf")
        .expect("saved");
    assert_eq!(pages(krux), 2);
}

/// Invariant: A save the computer refuses is said, offers no Open it and writes nothing.
/// Regression: A refused save showed Saved with a path that was not there.
/// Owner: app
#[test]
fn a_refused_save_is_said_and_offers_no_open() {
    let mut run = at_templates();
    run.fixtures.saves_refused(Some(Failure::Unavailable));
    run.touch_where(tpl(Tpl::Save));
    assert!(run.fixtures.saved().is_empty());
    assert!(
        run.texts().iter().any(|t| t == EN.starter_tpl_not_saved),
        "{:?}",
        run.texts()
    );
    assert!(!run.on_screen_where(tpl(Tpl::Open)));
}

/// A run at the Starter's Home with `files` in Downloads, the image found.
fn with_downloads(files: &[(&str, &[u8])]) -> Run {
    let mut fixtures = Fixtures::starter(Path::new(""));
    fixtures.downloads(files);
    let mut run = Run::start_with(fixtures);
    run.record_ink();
    run
}

/// Invariant: A file dropped on the window on any page but Transfer's, and with the Demo not shown, is put to Make's finder with the images in Downloads, and the finder keeps it for the flows that follow; one dropped on Transfer is sent and not put to the finder.
/// Regression: A file dropped on the Starter's window was taken by Transfer alone, so a stick image dropped from another folder was never found.
/// Owner: app
#[test]
fn a_dropped_file_is_put_to_the_finder_where_transfer_is_not_shown() {
    let mut run = with_downloads(&[("faraday-stick.img.xz", b"an image")]);
    let searched = run.fixtures.image_searches().len();
    run.fixtures.drop_file("faraday-stick.img.xz");
    run.settle();
    let dropped = Text::of(&format!("{DOWNLOADS}/faraday-stick.img.xz"));
    let searches = run.fixtures.image_searches();
    assert_eq!(searches.len(), searched + 1);
    assert_eq!(searches.last(), Some(&vec![dropped.duplicate()]));
    // A flow begun after it looks at the file too.
    run.touch_where(outside(faraday_starter::Press::Begin(Making::Stick)));
    assert_eq!(
        run.fixtures.image_searches().last(),
        Some(&vec![dropped.duplicate()])
    );
    // On Transfer the file is sent, not put to the finder.
    let mut run = with_downloads(&[("notes.txt", b"lunch at noon")]);
    run.touch_where(outside(faraday_starter::Press::Open(Page::Tools)));
    run.touch_where(outside(faraday_starter::Press::Tool(Tool::Transfer)));
    let searched = run.fixtures.image_searches().len();
    run.fixtures.drop_file("notes.txt");
    run.settle();
    assert_eq!(run.fixtures.image_searches().len(), searched);
}

/// Invariant: A file dropped on What to write? with One I signed ticked is checked as a boot file tapped; with the release's boot file ticked it is looked at as an image only.
/// Regression: A signed boot file dropped on the window was never checked, as it is on main.
/// Owner: app
#[test]
fn a_dropped_file_is_checked_as_a_boot_file_where_one_i_signed_is_ticked() {
    let mut run = start();
    run.fixtures.downloads(&[("signed.efi", b"a boot file")]);
    run.settle();
    to_what(&mut run);
    run.fixtures.drop_file("signed.efi");
    run.settle();
    assert!(
        run.fixtures.boot_checks().is_empty(),
        "the release's own is ticked"
    );
    run.touch_where(outside(faraday_starter::Press::Make(
        faraday_present::FlowPress::Own(Own::Boot(Boot::Signed)),
    )));
    run.fixtures.drop_file("signed.efi");
    run.settle();
    assert_eq!(
        run.fixtures.boot_checks(),
        [Text::of(&format!("{DOWNLOADS}/signed.efi"))]
    );
}
