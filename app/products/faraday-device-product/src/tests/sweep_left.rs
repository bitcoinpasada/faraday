//! The Sweep sheet a read private key's card opens over a page: Back over it erases the key.

use faraday_decode::DecodePress;
use faraday_port::event::Input;
use faraday_seeds::Press as Seeds;

use super::decode_ways::decode;
use super::home_scan::seed_sheet;
use super::{Run, open_keys_page};
use crate::{AppPress, Press};

/// A private key in WIF.
const WIF: &str = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";

fn up(run: &Run) -> bool {
    run.draws_where(seed_sheet(|s| *s == Seeds::SweepDone))
}

/// Decode's Scan reads [`WIF`] and the card's Sweep way is pressed: the sheet is up over Decode.
/// The lines it draws of the key, which the sheet with no key does not.
fn swept_over_decode() -> (Run, Vec<String>) {
    let mut run = Run::start_cameras(1400, 900, 96, &["Camera"]);
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::Sweep);
    run.rest();
    assert!(up(&run), "the empty sheet: {:?}", run.texts());
    let empty = run.texts();
    run.input(Input::Back);
    run.rest();
    open_keys_page(&mut run, faraday_kernel::Tool::Decode);
    let page = run.texts();
    run.touch(&decode(DecodePress::Scan));
    run.rest();
    run.fixtures.camera_sees_qr(WIF.as_bytes());
    run.rest();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Scan(
        faraday_scan::Press::Go(0),
    ))));
    run.rest();
    assert!(up(&run), "the Sweep way opens the sheet: {:?}", run.texts());
    let of_the_key: Vec<String> = run
        .texts()
        .into_iter()
        .filter(|t| !empty.contains(t) && !page.contains(t))
        .collect();
    assert!(!of_the_key.is_empty(), "{:?}", run.texts());
    (run, of_the_key)
}

fn any_drawn(run: &Run, lines: &[String]) -> bool {
    run.texts().iter().any(|t| lines.contains(t))
}

/// Invariant: Back over the Sweep sheet a read private key's card opened closes the sheet and erases the key, and the page under it stays: the sheet opened again holds nothing of it.
/// Regression: Back fell through to the page under the sheet, so the page was left and the sheet stayed up over the one before it with the private key.
/// Owner: app
#[test]
fn back_over_a_carded_keys_sweep_sheet_closes_it_and_erases_the_key() {
    let (mut run, of_the_key) = swept_over_decode();
    let page = run.page();
    run.input(Input::Back);
    run.rest();
    assert!(!up(&run), "{:?}", run.texts());
    assert_eq!(run.page(), page, "the page stays");
    open_keys_page(&mut run, faraday_kernel::Tool::Sweep);
    run.rest();
    assert!(up(&run), "{:?}", run.texts());
    assert!(!any_drawn(&run, &of_the_key), "{:?}", run.texts());
}
