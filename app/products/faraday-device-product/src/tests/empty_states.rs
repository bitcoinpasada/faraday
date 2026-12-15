//! The empty states of lists, run whole by drawn presses (`docs/DESIGN.md` §4.14): the line says
//! what is not there and the ways under it are pressable.

use faraday_decode::{DecodePress, SignerPress};
use faraday_port::event::Input;
use faraday_present::FlowPress;
use faraday_strings::EN;

use super::Run;
use crate::{AppPress, Press};

fn device(p: faraday_device::Press) -> Press {
    Press::App(AppPress::Device(p))
}

fn shows(run: &Run, want: &str) -> bool {
    run.texts().iter().any(|t| t.contains(want))
}

fn open_check(run: &mut Run, tool: faraday_kernel::Tool) {
    run.touch(&device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Check),
    )));
    run.touch(&device(faraday_device::Press::Checks(
        faraday_checks_area::Press::Check(tool),
    )));
    run.watch_text();
}

/// Invariant: Decode with no transaction in Files shows the line that none waits, its pick's own, and ways that work: Open Files opens the Files page and Back returns to the same empty state.
/// Regression: A list with nothing in it drew no line or none of its ways, so the page was blank or its buttons were left out.
/// Owner: app
#[test]
fn decode_with_nothing_in_files_says_so_and_its_open_files_works() {
    let mut run = Run::start();
    open_check(&mut run, faraday_kernel::Tool::Decode);
    assert!(
        shows(&run, EN.decode_no_transaction_waits),
        "{:?}",
        run.texts()
    );
    run.touch(&device(faraday_device::Press::Signing(
        faraday_signing_area::Press::Decode(FlowPress::Own(DecodePress::Files)),
    )));
    let files = faraday_device::anchor(faraday_device::Page::FILES);
    assert_eq!(run.page(), (files.scope, files.n));
    run.input(Input::Back);
    run.watch_text();
    assert!(
        shows(&run, EN.decode_no_transaction_waits),
        "{:?}",
        run.texts()
    );
}

/// Invariant: Check a signer's card with no PSBT or transaction in Files shows its empty line, and its Open Files way opens Files.
/// Regression: The empty card was a hand-built heading over the buttons, outside the empty state every list carries.
/// Owner: app
#[test]
fn check_a_signer_with_nothing_in_files_says_so_and_opens_files() {
    let mut run = Run::start();
    open_check(&mut run, faraday_kernel::Tool::SignerCheck);
    run.touch_where(|p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Signing(
                faraday_signing_area::Press::Signer(FlowPress::Own(SignerPress::Files))
            )))
        )
    });
    let files = faraday_device::anchor(faraday_device::Page::FILES);
    assert_eq!(run.page(), (files.scope, files.n));
}

/// Invariant: Wallets with no wallet loaded says "No wallet is loaded" above its ways in.
/// Regression: The page drew its ways in alone, with nothing saying why they were all there was.
/// Owner: app
#[test]
fn wallets_with_none_loaded_says_so() {
    let mut run = Run::start();
    run.touch(&device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Wallets),
    )));
    run.watch_text();
    assert!(shows(&run, EN.wallets_none_loaded), "{:?}", run.texts());
}
