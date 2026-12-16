//! What is typed on the ways in's typed forms (Add a key's extended private key, its SLIP-39
//! shares; Convert's aezeed and set) is typed in the one text field the ways-in part holds, as
//! every field is: a caret that moves, a selection, the keys of the form, a stick in giving it no
//! key, Escape leaving it. Run whole by drawn presses and keys.

use faraday_forms::Form;
use faraday_port::event::{Input, Key};

use super::{Kit, Run, open_keys_page};
use crate::{AppPress, Press};

fn add_key(a: faraday_add_key::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        faraday_keys_area::Press::AddKey(a),
    )))
}

fn ways(p: faraday_ways_in::Press) -> Press {
    add_key(faraday_add_key::Press::Ways(p))
}

fn press(run: &mut Run, p: &Press) {
    run.scroll_to(p);
    run.touch(p);
    run.rest();
}

/// Add a key opened from Tools on `form`, its Other forms opened first where the form is not one
/// of the first ways; the page's text is watched.
fn on_form(run: &mut Run, form: Form) {
    open_keys_page(run, faraday_kernel::Tool::AddKey);
    run.watch_text();
    let pick = ways(faraday_ways_in::Press::Form(form.code()));
    if !run.draws_where(|p| *p == pick) {
        press(run, &ways(faraday_ways_in::Press::OtherForms));
    }
    press(run, &pick);
}

fn drawn(run: &Run) -> String {
    run.texts().join(" ")
}

fn key(run: &mut Run, key: Key) {
    run.input(Input::Key(key));
    run.rest();
}

/// Invariant: An extended private key typed on Add a key's line is edited where the caret is: Left moves it, a character goes in at it, Backspace takes one out before it, and the key's case is kept.
/// Regression: The line was a string the page appended to and popped from at its end, so a typo in the middle of a long key could only be put right by typing the rest again, and nothing drew the caret.
/// Owner: app
#[test]
fn an_xprv_typed_on_add_a_keys_line_is_edited_at_the_caret() {
    let mut run = Run::start();
    on_form(&mut run, Form::Xprv);
    run.typed("xprv9s21ZrQH");
    run.rest();
    assert!(
        drawn(&run).contains("xprv9s21ZrQH"),
        "typed: {}",
        drawn(&run)
    );
    key(&mut run, Key::Left);
    key(&mut run, Key::Left);
    run.typed("-");
    run.rest();
    assert!(
        drawn(&run).contains("xprv9s21Zr-QH"),
        "a character goes in at the caret: {}",
        drawn(&run)
    );
    key(&mut run, Key::Backspace);
    assert!(
        drawn(&run).contains("xprv9s21ZrQH"),
        "Backspace takes out the one before the caret: {}",
        drawn(&run)
    );
}

/// Invariant: A SLIP-39 share typed on Add a key's line goes in as lower case letters and spaces only, a digit is refused, and Tab completes a word its letters can only become, the next word starting after it.
/// Regression: The share line took its own keys by hand, so a letter in capitals reached the share as typed or a digit sat in the line, and Tab completed nothing beside a caret that moved.
/// Owner: app
#[test]
fn a_share_typed_on_add_a_keys_line_is_words_in_lower_case_and_tab_completes() {
    let mut run = Run::start();
    on_form(&mut run, Form::Slip39);
    run.typed("Shadow 7 pist");
    run.rest();
    let text = drawn(&run);
    assert!(text.contains("shadow pist"), "typed: {text}");
    assert!(
        !text.contains("shadow 7") && !text.contains("shadow7"),
        "a digit is refused: {text}"
    );
    key(&mut run, Key::Tab);
    let text = drawn(&run);
    assert!(text.contains("shadow pistol"), "Tab completes: {text}");
}

/// Invariant: The line of a typed form is a secret field: with a stick in it takes no key, and the keys it takes once the stick is out are drawn.
/// Regression: The line was typed into with a stick in, so a key typed while a stick could be read was in the page.
/// Owner: app
#[test]
fn a_stick_in_gives_the_typed_line_no_key() {
    let kit = Kit::with_an_empty_stick();
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    on_form(&mut run, Form::Xprv);
    run.typed("xprv9s21");
    run.rest();
    assert!(
        !drawn(&run).contains("xprv9s21"),
        "the stick in: {}",
        drawn(&run)
    );
    let stick = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    run.fixtures
        .input(&[faraday_fixture_adapters::Scripted::Stick(stick, false)]);
    run.settle();
    run.rest();
    press(
        &mut run,
        &add_key(faraday_add_key::Press::Ways(faraday_ways_in::Press::Field(
            faraday_text_field::Press::Field,
        ))),
    );
    run.typed("xprv9s21");
    run.rest();
    assert!(
        drawn(&run).contains("xprv9s21"),
        "the stick out: {}",
        drawn(&run)
    );
}

/// Invariant: Escape in the line of a typed form leaves the field and keeps what was typed, as it does in every field (DESIGN's Escape row): the line takes no key until it is pressed again, and the next Escape is the page's way back.
/// Regression: Add a key's line was no field of the frame's, so Escape in it left the page and everything typed with it.
/// Owner: app
#[test]
fn escape_in_the_typed_line_leaves_the_field_then_the_page() {
    let mut run = Run::start();
    on_form(&mut run, Form::HexSeed);
    run.typed("00ff");
    run.rest();
    assert!(drawn(&run).contains("00ff"), "typed: {}", drawn(&run));
    key(&mut run, Key::Escape);
    assert!(
        drawn(&run).contains("00ff"),
        "the first Escape keeps the page and the line: {}",
        drawn(&run)
    );
    run.typed("11");
    run.rest();
    assert!(
        !drawn(&run).contains("00ff11"),
        "the field left takes no key: {}",
        drawn(&run)
    );
    let line = ways(faraday_ways_in::Press::Field(
        faraday_text_field::Press::Field,
    ));
    key(&mut run, Key::Escape);
    assert!(
        !run.draws_where(|p| *p == line),
        "the second Escape leaves the page: {}",
        drawn(&run)
    );
}

/// Invariant: A stick put in while a key is typed on Add a key's line empties the line: with the stick out again nothing of it is drawn, and what is typed then goes into an empty line.
/// Regression: The line kept the private key typed in it through the stick's visit, held and drawn again beside the stick (main ba111ecdb).
/// Owner: app
#[test]
fn a_stick_arriving_empties_the_typed_line() {
    let kit = Kit::with_an_empty_stick();
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    let stick = |run: &mut Run, put_in: bool| {
        let id = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
        run.fixtures
            .input(&[faraday_fixture_adapters::Scripted::Stick(id, put_in)]);
        run.settle();
        run.rest();
    };
    stick(&mut run, false);
    on_form(&mut run, Form::Xprv);
    run.typed("xprv9s21");
    run.rest();
    assert!(drawn(&run).contains("xprv9s21"), "typed: {}", drawn(&run));
    stick(&mut run, true);
    let away = Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Away,
    )));
    if run.draws_where(|p| *p == away) {
        run.touch(&away);
        run.rest();
    }
    assert!(
        !drawn(&run).contains("xprv9s21"),
        "the stick in: {}",
        drawn(&run)
    );
    stick(&mut run, false);
    press(
        &mut run,
        &ways(faraday_ways_in::Press::Field(
            faraday_text_field::Press::Field,
        )),
    );
    run.typed("tprv8");
    run.rest();
    // The line whole: a press puts the caret where it lands, so what is typed may stand in the
    // middle of what was kept, and neither text alone says the line was empty.
    assert!(
        run.texts().iter().any(|t| t == "tprv8"),
        "the stick out: {}",
        drawn(&run)
    );
}
