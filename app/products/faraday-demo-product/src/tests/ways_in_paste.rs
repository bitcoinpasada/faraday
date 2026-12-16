//! Ctrl+V into the ways in's typed forms in Faraday Demo, which has a clipboard: the clipboard's
//! text goes into the part's text field as typed, a share as lower case words, a key as one line,
//! and what the field would refuse typed is not taken. Run whole by drawn presses and keys.

use faraday_forms::Form;
use faraday_port::event::{Input, Key};

use super::Run;
use crate::Press;

/// BIP 32's test vector 1, the master extended private key as the test networks write it (the
/// Demo's session is Practice's), and its fingerprint.
const XPRV: &str = "tprv8ZgxMBicQKsPeDgjzdC36fs6bMjGApWDNLR9erAXMs5skhMv36j9MV5ecvfavji5khqjWaWSFhN3YcCUUdiKH6isR4Pwy3U5y5egddBr16m";
const FINGERPRINT: &str = "3442193e";

/// SLIP-39's published vector 4, a share of its 2-of-3 set.
const SHARE: &str = "shadow pistol academic always adequate wildlife fancy gross oasis cylinder \
    mustang wrist rescue view short owner flip making coding armed";

fn add_key(is: impl Fn(&faraday_add_key::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(
                faraday_keys_area::Press::AddKey(a)
            ))) if is(a)
        )
    }
}

fn settle(run: &mut Run) {
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
}

fn texts(run: &Run) -> Vec<String> {
    faraday_app_test::ink_texts(run.runtime.seen().ink)
}

fn drawn(run: &Run) -> String {
    texts(run).join(" ")
}

/// Add a key on `form`, opened from Tools by drawn hits, its Other forms opened first where the
/// form is not among the first ways.
#[expect(
    clippy::disallowed_methods,
    reason = "the product test reads the text the page drew"
)]
pub(super) fn on_form(form: Form) -> Run {
    let mut run = Run::start_at(1280, 800, 96);
    run.runtime.record_ink(true);
    settle(&mut run);
    run.touch_where(&|p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
                faraday_home::Press::Place(faraday_home::Place::Tools)
            )))
        ) || *p
            == Press::App(faraday_online::Press::Open(faraday_online::Page::Device(
                faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
            )))
    });
    run.touch_where(&|p| {
        *p == Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Catalog(faraday_kernel::Tool::AddKey),
        )))
    });
    let pick = add_key(move |a| {
        matches!(
            a,
            faraday_add_key::Press::Ways(faraday_ways_in::Press::Form(c)) if *c == form.code()
        )
    });
    if !run.draws_where(&pick) {
        run.touch_where(&add_key(|a| {
            matches!(
                a,
                faraday_add_key::Press::Ways(faraday_ways_in::Press::OtherForms)
            )
        }));
    }
    run.touch_where(&pick);
    settle(&mut run);
    run.touch_where(&add_key(|a| {
        matches!(
            a,
            faraday_add_key::Press::Ways(faraday_ways_in::Press::Field(
                faraday_text_field::Press::Field
            ))
        )
    }));
    settle(&mut run);
    run
}

fn paste(run: &mut Run, text: &str) {
    run.fixtures.clipboard(text);
    run.input(Input::Key(Key::Paste));
    settle(run);
}

/// Invariant: In Faraday Demo, Ctrl+V on Add a key's extended private key line puts the clipboard's key in the line, broken over lines or not, the key's facts show before it loads, and Add key loads it; what is typed after goes in at the caret.
/// Regression: The line took no paste, so a key could only be typed a character at a time, or a key copied over two lines went in with its break.
/// Owner: app
#[test]
fn a_key_pasted_on_the_xprv_line_is_the_line() {
    let mut run = on_form(Form::Xprv);
    let (head, tail) = XPRV.split_at(60);
    paste(&mut run, &format!("  {head}\n{tail}\n"));
    // The field draws as much of the line as its width holds, the end where the caret is.
    let end = &XPRV[XPRV.len() - 40..];
    assert!(drawn(&run).contains(end), "pasted: {}", drawn(&run));
    run.input(Input::Key(Key::Char('?')));
    settle(&mut run);
    assert!(
        drawn(&run).contains(&format!("{}?", &XPRV[XPRV.len() - 20..])),
        "what is typed after goes in at the caret, at the end: {}",
        drawn(&run)
    );
    run.input(Input::Key(Key::Backspace));
    settle(&mut run);
    run.touch_where(&add_key(|a| *a == faraday_add_key::Press::Recover));
    settle(&mut run);
    assert!(
        texts(&run).iter().any(|t| t.contains(FINGERPRINT)),
        "Add key loads the key pasted: {}",
        drawn(&run)
    );
}

/// Invariant: In Faraday Demo, Ctrl+V on Add a key's SLIP-39 share line puts the clipboard's words in as lower case words with single spaces; text with a digit or a symbol in it is not taken, and the line keeps what it held.
/// Regression: A paste put the clipboard's capitals and line breaks into the share, or a text the line would refuse typed went in whole.
/// Owner: app
#[test]
fn a_share_pasted_on_the_slip39_line_is_words_or_nothing() {
    let mut run = on_form(Form::Slip39);
    paste(&mut run, "Shadow\nPISTOL  academic");
    assert!(
        drawn(&run).contains("shadow pistol academic"),
        "lower case words, one space between: {}",
        drawn(&run)
    );
    paste(&mut run, "always 4dequate");
    assert!(
        drawn(&run).contains("shadow pistol academic") && !drawn(&run).contains("4dequate"),
        "a text with a digit is not taken: {}",
        drawn(&run)
    );
    paste(&mut run, SHARE);
    assert!(
        drawn(&run).contains("coding armed") && drawn(&run).contains("20 words"),
        "a whole share replaces the line: {}",
        drawn(&run)
    );
}
