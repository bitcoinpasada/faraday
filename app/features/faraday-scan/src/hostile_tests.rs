//! The hostile-input sweep of what a scan takes in (`docs/spec/07-tests.md` §7.4), seeded from its
//! fuzz target's corpus.

use faraday_app_test::TestView;
use faraday_kernel::{Carried, Feature, ScanFor, route};
use faraday_port::AskId;
use faraday_port::bytes::Bytes;

use crate::{Msg, Scan};

macro_rules! seed {
    ($name:literal) => {
        include_bytes!(concat!(
            "../../../../fuzz/faraday/corpus/app_scanned/",
            $name
        ))
        .as_slice()
    };
}

/// Invariant: No damaged copy of a code, whole or in the parts of a UR, a BBQr or a numbered transfer, makes a scan panic or hang, for a scan that files, one that loads a key, one for a message, Sweep's and Receive's.
/// Regression: A part's number, a length or a word of a damaged code is read past the end of what the camera gave.
/// Owner: app
/// Slow (over 0.1 s): the sweep runs its share of the damaged copies.
#[test]
fn hostile_app_scanned() {
    let long = "a text long enough for three parts of a transfer";
    let lines = |parts: Vec<faraday_text::Text>| {
        let parts: Vec<&str> = parts.iter().map(|p| p.as_str()).collect();
        format!(" {}", parts.join("\n")).into_bytes()
    };
    let mut encoder = faraday_codec::ur::Encoder::bytes(long.as_bytes(), 24).expect("encoder");
    let ur = lines((0..3).map(|_| encoder.next_part()).collect());
    let bbqr = lines(faraday_qr::bbqr::encode('U', long.as_bytes(), 40).expect("a transfer"));
    let numbered = lines(faraday_qr::specter::encode(long, 20));
    let seeds = [
        seed!("files-descriptor.txt"),
        seed!("keypart-codex32.txt"),
        seed!("keypart-slip39.txt"),
        seed!("seed-seedqr.txt"),
        seed!("seed-words.txt"),
        seed!("vault-entry-totp.txt"),
        ur.as_slice(),
        bbqr.as_slice(),
        numbered.as_slice(),
    ];
    faraday_test_support::sweep("app_scanned", &seeds, |bytes| {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        // As the fuzz target: the first byte picks the ask, and each line is a code.
        let Some((&first, lines)) = bytes.split_first() else {
            return;
        };
        let asks = [
            ScanFor::File,
            ScanFor::Key,
            ScanFor::Message,
            ScanFor::Sweep,
            ScanFor::Transfer,
        ];
        let ask = asks[(usize::from(first) + bytes.len()) % asks.len()];
        let mut state = Scan::start(&mut Carried::empty(), &cx).0;
        let stream = AskId {
            generation: 1,
            n: 1,
        };
        for line in lines.split(|&b| b == b'\n') {
            if !state.camera_on() {
                for msg in [Msg::Ask(ask), Msg::Streaming(stream)] {
                    let _ = route::<Scan>(&mut state, msg, &cx);
                }
            }
            let code = Msg::Code {
                stream,
                code: Bytes::new(line.to_vec()),
            };
            let _ = route::<Scan>(&mut state, code, &cx);
        }
    });
}
