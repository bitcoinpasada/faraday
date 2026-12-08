//! The Decode page's reading of a raw transaction: the input is a
//! transaction (`faraday_psbt::transaction::decode`), and its hex is handed
//! to Decode (`app/features/faraday-decode`) as a scan's answer is, read as
//! if typed and Next pressed, on the test support's device on testnet
//! (`tools/faraday-app-test`). Decode reads it again (`tx::read`), finds no
//! amounts going in and takes it apart (`tx::decode`) with the session's
//! wallets; nothing panics.

#![no_main]

use faraday_app_test::TestView;
use faraday_bip::keys::Network;
use faraday_decode::{Decode, Msg};
use faraday_kernel::{Carried, Feature};
use faraday_psbt::transaction;
use faraday_text::secret::SecretText;
use libfuzzer_sys::fuzz_target;

const HEX: &[u8; 16] = b"0123456789abcdef";

fuzz_target!(|data: &[u8]| {
    if transaction::decode(data).is_none() {
        return;
    }
    let hex: String = data
        .iter()
        .flat_map(|&b| [HEX[usize::from(b >> 4)], HEX[usize::from(b & 15)]])
        .map(char::from)
        .collect();
    let view = TestView::device_on(Network::Testnet).with_selftest_passed();
    let cx = view.ctx();
    let mut state = Decode::start(&mut Carried::empty(), &cx).0;
    let _ = Decode::update(&mut state, Msg::scanned(SecretText::of(&hex)), &cx);
});
