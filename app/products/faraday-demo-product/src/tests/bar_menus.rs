//! Faraday Demo's top app bar carries the device's power button, which its frame took from the one
//! fill the device composite owns (`faraday_device::nav`): the menu of Lock, Restart and Power off
//! (F304).

use faraday_port::event::Input;

use super::Run;
use crate::Press;

fn app(p: faraday_online::Press) -> Press {
    Press::App(p)
}

/// Invariant: Faraday Demo's wide bar draws the power button, whose menu holds Power off and takes the Power sheet from it; its rows are not on the bar before the press, and Back puts the menu away.
/// Regression: The Demo's frame filled its own bar, so the power button went straight to the Power sheet and no Lock was reachable on a wide window.
/// Owner: app
#[test]
fn the_demos_power_button_opens_a_menu() {
    let mut run = Run::start_at(1366, 768, 160);
    let (button, off) = (
        app(faraday_online::Press::PowerMenu),
        app(faraday_online::Press::Power),
    );
    assert!(run.draws_where(&|p| *p == button), "the button is drawn");
    assert!(!run.draws_where(&|p| *p == off), "its rows are not");
    run.touch(&button);
    assert!(run.draws_where(&|p| *p == off), "Power off is a row");
    run.input(Input::Back);
    assert!(!run.draws_where(&|p| *p == off), "Back puts the menu away");
    run.touch(&button);
    run.touch(&off);
    assert!(
        !run.draws_where(&|p| *p == off),
        "the Power sheet replaced the menu"
    );
}
