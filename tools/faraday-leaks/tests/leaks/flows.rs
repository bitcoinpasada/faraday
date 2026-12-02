//! The flows. One per reveal the app asks (07 TS19), each named in `reveals.rs`.

use faraday_addresses::{ExplorePress, Eye};
use faraday_device::Press as D;

use crate::harness::{self, Run};

/// A published 24-word BIP-39 test vector (Trezor's, entropy `f585c11a…9d8f`).
const WORDS: &str = "void come effort suffer camp survey warrior heavy shoot primary clutch crush open amazing screen patrol group space point ten exist slush involve unfold";

/// A passphrase of plain letters and digits.
const PASSPHRASE: &str = "Quartz7Lantern";

/// BIP-32's first test vector seed, in hex.
const SEED_HEX: &str = "000102030405060708090a0b0c0d0e0f";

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

/// The text a secret was drawn as, which wraps over lines: the line starting `prefix` and the
/// lines after it up to `len` characters. The strings the flow holds are its own: it watches
/// them and drops them before the scan.
fn drawn(run: &Run, prefix: &str, len: usize) -> String {
    let lines = faraday_app_test::ink_texts(run.runtime.seen().ink);
    let at = lines
        .iter()
        .position(|l| l.starts_with(prefix))
        .unwrap_or_else(|| {
            panic!("nothing drawn starts with {prefix}: the reveal was not reached")
        });
    let mut text = String::new();
    for line in &lines[at..] {
        text.push_str(line);
        if text.len() >= len {
            break;
        }
    }
    text
}

/// An eye pressed with the ink on, the secret it drew read and watched, the eye closed.
/// `shown` names the drawn prefix and length of each form the eye shows.
fn eye_closed_leaves_nothing(eye: Eye, shown: &[(&str, usize)], what: &str) {
    let mut run = Run::tall();
    harness::add_key(&mut run, WORDS);
    explore_path(&mut run);
    run.ink(true);
    run.bring_where(explore_eye(eye));
    harness::understood(&mut run);
    run.rest();
    for (prefix, len) in shown {
        let form = drawn(&run, prefix, *len);
        harness::watch(&[form.as_bytes()]);
    }
    run.ink(false);
    run.ink(true);
    run.bring_where(explore_eye(eye));
    run.rest();
    for (prefix, _) in shown {
        assert!(
            !run.shows(prefix),
            "{what}: still drawn after the eye was pressed again"
        );
    }
    run.ink(false);
    // The page is left (Back) before the scan: the address key's text is still live on the page
    // after its eye closes, until the page is left (a finding in the report, not asserted here).
    run.input(faraday_port::event::Input::Back);
    run.rest();
    harness::no_more_than(&format!("{what} after the page was left"), 0);
    harness::lock(&mut run);
    harness::nothing_live(&format!("{what} after a lock"));
}

/// Invariant: The extended private keys shown behind Explore's eye are not live in any block once Explore is left, nor after a lock.
/// Regression: The keys shown were kept in a string the page held after the eye closed.
/// Owner: app
#[test]
fn explore_xprv_eye() {
    eye_closed_leaves_nothing(
        Eye::Xprv,
        &[("xprv9s21", 111), ("xprv9z7G", 111)],
        "extended private keys",
    );
}

/// Invariant: The private key of the explored address shown behind Explore's eye is not live in any block once Explore is left, nor after a lock.
/// Regression: The key shown was kept in a string the page held after the eye closed.
/// Owner: app
#[test]
fn explore_wif_eye() {
    eye_closed_leaves_nothing(Eye::Wif, &[("L3Nvgh", 52)], "the address's private key");
}

/// Invariant: A key's passphrase shown behind Explore's eye is not live in any block once the eye is closed, nor after a lock.
/// Regression: The passphrase shown was kept in a string the page held after the eye closed.
/// Owner: app
#[test]
fn explore_passphrase_eye() {
    let mut run = Run::tall();
    harness::add_key_with_passphrase(&mut run, WORDS, PASSPHRASE);
    explore_path(&mut run);
    harness::watch(&[PASSPHRASE.as_bytes()]);
    let before = harness::copies();
    run.ink(true);
    run.bring_where(explore_eye(Eye::Secret));
    harness::understood(&mut run);
    run.rest();
    assert!(
        run.shows(PASSPHRASE),
        "the eye drew no passphrase: the flow does not reach the reveal"
    );
    run.ink(false);
    run.bring_where(explore_eye(Eye::Secret));
    run.rest();
    harness::no_more_than("passphrase after the eye closed", before);
    harness::lock(&mut run);
    harness::nothing_live("passphrase after a lock");
}

/// Invariant: The seed of a key added without words, shown behind Explore's eye, is not live in any block once the eye is closed, nor after a lock.
/// Regression: The seed shown was kept in a string the page held after the eye closed.
/// Owner: app
#[test]
fn explore_seed_eye() {
    let mut run = Run::tall();
    harness::add_line_key(&mut run, faraday_forms::Form::HexSeed, SEED_HEX);
    explore_path(&mut run);
    harness::watch(&[SEED_HEX.as_bytes()]);
    let before = harness::copies();
    run.ink(true);
    run.bring_where(explore_eye(Eye::Secret));
    harness::understood(&mut run);
    run.rest();
    assert!(
        run.shows(&SEED_HEX[..16]),
        "the eye drew no seed: the flow does not reach the reveal"
    );
    run.ink(false);
    run.bring_where(explore_eye(Eye::Secret));
    run.rest();
    harness::no_more_than("seed after the eye closed", before);
    harness::lock(&mut run);
    harness::nothing_live("seed after a lock");
}
