//! The Sweep sheet a carded private key's Sweep way opens over another page goes off the screen
//! with that page, however it is left, and is up again with its key when the page is shown again;
//! Back over it erases the key, as a lock does. The camera is not routed on the device yet (`Device::fact` drops its
//! stream, and the fixtures have no camera), so the runtime cannot read a code: the app is driven
//! as the runtime drives it, by its messages, the scan's stream and code and its read card's
//! Sweep way sent as the scan feature's messages. Back is `AppPress::Back`, which is what the
//! root makes of both Back and Escape (`Device::input`).

use faraday_app_test::{TestView, seen};
use faraday_forms::Form;
use faraday_kernel::{AtLock, Carried, Feature, route};
use faraday_port::AskId;
use faraday_port::bytes::Bytes;

use crate::{App, AppPress, DeviceApp, Msg, Page};

/// A private key of the network the test view is on.
const WIF: &str = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";

/// Sends `msg` through the app and everything it sends itself, as the runtime does.
fn send(state: &mut DeviceApp, msg: Msg, view: &TestView) {
    let mut waiting = vec![msg];
    while let Some(msg) = waiting.pop() {
        let fx = route::<App>(state, msg, &view.ctx());
        waiting.extend(seen(fx).thens);
    }
}

fn device(msg: faraday_device::Msg) -> Msg {
    Msg::Device(msg)
}

fn scan(msg: faraday_scan::Msg) -> Msg {
    device(faraday_device::Msg::Scan(msg))
}

/// Add a key shown, its Scan asked, a WIF carded and the card's Sweep way pressed: the Sweep
/// sheet is up over Add a key with the key.
fn swept_over_add_a_key(view: &TestView) -> DeviceApp {
    let mut state = <App as Feature>::start(&mut Carried::empty(), &view.ctx()).0;
    let entry = Page::Device(faraday_device::Page::Keys(faraday_keys_area::Page::Entry));
    send(&mut state, Msg::from(AppPress::Open(entry)), view);
    let keys = |m| device(faraday_device::Msg::Keys(m));
    let form = faraday_keys_area::Msg::AddKey(faraday_add_key::Msg::Form(Form::Xprv.code()));
    send(&mut state, keys(form), view);
    let ask = faraday_keys_area::Ask::Scan(
        faraday_keys_area::Asker::AddKey,
        faraday_kernel::ScanFor::AddKey,
    );
    send(&mut state, keys(faraday_keys_area::Msg::Asked(ask)), view);
    let stream = AskId {
        generation: 1,
        n: 1,
    };
    for answer in super::backup_copy_scan::camera_starts(stream) {
        send(&mut state, scan(answer), view);
    }
    let code = Bytes::new(WIF.as_bytes().to_vec());
    send(
        &mut state,
        scan(faraday_scan::Msg::Code { stream, code }),
        view,
    );
    assert!(!state.device().sweep_open());
    let go = faraday_scan::Msg::Press(faraday_scan::Press::Go(0));
    send(&mut state, scan(go), view);
    assert!(state.device().sweep_open(), "the Sweep way opens the sheet");
    assert!(
        AtLock::holds(state.device()).typed,
        "the sheet holds the key"
    );
    assert_eq!(state.frame().nav().shown(), entry);
    state
}

fn gone(state: &DeviceApp) -> bool {
    !state.device().sweep_open() && !AtLock::holds(state.device()).typed
}

/// Invariant: Back over the Sweep sheet a carded key's Sweep way opened closes the sheet and erases the key, and the page under it stays.
/// Regression: Back fell through to the page under the sheet, so Add a key was left and the sheet stayed up over the page before it with the private key.
/// Owner: app
#[test]
fn back_over_a_carded_keys_sweep_sheet_closes_it_and_erases_the_key() {
    let view = TestView::device().with_selftest_passed();
    let mut state = swept_over_add_a_key(&view);
    let entry = state.frame().nav().shown();
    send(&mut state, Msg::Press(AppPress::Back), &view);
    assert!(gone(&state), "the sheet and its key are gone");
    assert_eq!(state.frame().nav().shown(), entry, "the page stays");
}

/// Invariant: Leaving the page under a carded key's Sweep sheet for Home, or for another page by the sidebar, takes the sheet off the screen and keeps its key; opening the page again puts the sheet up again with the key; a lock erases it.
/// Regression: The page left erased the key read, so the person read it again (A13); or the sheet and its private key stayed up over the next page; or the lock left the key (fe2344bf5).
/// Owner: app
#[test]
fn leaving_the_page_under_a_carded_keys_sweep_sheet_keeps_the_key_until_a_lock() {
    let view = TestView::device().with_selftest_passed();
    for to in [
        faraday_device::Page::Home,
        faraday_device::Page::TOOLS,
        faraday_device::Page::WALLETS,
    ] {
        let mut state = swept_over_add_a_key(&view);
        let entry = state.frame().nav().shown();
        send(
            &mut state,
            Msg::from(AppPress::Open(Page::Device(to))),
            &view,
        );
        assert_eq!(state.frame().nav().shown(), Page::Device(to));
        assert!(!state.device().sweep_open(), "the sheet is off the screen");
        assert!(AtLock::holds(state.device()).typed, "the key is kept");
        send(&mut state, Msg::from(AppPress::Open(entry)), &view);
        assert_eq!(state.frame().nav().shown(), entry, "back on the page");
        assert!(state.device().sweep_open(), "the sheet is up again");
        assert!(AtLock::holds(state.device()).typed);
        // Away once more, then a lock.
        send(
            &mut state,
            Msg::from(AppPress::Open(Page::Device(to))),
            &view,
        );
        AtLock::at_lock(&mut state);
        assert!(gone(&state), "a lock erases the key");
    }
}
