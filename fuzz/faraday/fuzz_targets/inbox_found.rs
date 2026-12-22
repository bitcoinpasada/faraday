//! What Files works out from several files together: the input is split
//! into files at each 0x1e byte, and they come into the Inbox as a stick's
//! files do, each given to the session owner (`app/owners/faraday-session`)
//! as `Change::PutInbox` on the test support's device on testnet
//! (`tools/faraday-app-test`). Each is classified and read once as it
//! comes, and after each arrival the owner puts them together again
//! (`app/owners/faraday-session/src/found.rs`: wallets read, multisig
//! shares merged, SLIP-39 and codex32 sets recovered and given a
//! fingerprint, cosigner keys read), which `found` gives.
//!
//! A SLIP-39 share can ask for far more PBKDF2 rounds than a run has
//! time for, as the standard allows; that cost is the product's to
//! bound, and the target drops files that name an exponent above 0.

#![no_main]

use faraday_app_test::TestView;
use faraday_bip::keys::Network;
use faraday_bip::slip39::Share;
use faraday_kernel::session::{self, Change, Read};
use faraday_kernel::{AnyChange, Carried, ChangeId, Feature};
use faraday_port::bytes::Bytes;
use faraday_session::{Msg, Session};
use faraday_text::Text;
use libfuzzer_sys::fuzz_target;

/// Files taken from one input.
const FILES: usize = 16;

/// Whether a file holds a SLIP-39 share that asks for more than the
/// base PBKDF2 rounds.
fn asks_for_rounds(part: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(part) else {
        return false;
    };
    text.lines()
        .any(|l| Share::parse(l).is_ok_and(|s| s.iteration_exponent() > 0))
}

fuzz_target!(|data: &[u8]| {
    let view = TestView::device_on(Network::Testnet).with_selftest_passed();
    let cx = view.ctx();
    let mut state = Session::start(&mut Carried::empty(), &cx).0;
    let files = data
        .split(|&b| b == 0x1e)
        .take(FILES)
        .filter(|part| !asks_for_rounds(part))
        .enumerate();
    for (i, part) in files {
        let put = Change::PutInbox(session::PutInbox {
            name: Text::of(&format!("f{i}.txt")),
            bytes: Bytes::new(part.to_vec()),
            scanned: false,
        });
        let id = ChangeId {
            generation: 0,
            n: i as u32 + 1,
        };
        let _ = Session::update(&mut state, Msg::Given(id, AnyChange::Session(put)), &cx);
    }
    let found = state.found();
    let _ = (
        found.wallets.len(),
        found.seeds.len(),
        found.xpubs.len(),
        found.waiting.len(),
    );
});
