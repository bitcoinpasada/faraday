//! What the device composite does with an area's reveal and scan and the answers to them.

use faraday_app_test::{TestView, seen};
use faraday_forms::Form;
use faraday_kernel::{AtLock, Carried, Ctx, Feature, FlowMsg, Gate, Notice};
use faraday_key_making::{Press as Making, Way};
use faraday_keygen::{Own, Press as KeyPress, STARTS};
use faraday_text::secret::SecretText;

use crate::{Device, Msg, Out, State};

/// Runs a message and every message it queues, as the runtime does, and gives what went up.
fn settle(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Vec<Out> {
    let mut outs = Vec::new();
    let mut waiting = vec![msg];
    while let Some(msg) = waiting.pop() {
        let fx = seen(Device::update(state, msg, cx));
        outs.extend(fx.outs);
        waiting.extend(fx.thens);
    }
    outs
}

fn keys(m: faraday_keys_area::Msg) -> Msg {
    Msg::Keys(m)
}

/// New key at the step where the made words wait to be shown.
fn new_key_made(state: &mut State, cx: &Ctx<'_>) {
    let own = |own| keys(faraday_keys_area::Msg::KeyGen(FlowMsg::Own(own)));
    let making = |p| own(Own::Press(KeyPress::Making(p)));
    let _ = settle(
        state,
        own(Own::Press(KeyPress::Start(STARTS[0].index()))),
        cx,
    );
    let _ = settle(state, making(Making::Words(12)), cx);
    let _ = settle(state, making(Making::Way(Way::Coins.index())), cx);
    let _ = settle(
        state,
        keys(faraday_keys_area::Msg::KeyGen(FlowMsg::Forward)),
        cx,
    );
    for _ in 0..128 {
        let _ = settle(state, making(Making::Flip(false)), cx);
    }
    let _ = settle(
        state,
        keys(faraday_keys_area::Msg::KeyGen(FlowMsg::Forward)),
        cx,
    );
}

fn show() -> Msg {
    keys(faraday_keys_area::Msg::KeyGen(FlowMsg::Own(Own::Press(
        KeyPress::Making(Making::Show),
    ))))
}

fn shown(state: &State) -> bool {
    state.keys().keygen().inner().making().shown()
}

/// Invariant: A Show on New key is answered by the device check into New key, not up to the root, and a lock or a page left between the press and the answer drops the answer.
/// Regression: The device composite sent every answer of the device check up to the root, so the words never showed; or kept the ask across a lock.
/// Owner: app
#[expect(
    clippy::disallowed_methods,
    reason = "the test makes a vault owner's gate to see it go up"
)]
#[test]
fn the_device_checks_answer_to_an_area_goes_back_into_it() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    new_key_made(&mut state, &cx);
    let outs = settle(&mut state, show(), &cx);
    // The Devices sheet holds the press; the person's I understand lets it through.
    assert!(matches!(outs.as_slice(), [Out::Front(_)]));
    assert!(!shown(&state));
    let understood = Msg::Devices(faraday_devices::Press::Understood.into());
    let outs = settle(&mut state, understood, &cx);
    assert!(!outs.iter().any(|o| matches!(o, Out::Top(_))));
    assert!(shown(&state));
    // A gate of the vault owner's goes up to the root as it did.
    let vault = Gate::of_vaults(0).expect("a vault gate");
    let up = settle(&mut state, Msg::Cleared(vault), &cx);
    assert!(matches!(
        up.as_slice(),
        [Out::Top(faraday_kernel::Top::Cleared(g))] if *g == vault
    ));
    // A lock, and a page left, between the ask and the answer.
    for lock in [true, false] {
        let mut state = Device::start(&mut Carried::empty(), &cx).0;
        new_key_made(&mut state, &cx);
        // The device check is holding the press: its answer is still to come.
        state.waiting.ask_reveal(crate::Area::Keys);
        if lock {
            state.at_lock();
        } else {
            let _ = Device::notice(&mut state, &Notice::Left, &cx);
        }
        let outs = settle(&mut state, Msg::Cleared(Gate::app(1)), &cx);
        assert!(matches!(outs.as_slice(), [Out::Top(_)]));
        assert!(!shown(&state));
    }
}

/// Invariant: A scan Add a key asked for is read by the scan feature and its text fills Add a key's line, and a lock or a page left between the ask and the text drops it.
/// Regression: The device composite dropped the area's scan, so Scan did nothing and no text ever came back.
/// Owner: app
#[test]
fn a_scan_add_a_key_asked_for_fills_its_line() {
    let view = TestView::device();
    let cx = view.ctx();
    let text = || SecretText::of("xprv-scanned");
    let ready = |state: &mut State| {
        let form = faraday_keys_area::Msg::AddKey(faraday_add_key::Msg::Form(Form::Xprv.code()));
        let _ = settle(state, keys(form), &cx);
        let scan = keys(faraday_keys_area::Msg::AddKey(
            faraday_add_key::Press::Scan.into(),
        ));
        let outs = settle(state, scan, &cx);
        assert!(matches!(outs.as_slice(), [Out::Camera(true)]));
    };
    let read = |state: &mut State| settle(state, Msg::Scan(faraday_scan::Msg::Read(text())), &cx);
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    ready(&mut state);
    assert!(!state.keys().add_key().typed());
    let _ = read(&mut state);
    assert!(state.keys().add_key().typed());
    // A page left, and a lock, between the ask and the text.
    for lock in [true, false] {
        let mut state = Device::start(&mut Carried::empty(), &cx).0;
        ready(&mut state);
        if lock {
            state.at_lock();
        } else {
            let _ = Device::notice(&mut state, &Notice::Left, &cx);
        }
        let _ = read(&mut state);
        assert!(!state.keys().add_key().typed());
    }
}
