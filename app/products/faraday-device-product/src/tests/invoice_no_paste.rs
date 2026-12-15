//! Decode a Lightning invoice on the device, which has no clipboard: no Paste is drawn.

use faraday_lightning::InvoicePress;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;

use super::Run;
use crate::{AppPress, Press};

/// Invariant: On the device, which has no clipboard, Decode a Lightning invoice's Input card draws Scan and no Paste.
/// Regression: Paste was drawn on the device, where the clipboard's ask can only fail (main 6c935d371).
/// Owner: app
#[test]
fn the_device_draws_no_paste() {
    let mut run = Run::start_at(480, 640, 286);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Tools),
    ))));
    for c in "invoice".chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Session(faraday_present::SessionPress::Search(
            faraday_present::SearchPress::Tool(faraday_kernel::Tool::Invoice),
        )),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
    let invoice = |is: fn(&InvoicePress) -> bool| {
        move |p: &Press| {
            matches!(
                p,
                Press::App(AppPress::Device(faraday_device::Press::Tools(
                    faraday_tools_area::Press::Lightning(faraday_lightning::Press::Invoice(
                        FlowPress::Own(i)
                    ))
                ))) if is(i)
            )
        }
    };
    // Scan and Paste stand in one row of buttons: with Scan on the screen, Paste would be too.
    run.scroll_where(invoice(|i| matches!(i, InvoicePress::Scan)));
    assert!(
        run.draws_where(invoice(|i| matches!(i, InvoicePress::Scan))),
        "the Input card's Scan is not drawn"
    );
    assert!(
        !run.draws_where(invoice(|i| matches!(i, InvoicePress::Paste))),
        "Paste is drawn on the device"
    );
}
