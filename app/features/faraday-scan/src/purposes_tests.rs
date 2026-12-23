//! The scans that file nothing, each asked by one feature (`docs/SCANNING.md` §1): what
//! goes up to its asker as read, what it names, and that none waits for the stick.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{Carried, Feature, ScanFor, route};
use faraday_port::AskId;
use faraday_port::bytes::Bytes;

use crate::{Msg, Out, Scan, State};

const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                     abandon abandon about";
const XPUB: &str = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";
/// Bitcoin's genesis block header, as its 80 bytes in hex (Bitcoin Core's chainparams).
const GENESIS: &str = "0100000000000000000000000000000000000000000000000000000000000000000000003ba3edfd7a7b12b27ac72c3e67768f617fc81bc3888a51323a9fb8aa4b1e5e4a29ab5f49ffff001d1dac2b7c";

fn unhex(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .filter_map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect()
}

/// What a scan for `ask` sends up when the camera reads `code`.
fn read(view: &TestView, ask: ScanFor, code: &[u8]) -> Vec<Out> {
    let cx = view.ctx();
    let mut s: State = <Scan as Feature>::start(&mut Carried::empty(), &cx).0;
    let stream = AskId {
        generation: 1,
        n: 1,
    };
    let _ = crate::tests::begun(&mut s, view, Msg::Ask(ask), stream);
    let code = Bytes::new(code.to_vec());
    seen(route::<Scan>(&mut s, Msg::Code { stream, code }, &cx)).outs
}

/// The text a scan sent up to its asker, if it sent any.
fn up(outs: &[Out]) -> Option<Vec<u8>> {
    outs.iter().find_map(|o| match o {
        Out::Read(_, t) => Some(t.as_str().as_bytes().to_vec()),
        Out::Code(_, b) => Some(b.expose().to_vec()),
        Out::Camera(_)
        | Out::Way(..)
        | Out::TypeWords
        | Out::OwnCode
        | Out::Closed
        | Out::Received(_)
        | Out::Card(..)
        | Out::Late
        | Out::Hide => None,
    })
}

/// Invariant: Check a timestamp's header scan takes a block header's 80 bytes as the camera read them, and their hex as text; a seed's words read there go nowhere.
/// Regression: The header scan was a copy check's, which turned the 80 bytes into lossy text the check could never read, and handed a seed up to the check.
/// Owner: app
#[test]
fn the_header_scan_takes_the_80_bytes_as_read() {
    let view = TestView::device().with_selftest_passed();
    let header = unhex(GENESIS);
    assert_eq!(up(&read(&view, ScanFor::OtsHeader, &header)), Some(header));
    let hex = GENESIS.as_bytes().to_vec();
    assert_eq!(up(&read(&view, ScanFor::OtsHeader, &hex)), Some(hex));
    assert_eq!(up(&read(&view, ScanFor::OtsHeader, WORDS.as_bytes())), None);
}

/// Invariant: My seed's Compare takes a key with a stick in, as nothing it reads is loaded; a seed's words read there go nowhere.
/// Regression: Compare asked Home's scan, which waits for the stick to be out and hands a seed up.
/// Owner: app
#[test]
fn the_compare_scan_takes_a_key_with_a_stick_in_and_names_a_seed() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let xpub = XPUB.as_bytes().to_vec();
    assert_eq!(up(&read(&view, ScanFor::SeedCompare, &xpub)), Some(xpub));
    assert_eq!(
        up(&read(&view, ScanFor::SeedCompare, WORDS.as_bytes())),
        None
    );
}
