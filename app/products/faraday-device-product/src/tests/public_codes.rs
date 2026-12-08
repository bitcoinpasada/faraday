//! Public values opened as a code on the sheet, from the page that holds them, by drawn presses:
//! a Lightning node id, a silent payments address and a decoded transaction.

use faraday_decode::DecodePress;
use faraday_lightning::{LightningPress, NodeSource};

use super::decode_ways::{FINISHED, TALL, decode, is_file, open_decode, with_inbox};
use super::lightning_out::lightning;
use super::silent::{at_the_address, own};
use super::{Run, with_the_key_loaded};
use crate::{AppPress, Press};

fn scan_press(is: impl Fn(&faraday_scan::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::App(AppPress::Device(faraday_device::Press::Scan(s))) if is(s))
}

fn sheet_is_up(run: &Run) -> bool {
    run.draws_where(scan_press(|s| *s == faraday_scan::Press::QrDone))
}

fn offers_png(run: &Run) -> bool {
    run.draws_where(scan_press(|s| *s == faraday_scan::Press::QrPng))
}

/// Invariant: A Lightning node id opens as one plain code on the sheet that offers its picture for the stick, and Done puts the sheet away; the page offers it only once a node is read.
/// Regression: The node id could not be shown as a code: no press on the node card opened the sheet.
/// Owner: app
#[test]
fn a_node_id_opens_its_code_with_a_picture() {
    let mut run = with_the_key_loaded();
    run.open_tool(faraday_kernel::Tool::LightningNode);
    assert!(
        !run.draws_where(lightning(|l| matches!(l, LightningPress::Code))),
        "the code is offered before any node is read"
    );
    run.touch_where(lightning(|l| {
        matches!(l, LightningPress::Pick(NodeSource::Key(_)))
    }));
    run.rest();
    assert!(!sheet_is_up(&run));
    run.touch_where(lightning(|l| matches!(l, LightningPress::Code)));
    run.rest();
    assert!(sheet_is_up(&run), "the code sheet is up");
    assert!(offers_png(&run), "the node id's picture is offered");
    assert!(
        !run.draws_where(scan_press(|s| matches!(
            s,
            faraday_scan::Press::QrFormat(_)
        ))),
        "one plain code has no format choice"
    );
    run.touch_where(scan_press(|s| *s == faraday_scan::Press::QrDone));
    run.rest();
    assert!(!sheet_is_up(&run), "Done puts the sheet away");
}

/// Invariant: A silent payments address opens as one plain code on the sheet that offers its picture for the stick, Done puts it away, and the page stands as it was.
/// Regression: The address row of Silent payments was text only: no press on it opened the code sheet.
/// Owner: app
#[test]
fn a_silent_payments_address_opens_its_code_with_a_picture() {
    let mut run = at_the_address();
    assert!(!sheet_is_up(&run));
    run.touch_where(|p| *p == own(faraday_silent::Press::Code));
    run.rest();
    assert!(sheet_is_up(&run), "the code sheet is up");
    assert!(offers_png(&run), "the address's picture is offered");
    run.touch_where(scan_press(|s| *s == faraday_scan::Press::QrDone));
    run.rest();
    assert!(!sheet_is_up(&run), "Done puts the sheet away");
    assert!(
        run.draws_where(|p| *p == own(faraday_silent::Press::Code)),
        "the address row is drawn again"
    );
}

/// Invariant: A transaction taken apart opens as a code on the sheet that offers the formats a wallet reads it in and no picture, and Done puts the sheet away.
/// Regression: Decode's result card had no Show as QR, so a decoded transaction could not be handed to a wallet by scanning.
/// Owner: app
#[test]
fn a_decoded_transaction_opens_its_code_without_a_picture() {
    let mut run = with_inbox(TALL, &[("pay.tx", FINISHED)]);
    open_decode(&mut run);
    assert!(
        !run.draws_where(|p| *p == decode(DecodePress::Code)),
        "no transaction yet, so no code"
    );
    run.touch_where(is_file);
    for _ in 0..5 {
        run.rest();
    }
    run.touch_where(|p| *p == decode(DecodePress::Code));
    run.rest();
    assert!(sheet_is_up(&run), "the code sheet is up");
    assert!(
        run.draws_where(scan_press(|s| matches!(
            s,
            faraday_scan::Press::QrFormat(_)
        ))),
        "the formats a wallet reads text in are offered"
    );
    assert!(!offers_png(&run), "a transaction has no picture");
    run.touch_where(scan_press(|s| *s == faraday_scan::Press::QrDone));
    run.rest();
    assert!(!sheet_is_up(&run), "Done puts the sheet away");
}
