//! Home's Scan on Faraday Demo lands on Home with what it brought marked Just scanned in the
//! session pane (`docs/SCANNING.md` §5.4, F356), by drawn presses and the fixture's camera.

use faraday_strings::EN;

use super::Run;
use super::home_scan::{
    TESTNET, WIDE, rest, samples, scanning_at, seed_sheet, seed_sheet_up, texts,
};

/// The rows of the drawn pane marked Just scanned: the headline each is drawn with.
fn marked(run: &Run) -> Vec<String> {
    let texts = texts(run);
    texts
        .iter()
        .enumerate()
        .filter(|(_, t)| t.as_str() == EN.session_mark_just_scanned)
        .filter_map(|(i, _)| texts.get(i + 1).cloned())
        .collect()
}

fn fp(bytes: [u8; 4]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Invariant: In the Demo, a sample seed read on Home's Scan, loaded with Use without a passphrase, ends on Home with the key's row marked Just scanned and no other.
/// Regression: The seed sheet closed on Home with nothing to say which row the scan had brought: the pane was not told what landed.
/// Owner: app
#[test]
fn a_sample_scanned_on_home_lands_on_its_marked_row() {
    let [(code, title, plain, _), ..] = samples();
    let mut run = seed_sheet_up(WIDE[0], &code, title);
    run.touch_where(&|p| seed_sheet(p, "Plain"));
    rest(&mut run);
    assert_eq!(marked(&run), vec![fp(plain)]);
}

/// Invariant: In the Demo, a wallet description read on Home's Scan is loaded as a wallet with no Restore between, and Home shows the wallet's row marked Just scanned and no other.
/// Regression: Home's Scan opened Restore on a scanned description, or the pane was not told what landed.
/// Owner: app
#[test]
fn a_description_scanned_on_home_loads_the_wallet_and_marks_its_row() {
    let mut run = scanning_at(WIDE[0]);
    run.fixtures.camera_sees_qr(TESTNET.as_bytes());
    rest(&mut run);
    assert!(!run.fixtures.camera_running(), "the read ended the scan");
    assert_eq!(
        marked(&run),
        vec![EN.wallet_default_name.to_string()],
        "{:?}",
        texts(&run)
    );
}
