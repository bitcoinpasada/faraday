//! A secret shown stays shown under a sheet it opens itself (its Secret out sheet, a question
//! about it), the menu and the guide: put away, the secret is on the screen as it was left. A QR
//! coming on the screen takes every other secret off it, and so does a device that can capture
//! the screen arriving.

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
use crate::{AppPress, Press};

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

/// Invariant: With Lightning node key's private key shown, Out (the Secret out sheet) opens over it and put away by Back or Escape the private key still shows; Show as QR of the node ID brings up its code sheet with the private key taken off the screen, and it stays off once the sheet is put away; a capture device arriving takes a shown key off.
/// Regression: A sheet opened from the page that showed a secret hid the secret, so the person pressed Show again after every look at its way out; or a QR came on the screen beside a secret the camera pointed at it would read.
/// Owner: app
#[test]
fn the_node_keys_out_sheet_leaves_it_shown_and_a_qr_hides_it() {
    for way in [Input::Back, Input::Key(Key::Escape)] {
        let mut run = node_key_shown();
        assert!(node_key_shows(&mut run), "{:?}", run.texts());
        let before = run.sheets();
        run.touch_where(lightning(|l| *l == LightningPress::Out));
        run.rest();
        assert_eq!(run.sheets(), before + 1, "Out opens its sheet");
        put_away(&mut run, way);
        assert!(node_key_shows(&mut run), "Out, {way:?}: {:?}", run.texts());
        // Show as QR of the node ID: the code sheet comes up and the private key goes.
        run.touch_where(lightning(|l| *l == LightningPress::Code));
        run.rest();
        assert_eq!(run.sheets(), before + 1, "Show as QR opens its sheet");
        assert!(!node_key_shows(&mut run), "{:?}", run.texts());
        put_away(&mut run, way);
        assert!(!node_key_shows(&mut run), "{way:?}: {:?}", run.texts());
        reveal(&mut run, lightning(|l| matches!(l, LightningPress::Show)));
        assert!(node_key_shows(&mut run), "{:?}", run.texts());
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
    assert!(
        texts(&mut run).iter().any(|t| t == SHUT),
        "{:?}",
        run.texts()
    );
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

fn guide_open(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Guide(
            faraday_guide_sheet::Press::Open(_)
        )))
    )
}

fn guide_close(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Guide(
            faraday_guide_sheet::Press::Close
        )))
    )
}

/// Child keys at child words' Value card on a display of `size`, the words shown.
fn child_words_shown_at(size: (u16, u16, u16)) -> Run {
    let mut run = at_child_key_result(size);
    run.watch_text();
    assert!(
        texts(&mut run).iter().any(|t| t == SHUT),
        "{:?}",
        run.texts()
    );
    reveal(&mut run, own(|p| *p == P::Show));
    run
}

/// Invariant: With Child keys' words shown, the bar's menu (More) and the guide each come over or beside the page and leave them shown: put away by Back, Escape or the guide's Close, the words are on the screen as they were, on a wide display (the guide a pane) and a small one (the guide a sheet).
/// Regression: Every frame sheet hid the page's secrets, so opening the guide or the menu from a shown secret closed it and the person pressed the eye again for no risk to it.
/// Owner: app
#[test]
fn the_guide_and_the_menu_leave_a_shown_secret_shown() {
    for size in [(1280, 800, 96), (480, 640, 286)] {
        for way in [Input::Back, Input::Key(Key::Escape)] {
            let mut run = child_words_shown_at(size);
            assert!(child_words_show(&mut run), "{size:?}: {:?}", run.texts());
            // The bar's menu, where the bar has one (the small panel's), put away.
            let more = Press::App(AppPress::More);
            if run.draws_where(|p| *p == more) {
                run.touch(&more);
                run.rest();
                assert!(run.sheets() > 0, "{size:?}: the menu is up");
                put_away(&mut run, way);
                assert!(
                    child_words_show(&mut run),
                    "menu, {size:?}, {way:?}: {:?}",
                    run.texts()
                );
            }
            // The guide, from the bar where it is drawn, else from the menu.
            if !run.draws_where(guide_open) {
                run.touch(&more);
                run.rest();
            }
            run.touch_where(guide_open);
            run.rest();
            assert!(
                run.sheets() > 0 || run.draws_where(guide_close),
                "{size:?}: the guide is up"
            );
            put_away(&mut run, way);
            if run.draws_where(guide_close) {
                run.touch_where(guide_close);
                run.rest();
            }
            assert!(!run.draws_where(guide_close), "{size:?}: the guide is away");
            assert!(
                child_words_show(&mut run),
                "guide, {size:?}, {way:?}: {:?}",
                run.texts()
            );
        }
    }
}
