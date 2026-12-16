//! Faraday Demo names its medium as a stick, as the device does from a stick: Files heads what
//! waits in the Outbox "For the stick".

use faraday_port::bytes::Bytes;
use faraday_port::storage::Carry;
use faraday_strings::EN;
use faraday_text::Text;

use super::Run;
use crate::Press;

/// Invariant: Faraday Demo's Files heads the files waiting in the Outbox "For the stick", never "For the card or stick", which is the Pi's word for its SD card.
/// Regression: The medium's noun was chosen at each screen, and a desktop was counted as a card on some.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test reads the text the Files page drew"
)]
fn the_demos_files_say_stick_for_what_waits() {
    let mut run = Run::start_carrying(Some(Carry {
        inbox: Vec::new(),
        outbox: vec![(Text::of("note.txt"), Bytes::new(b"note".to_vec()))],
        kept: Vec::new(),
    }));
    run.runtime.record_ink(true);
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Device(faraday_device::Page::FILES),
    )));
    for _ in 0..5 {
        run.fixtures.advance(100);
        run.settle();
    }
    let texts = faraday_app_test::ink_texts(run.runtime.seen().ink);
    assert!(
        texts.iter().any(|t| t.starts_with(EN.medium_for_the_stick)),
        "{texts:?}"
    );
    assert!(
        !texts
            .iter()
            .any(|t| t.starts_with(EN.medium_for_the_card_or_stick)),
        "{texts:?}"
    );
}
