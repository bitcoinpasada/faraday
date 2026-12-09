//! A secret shown stays shown under a sheet it opens itself (its code, its Secret out sheet, a
//! question about it): put away, the secret is on the screen as it was left. A device that can
//! capture the screen arriving still takes it off.

#![cfg(test)]

use faraday_bip85::Press as P;
use faraday_fixture_adapters::Scripted;
use faraday_lightning::{LightningPress, NodeSource};
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::lightning_out::lightning;
use super::{KeysPress, Run, at_child_key_result, keys_press, pikvm, with_the_key_loaded};
use crate::Press;

/// The mask the reveal draws over a value that is shut: eight bullets.
const SHUT: &str = "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}";

fn understood(p: &Press) -> bool {
    p.kind() == "faraday-devices.Understood"
}

/// The text the last frame drew, after the screen settled.
fn texts(run: &mut Run) -> Vec<String> {
    run.rest();
    run.texts()
}

/// A press of the eye or Show: the device check's sheet asks first, and I understand opens it.
fn reveal(run: &mut Run, show: impl Fn(&Press) -> bool) {
    run.touch_where(show);
    run.rest();
    if run.draws_where(understood) {
        run.touch_where(understood);
        run.rest();
    }
}

/// Every sheet put away by the person's way out of it: Back, or Escape.
fn put_away(run: &mut Run, way: Input) {
    while run.sheets() > 0 {
        run.input(way);
        run.rest();
    }
}

/// A PiKVM, a capture device's other side, plugged in; the device check's sheet that says so put
/// away.
fn capture_arrives(run: &mut Run) {
    run.fixtures.input(&[Scripted::Usb(vec![pikvm()])]);
    run.settle();
    put_away(run, Input::Back);
}

/// Lightning node key on a loaded key's node, its private key shown.
fn node_key_shown() -> Run {
    let mut run = with_the_key_loaded();
    run.watch_text();
    run.open_tool(faraday_kernel::Tool::LightningNode);
    run.touch_where(lightning(|l| {
        matches!(l, LightningPress::Pick(NodeSource::Key(_)))
    }));
    run.rest();
    reveal(&mut run, lightning(|l| matches!(l, LightningPress::Show)));
    run
}

fn node_key_shows(run: &mut Run) -> bool {
    texts(run).iter().any(|t| t == EN.lightning_hide)
}

/// Invariant: With Lightning node key's private key shown, Show as QR of the node ID and Out (the Secret out sheet) each open a sheet over it, and put away by Back or Escape the private key still shows; a capture device arriving then takes it off.
/// Regression: A sheet opened from the page that showed a secret hid the secret, so the person pressed Show again after every look at its code or its way out.
/// Owner: app
#[test]
fn the_node_keys_own_sheets_leave_it_shown() {
    for way in [Input::Back, Input::Key(Key::Escape)] {
        let mut run = node_key_shown();
        assert!(node_key_shows(&mut run), "{:?}", run.texts());
        for (name, opens) in [("Show as QR", LightningPress::Code), ("Out", LightningPress::Out)] {
            let before = run.sheets();
            run.touch_where(lightning(|l| *l == opens));
            run.rest();
            assert_eq!(run.sheets(), before + 1, "{name} opens its sheet");
            put_away(&mut run, way);
            assert!(
                node_key_shows(&mut run),
                "{name}, {way:?}: {:?}",
                run.texts()
            );
        }
        capture_arrives(&mut run);
        assert!(!node_key_shows(&mut run), "{:?}", run.texts());
    }
}

/// A press of Child keys' own whose press `is`.
fn own(is: impl Fn(&P) -> bool) -> impl Fn(&Press) -> bool {
    keys_press(move |k| matches!(k, KeysPress::Bip85(FlowPress::Own(p)) if is(p)))
}

/// Child keys at child words' Value card, the words shown.
fn child_words_shown() -> Run {
    let mut run = at_child_key_result((1366, 768, 96));
    run.watch_text();
    assert!(texts(&mut run).iter().any(|t| t == SHUT), "{:?}", run.texts());
    reveal(&mut run, own(|p| *p == P::Show));
    run
}

fn child_words_show(run: &mut Run) -> bool {
    !texts(run).iter().any(|t| t == SHUT)
}

/// Invariant: With Child keys' words shown on the Value card, "Record it as a child seed?" (Load) and Save as a file (the Secret out sheet) each open a sheet over them, and put away by Back or Escape the words still show; a capture device arriving then takes them off.
/// Regression: A sheet opened from the page that showed a secret hid the secret, so the person pressed the eye again after every question about it.
/// Owner: app
#[test]
fn the_child_words_own_sheets_leave_them_shown() {
    for way in [Input::Back, Input::Key(Key::Escape)] {
        let mut run = child_words_shown();
        assert!(child_words_show(&mut run), "{:?}", run.texts());
        for (name, opens) in [("Load", P::Load), ("Save as a file", P::File)] {
            let before = run.sheets();
            run.touch_where(own(|p| *p == opens));
            run.rest();
            assert!(
                run.sheets() > before || run.draws_where(own(|p| *p == P::Unask)),
                "{name} opens its sheet"
            );
            put_away(&mut run, way);
            if run.draws_where(own(|p| *p == P::Unask)) {
                run.input(way);
                run.rest();
            }
            assert!(
                child_words_show(&mut run),
                "{name}, {way:?}: {:?}",
                run.texts()
            );
        }
        capture_arrives(&mut run);
        assert!(!child_words_show(&mut run), "{:?}", run.texts());
    }
}
