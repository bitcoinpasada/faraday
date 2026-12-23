//! The wide bar's keyboard button in Faraday Demo: the on-screen keyboard comes up by it, types
//! into the page's field, and goes by it.

use faraday_lightning::InvoicePress;
use faraday_port::event::{Key, KeyBy};
use faraday_present::FlowPress;

use super::Run;
use super::invoice_paste::at_the_invoice;
use crate::Press;

/// The on-screen keyboard's key `c`, typing into the invoice's field.
fn key(c: char) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Lightning(faraday_lightning::Press::Invoice(
                FlowPress::Own(InvoicePress::FieldKey(t))
            ))
        ))) if t.by == KeyBy::Screen && t.key == Key::Char(c))
    }
}

/// Invariant: In Faraday Demo the bar of a page with a field has the keyboard button: pressed, the on-screen keyboard comes up, its key types in the field and Shift makes one capital; pressed again, the keyboard is away.
/// Regression: The Demo's frame had no keyboard, so a person at a touchscreen with no other keyboard could type nothing in it.
/// Owner: app
#[test]
fn the_demos_keyboard_button_brings_the_keyboard_up_and_puts_it_away() {
    let button = Press::App(faraday_online::Press::Keyboard);
    let mut run = Run::start_at(1280, 800, 96);
    at_the_invoice(&mut run);
    let _ = run.texts_now();
    assert!(!run.draws_where(&key('q')), "down until the button");
    run.touch(&button);
    run.rest();
    assert!(run.draws_where(&key('q')), "up by the button");
    run.touch(&Press::App(faraday_online::Press::Shift));
    run.rest();
    run.touch_where(&key('Q'));
    run.rest();
    run.touch_where(&key('q'));
    let texts = run.texts_now();
    assert!(texts.iter().any(|t| t == "Qq"), "typed: {texts:?}");
    run.touch(&button);
    run.rest();
    assert!(!run.draws_where(&key('q')), "away by the button");
}
