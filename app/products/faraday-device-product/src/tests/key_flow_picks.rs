//! The key flows ask which key (or wallet, or file) with the pick: a press on a row moves the flow
//! on, Back comes back to it, and a key the flow cannot take says why. Every flow's pick is the flow
//! container's, so one flow shows it here. Driven by drawn presses alone.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press.

use faraday_bip85::Press as B85;
use faraday_krux::{Press as KruxP, Source};
use faraday_present::FlowPress as F;
use faraday_present::Pressed as _;

use super::{
    KeysPress, ORDINARY, ORDINARY_TOO, Run, key_typed_on, keys_press, open_keys_page, with_typed_at,
};
use crate::{AppPress, Press};

const WIDE: (u16, u16, u16) = (1600, 1100, 160);
const NARROW: (u16, u16, u16) = (480, 640, 286);

/// Two ordinary keys loaded, on a window of `size`.
fn with_two_keys(size: (u16, u16, u16)) -> Run {
    key_typed_on(with_typed_at(size, ORDINARY), ORDINARY_TOO)
}

/// How many controls whose press `is` are drawn.
fn count(run: &Run, is: impl Fn(&Press) -> bool) -> usize {
    run.runtime.hits().iter().filter(|h| is(&h.press)).count()
}

/// The bar's Back, the flow's own or the app's.
fn back(run: &mut Run) {
    run.touch_where(|p| p.kind() == "faraday-present.Back" || *p == Press::App(AppPress::Back));
    run.rest();
}

fn bip85_row(p: &Press) -> bool {
    keys_press(|k| matches!(k, KeysPress::Bip85(F::Own(B85::Pick(_)))))(p)
}

/// Invariant: A flow that asks which key draws each loaded key as a row of its pick, on a wide window and on the small panel; pressing one goes on to the next step, and Back comes back to the keys.
/// Regression: The pick is drawn on one window and not the other, or Back from the next step does not land on the keys.
/// Owner: app
#[test]
fn child_keys_picks_its_key_on_either_window() {
    for size in [WIDE, NARROW] {
        let mut run = with_two_keys(size);
        open_keys_page(&mut run, faraday_kernel::Tool::Bip85);
        assert_eq!(count(&run, bip85_row), 2, "{size:?}: the keys' rows");
        run.touch_where(bip85_row);
        run.rest();
        assert_eq!(count(&run, bip85_row), 0, "{size:?}: the step moved on");
        back(&mut run);
        assert_eq!(count(&run, bip85_row), 2, "{size:?}: Back to the keys");
    }
}

fn krux_key_row(p: &Press) -> bool {
    keys_press(|k| matches!(k, KeysPress::Krux(F::Own(KruxP::Source(Source::Key(..))))))(p)
}

/// Krux codes on its Contents step.
fn krux_contents(run: &mut Run) {
    open_keys_page(run, faraday_kernel::Tool::KruxCode);
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
}

/// Invariant: Krux codes' Contents step draws a key with no 12 or 24 English words as a row that takes no press and says why, beside the words key's row that does.
/// Regression: The key with no words is a button whose press fails after it, or is left out with no word of why.
/// Owner: app
#[test]
fn krux_says_why_a_key_with_no_words_is_not_picked() {
    let mut run = with_typed_at(WIDE, ORDINARY);
    super::vaults_marks::xprv_typed_on(&mut run);
    krux_contents(&mut run);
    assert_eq!(
        count(&run, krux_key_row),
        1,
        "only the words key takes a press"
    );
    run.watch_text();
    let why = faraday_strings::EN.kef_tool_not_this_key;
    assert!(run.texts().iter().any(|t| t == why), "{:?}", run.texts());
}

fn node_row(p: &Press) -> bool {
    use faraday_lightning::{LightningPress, NodeSource, Press as L};
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Lightning(L::Lightning(F::Own(LightningPress::Pick(
                NodeSource::Key(_) | NodeSource::KeyCln(_)
            ))))
        )))
    )
}

/// Invariant: Lightning's source step draws the words key's two nodes as rows that take a press, and none that does for a key with no BIP-39 words beside it.
/// Regression: A key without words is offered a node that fails after the press.
/// Owner: app
#[test]
fn lightning_offers_no_node_of_a_key_with_no_words() {
    let mut run = with_typed_at(WIDE, ORDINARY);
    super::vaults_marks::xprv_typed_on(&mut run);
    open_keys_page(&mut run, faraday_kernel::Tool::LightningNode);
    assert_eq!(count(&run, node_row), 2, "the words key's two nodes alone");
}
