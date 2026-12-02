//! The flows. One per reveal the app asks (07 TS19), each named in `reveals.rs`.

use faraday_addresses::{ExplorePress, Eye};
use faraday_device::Press as D;
use faraday_leak_scan::Leak;
use faraday_present::Pressed as _;

use crate::harness::{self, Run};

/// A published 24-word BIP-39 test vector (Trezor's, entropy `f585c11a…9d8f`).
const WORDS: &str = "void come effort suffer camp survey warrior heavy shoot primary clutch crush open amazing screen patrol group space point ten exist slush involve unfold";

fn explore_eye(eye: Eye) -> impl Fn(&faraday_device_product::Press) -> bool {
    harness::device(D::Wallets(faraday_wallets_area::Press::Addresses(
        faraday_addresses::Press::Explore(ExplorePress::Eye(eye)),
    )))
}

/// Invariant: A key's words shown behind Explore's eye are not live in any block once the eye is closed, nor after a lock.
/// Regression: The words shown were kept in a string the page held after the eye closed.
/// Owner: app
#[test]
fn explore_words_eye() {
    let mut run = Run::start();
    harness::add_key(&mut run, WORDS);
    harness::open_tool(&mut run, faraday_kernel::Tool::Explore);
    harness::watch(&[WORDS.as_bytes()]);
    run.bring_where(explore_eye(Eye::Secret));
    harness::understood(&mut run);
    run.rest();
    assert!(Leak::live(), "the eye showed no words: the flow does not reach the reveal");
    run.bring_where(explore_eye(Eye::Secret));
    run.rest();
    harness::nothing_live("words after the eye closed");
    harness::lock(&mut run);
    drop(run);
    harness::nothing_live("words after a lock");
}

#[test]
fn zz_probe() {
    let mut run = Run::start();
    harness::add_key(&mut run, WORDS);
    harness::open_tool(&mut run, faraday_kernel::Tool::Explore);
    for k in [faraday_port::event::Key::Tab, faraday_port::event::Key::Tab, faraday_port::event::Key::Tab, faraday_port::event::Key::Tab,faraday_port::event::Key::Tab,faraday_port::event::Key::Tab,faraday_port::event::Key::Tab,faraday_port::event::Key::Tab,faraday_port::event::Key::Tab,faraday_port::event::Key::Tab,faraday_port::event::Key::Tab,faraday_port::event::Key::Tab] {
        run.input(faraday_port::event::Input::Key(k));
        run.rest();
        let k: Vec<_> = run.runtime.hits().iter().map(|h| h.press.kind()).collect();
        eprintln!("EXPLORE {}", k.len());
    }
    let k: Vec<_> = run.runtime.hits().iter().map(|h| h.press.kind()).collect();
    eprintln!("EXPLORE {k:?}");
    run.input(faraday_port::event::Input::Scroll { at: faraday_port::values::Point { x: 240, y: 320 }, dy: 400 });
    run.rest();
    let k: Vec<_> = run.runtime.hits().iter().map(|h| h.press.kind()).collect();
    eprintln!("SCROLL {k:?}");
}
