//! The flows. One per reveal the app asks (07 TS19), each named in `reveals.rs`.

use faraday_addresses::{ExplorePress, Eye};
use faraday_device::Press as D;

use crate::harness::{self, Run};

/// A published 24-word BIP-39 test vector (Trezor's, entropy `f585c11a…9d8f`).
const WORDS: &str = "void come effort suffer camp survey warrior heavy shoot primary clutch crush open amazing screen patrol group space point ten exist slush involve unfold";

fn explore(press: ExplorePress) -> impl Fn(&faraday_device_product::Press) -> bool {
    harness::device(D::Wallets(faraday_wallets_area::Press::Addresses(
        faraday_addresses::Press::Explore(press),
    )))
}

fn explore_eye(eye: Eye) -> impl Fn(&faraday_device_product::Press) -> bool {
    explore(ExplorePress::Eye(eye))
}

/// Explore opened on its Path page, where the eyes are, with the layout that draws them.
fn explore_path(run: &mut Run) {
    harness::open_tool(run, faraday_kernel::Tool::Explore);
}

/// Invariant: A key's words shown behind Explore's eye are not live in any block once the eye is closed, nor after a lock.
/// Regression: The words shown were kept in a string the page held after the eye closed.
/// Owner: app
#[test]
fn explore_words_eye() {
    let mut run = Run::tall();
    harness::add_key(&mut run, WORDS);
    explore_path(&mut run);
    harness::watch(&[WORDS.as_bytes()]);
    let before = harness::copies();
    run.ink(true);
    run.bring_where(explore_eye(Eye::Secret));
    harness::understood(&mut run);
    run.rest();
    assert!(
        run.shows("slush"),
        "the eye drew no words: the flow does not reach the reveal"
    );
    run.ink(false);
    run.bring_where(explore_eye(Eye::Secret));
    run.rest();
    harness::no_more_than("words after the eye closed", before);
    harness::lock(&mut run);
    harness::nothing_live("words after a lock");
}
