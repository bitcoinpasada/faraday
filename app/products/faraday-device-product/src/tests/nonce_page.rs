//! The Nonce check page run whole (`docs/FLOWS.md`, Nonce check): opened from the Check page's
//! Signatures row, on the first PSBT or finished transaction of Files or on the line that none waits, and its
//! **Decode it** opening Decode, each by a drawn press.

use std::path::Path;
use std::sync::Arc;

use faraday_fixture_adapters::Fixtures;
use faraday_runtime::{Runtime, Workers};
use faraday_strings::EN;

use super::{NoWake, Run};
use crate::{AppPress, Device, Press};

/// Bitcoin Core's return of a PSBT with its signature (`tools/vectors/psbt/`).
const SIGNED: &str = include_str!("../../../../../tools/vectors/psbt/signer-core-signed.psbt");

/// The product on the small panel with `inbox` From the stick.
fn with_inbox(inbox: &[(&str, &str)]) -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: inbox
            .iter()
            .map(|(name, body)| {
                (
                    faraday_text::Text::of(name),
                    faraday_port::bytes::Bytes::new(body.as_bytes().to_vec()),
                )
            })
            .collect(),
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    let runtime = Runtime::new(Device, Arc::new(NoWake), Workers::Inline);
    let mut run = Run {
        runtime,
        fixtures,
        last: Vec::new(),
        size: (480, 640),
    };
    run.settle();
    run
}

/// Home's Check place, then the Check page's Nonce check row: the page is open.
fn open_from_check(run: &mut Run) {
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Check),
    ))));
    run.touch(&Press::App(AppPress::Device(
        faraday_device::Press::Checks(faraday_checks_area::Press::Check(
            faraday_kernel::Tool::NonceCheck,
        )),
    )));
    run.watch_text();
    let page = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::NonceCheck,
    ));
    assert_eq!(run.page(), (page.scope, page.n), "the Nonce check is open");
}

fn shows(run: &Run, want: &str) -> bool {
    run.texts().iter().any(|t| t.contains(want))
}

/// Invariant: The Check page's Nonce check opens its own page: with no PSBT or finished transaction in Files it says none waits; with one, that file is checked at once and its name shown, and its Decode it opens Decode on that file.
/// Regression: The Check page's Nonce check opened Decode's landing (its tool was not wired), so no file was ever checked against the history.
/// Owner: app
#[test]
fn the_check_pages_nonce_check_opens_on_the_first_psbt_or_finished_transaction() {
    let mut run = with_inbox(&[]);
    open_from_check(&mut run);
    assert!(shows(&run, EN.nonce_screen_none), "{:?}", run.texts());

    let mut run = with_inbox(&[("signed.psbt", SIGNED)]);
    open_from_check(&mut run);
    assert!(!shows(&run, EN.nonce_screen_none), "{:?}", run.texts());
    assert!(shows(&run, "signed.psbt"), "{:?}", run.texts());
    assert!(shows(&run, EN.nonce_screen_title), "{:?}", run.texts());

    // Decode it: Decode opens on the file.
    run.touch(&Press::App(AppPress::Device(
        faraday_device::Press::Signing(faraday_signing_area::Press::Nonce(
            faraday_present::FlowPress::Own(faraday_decode::NoncePress::Decode),
        )),
    )));
    let decode = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::Decode,
    ));
    assert_eq!(run.page(), (decode.scope, decode.n), "Decode is open");
    assert!(shows(&run, "signed.psbt"), "{:?}", run.texts());
}
