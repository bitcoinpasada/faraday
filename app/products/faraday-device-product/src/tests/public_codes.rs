//! Public values opened as a code on the sheet, from the page that holds them, by drawn presses:
//! a Lightning node id, a silent payments address, its record and its DNS record, and a decoded
//! transaction.

use faraday_decode::DecodePress;
use faraday_lightning::{LightningPress, NodeSource};
use faraday_strings::EN;

use super::decode_ways::{FINISHED, TALL, decode, is_file, open_decode, with_inbox};
use super::lightning_out::lightning;
use super::silent::{at_the_address, own, type_the_dns_record};
use super::{Run, shows, with_the_key_loaded};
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

/// Invariant: Record as QR opens the silent payments record as a code on the sheet, titled as the record, which offers its picture for the stick; Done puts it away and the page stands as it was.
/// Regression: Silent payments' record could be written to the Outbox but not shown as a code (no Record as QR).
/// Owner: app
#[test]
fn a_silent_payments_record_opens_its_code_with_a_picture() {
    let mut run = at_the_address();
    let record_code = own(faraday_silent::Press::RecordCode);
    run.scroll_to(&record_code);
    assert!(!sheet_is_up(&run));
    assert!(!shows(&run, EN.silent_silent_payments_record));
    run.touch_where(|p| *p == record_code);
    run.rest();
    assert!(sheet_is_up(&run), "the code sheet is up");
    assert!(
        shows(&run, EN.silent_silent_payments_record),
        "the sheet is titled as the record: {:?}",
        run.texts()
    );
    assert!(offers_png(&run), "the record's picture is offered");
    run.touch_where(scan_press(|s| *s == faraday_scan::Press::QrDone));
    run.rest();
    assert!(!sheet_is_up(&run), "Done puts the sheet away");
    assert!(run.draws_where(|p| *p == record_code));
}

/// Invariant: Once a name and a domain make the DNS record, DNS record as QR opens the record line as one plain code on the sheet, titled as the DNS record, with no picture and no format choice; before they are typed it is not offered.
/// Regression: The DNS record was shown as text only: no press on Silent payments opened it as a code.
/// Owner: app
#[test]
fn a_silent_payments_dns_record_opens_its_code() {
    let mut run = at_the_address();
    let dns_code = own(faraday_silent::Press::DnsCode);
    assert!(!run.draws_where(|p| *p == dns_code), "no record, no code");
    type_the_dns_record(&mut run);
    run.scroll_to(&dns_code);
    run.touch_where(|p| *p == dns_code);
    run.rest();
    assert!(sheet_is_up(&run), "the code sheet is up");
    assert!(
        shows(&run, EN.silent_silent_payments_dns_record),
        "the sheet is titled as the DNS record: {:?}",
        run.texts()
    );
    assert!(!offers_png(&run), "the DNS record has no picture");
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
