//! Decode a Lightning invoice's Paste in Faraday Demo, which has a clipboard: pressed, the
//! clipboard's invoice is read and its rows drawn.

use faraday_fixture_adapters::Scripted;
use faraday_present::{Pressed as _, SearchPress as S};

use super::Run;
use crate::Press;

/// BOLT 11's "donation of any amount" example (`tools/vectors/lightning-bolt11/invoice-test.json`),
/// whose description is "Please consider supporting this project".
const DONATION: &str = "lnbc1pvjluezsp5zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zygspp5qqqsyqcyq5rqwzqfqqqsyqcyq5rqwzqfqqqsyqcyq5rqwzqfqypqdpl2pkx2ctnv5sxxmmwwd5kgetjypeh2ursdae8g6twvus8g6rfwvs8qun0dfjkxaq9qrsgq357wnc5r2ueh7ck6q93dj32dlqnls087fxdwk8qakdyafkq3yap9us6v52vjjsrvywa6rt52cm9r9zqt8r2t7mlcwspyetp5h2tztugp9lfyql";

/// Decode a Lightning invoice, opened through the Demo's search.
fn at_the_invoice(run: &mut Run) {
    let find = |s: S| {
        Press::App(faraday_online::Press::Device(faraday_device::Press::Find(
            s,
        )))
    };
    run.touch(&find(S::Focus));
    for c in "invoice".chars() {
        run.fixtures
            .input(&[Scripted::Key(faraday_port::event::Key::Char(c))]);
        run.settle();
    }
    run.touch(&find(S::Tool(faraday_kernel::Tool::Invoice)));
}

/// Invariant: In the Demo, which has a clipboard, Decode a Lightning invoice draws Paste, and pressing it reads the BOLT 11 invoice on the clipboard and draws its rows.
/// Regression: Paste was not drawn where a clipboard is, or the clipboard's answer was dropped and nothing was decoded.
/// Owner: app
#[test]
fn paste_decodes_the_invoice_on_the_clipboard() {
    let mut run = Run::start();
    run.fixtures.clipboard(DONATION);
    at_the_invoice(&mut run);
    run.runtime.record_ink(true);
    let paste = run
        .runtime
        .hits()
        .iter()
        .map(|h| h.press.clone())
        .find(|p| p.kind() == "faraday-lightning.Paste")
        .expect("Paste is drawn where the product has a clipboard");
    run.touch(&paste);
    let texts = faraday_app_test::ink_texts(run.runtime.seen().ink);
    assert!(
        texts
            .iter()
            .any(|t| t.contains("Please consider supporting this project")),
        "the pasted invoice's description is not drawn: {texts:?}"
    );
}
