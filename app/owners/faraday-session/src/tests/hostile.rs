//! The Inbox against damaged files.

use faraday_app_test::TestView;
use faraday_bip::keys::Network;
use faraday_bip::slip39::Share;
use faraday_kernel::session::{self, Change, Read};

use super::{give, started};

/// A wallet file: BIP 84's published account. The corpus' own has a words file beside it, whose
/// stretch is most of a run and reads nothing.
const WALLET: &str = "wpkh([73c5da0a/84h/0h/0h]xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*)";

/// Whether a file holds a SLIP-39 share that asks for more than the base PBKDF2 rounds: as the
/// fuzz target, the sweep leaves those out, whose cost the standard allows.
fn asks_for_rounds(part: &[u8]) -> bool {
    core::str::from_utf8(part).is_ok_and(|text| {
        text.lines()
            .any(|l| Share::parse(l).is_ok_and(|s| s.iteration_exponent() > 0))
    })
}

/// Invariant: No damaged copy of the files a stick brings makes the Inbox panic or hang as it reads them and puts them together.
/// Regression: A share, a key or a wallet of a damaged file is counted, combined or listed without its check.
/// Owner: app
/// Slow (over 0.1 s): the sweep runs its share of the damaged copies.
#[test]
fn hostile_inbox_found() {
    faraday_test_support::sweep(
        "inbox_found",
        &[
            include_bytes!("../../../../../fuzz/faraday/corpus/inbox_found/codex32-shares.txt"),
            include_bytes!("../../../../../fuzz/faraday/corpus/inbox_found/slip39-shares.txt"),
            WALLET.as_bytes(),
        ],
        |bytes| {
            let view = TestView::device_on(Network::Mainnet).with_selftest_passed();
            let cx = view.ctx();
            let mut state = started(&view);
            for (n, part) in (1u32..).zip(bytes.split(|b| *b == 0x1e).take(16)) {
                if asks_for_rounds(part) {
                    continue;
                }
                let put = Change::PutInbox(session::PutInbox {
                    name: faraday_text::Text::of(&format!("f{n}.txt")),
                    bytes: faraday_port::bytes::Bytes::new(part.to_vec()),
                    scanned: false,
                });
                let _ = give(&mut state, &cx, n, put);
            }
            let _ = state.found().seeds.len();
        },
    );
}
