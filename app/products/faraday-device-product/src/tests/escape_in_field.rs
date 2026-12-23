//! Escape in a typed field leaves the field, not the page (DESIGN's Escape row, 04 §12.6.7): the
//! words typed stay, the keys go nowhere until the field is pressed again, and the next Escape is
//! the page's way back. Run whole by drawn presses and keys.

use faraday_convert::Press as C;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;

use super::create_card::{drawn, zebrapass_shown_on_the_card};
use super::{Run, open_keys_page};
use crate::{AppPress, Press};

fn on_card(p: C) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        faraday_keys_area::Press::Convert(FlowPress::Own(p)),
    )))
}

fn press(run: &mut Run, p: C) {
    let press = on_card(p);
    run.scroll_to(&press);
    run.touch(&press);
    run.rest();
}

fn escape(run: &mut Run) {
    run.input(Input::Key(Key::Escape));
    run.rest();
}

/// Invariant: Escape in the passphrase box on Make a new wallet's key card leaves the box and keeps the passphrase typed, still on the card's Keys step; a second Escape is the step's way back, which asks before it clears the entries made there.
/// Regression: Escape in a focused passphrase box left the whole step, and with it the passphrase typed.
/// Owner: app
#[test]
fn escape_in_a_passphrase_box_leaves_the_box_then_the_step() {
    let kit = super::Kit::with_an_empty_stick();
    let mut run = zebrapass_shown_on_the_card(&kit);
    let title = faraday_text::Text::fill(
        faraday_strings::EN.bar_back_to,
        &[faraday_strings::EN.create_backup],
    );
    let on_keys_step = |run: &Run| run.texts().iter().any(|t| t == title.as_str());
    assert!(on_keys_step(&run), "on the Keys step: {}", drawn(&run));

    escape(&mut run);
    assert!(
        on_keys_step(&run) && drawn(&run).contains("zebrapass"),
        "Escape in the box stays on the step with the passphrase: {}",
        drawn(&run)
    );
    run.typed("x");
    run.rest();
    assert!(
        !drawn(&run).contains("zebrapassx"),
        "the box left takes no key: {}",
        drawn(&run)
    );

    // The step's way back asks before it clears the entries made on it.
    escape(&mut run);
    assert!(
        drawn(&run).contains(faraday_strings::EN.flow_clears_question),
        "a second Escape is the step's way back: {}",
        drawn(&run)
    );
}
