//! What is typed on the ways in's typed forms (Add a key's extended private key, its SLIP-39
//! shares; Convert's aezeed and set) is a secret field: a stick in gives it no key and a stick
//! arriving empties it. Run whole by drawn presses and keys.

use faraday_forms::Form;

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
