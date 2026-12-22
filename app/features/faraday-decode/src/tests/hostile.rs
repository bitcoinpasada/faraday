//! The hostile-input sweep of what Decode takes in (`docs/spec/07-tests.md` §7.4).

use faraday_app_test::TestView;
use faraday_bip::keys::Network;
use faraday_kernel::{Carried, Feature};
use faraday_text::secret::SecretText;

use crate::{Decode, Msg, tx};

/// Invariant: No damaged copy of a transaction, as a file's bytes or as the hex scanned, makes Decode panic or hang.
/// Regression: An amount, a length or a script of a damaged transaction is added up, cut or drawn without its check.
/// Owner: app
/// Slow (over 0.1 s): the sweep runs its share of the damaged copies.
#[test]
fn hostile_decode_tx() {
    faraday_test_support::sweep(
        "decode_tx",
        &[
            include_bytes!("../../../../../fuzz/faraday/corpus/decode_tx/legacy.bin"),
            include_bytes!("../../../../../fuzz/faraday/corpus/decode_tx/segwit-nested.bin"),
        ],
        |bytes| {
            let view = TestView::device_on(Network::Testnet).with_selftest_passed();
            let cx = view.ctx();
            let _ = tx::read(cx.compute, bytes, false);
            let hex = faraday_crypto::hex::encode_string(bytes);
            let mut state = Decode::start(&mut Carried::empty(), &cx).0;
            let scanned = Msg::scanned(SecretText::of(hex.as_str()));
            let _ = Decode::update(&mut state, scanned, &cx);
            view.showing(|v, s| {
                if let Some(on) = state.flow().shown() {
                    let _ = crate::present::result(s, v, on);
                }
            });
        },
    );
}
