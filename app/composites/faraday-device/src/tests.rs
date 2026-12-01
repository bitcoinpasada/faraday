//! What the device composite does with an area's reveal and scan and the answers to them.

use faraday_app_test::{TestView, seen};
use faraday_forms::Form;
use faraday_kernel::{AtLock, Carried, Ctx, Feature, FlowMsg, Gate};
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

/// New key with Show pressed while a device is held: the Devices sheet holds the press, and the
/// gate it holds is the one the answer will carry.
fn show_held(state: &mut State, cx: &Ctx<'_>) -> Gate {
    new_key_made(state, cx);
    let outs = settle(state, show(), cx);
    assert!(matches!(outs.as_slice(), [Out::Front(_)]));
    assert!(!shown(state));
    state
        .devices()
        .waiting()
        .expect("the sheet holds the press")
}

fn understood() -> Msg {
    Msg::Devices(faraday_devices::Press::Understood.into())
}

/// Invariant: A Show on New key is answered by the device check into New key, not up to the root, and a lock, a page left or the sheet's Cancel between the press and the answer drops the answer.
/// Regression: The device composite sent every answer of the device check up to the root, so the words never showed; or kept the ask across a lock, a page left or a Cancel, so a late answer showed them.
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
    let _ = show_held(&mut state, &cx);
    // The person's I understand lets the press through.
    let outs = settle(&mut state, understood(), &cx);
    assert!(!outs.iter().any(|o| matches!(o, Out::Top(_))));
    assert!(shown(&state));
    // A gate of the vault owner's goes up to the root as it did.
    let vault = Gate::of_vaults(0).expect("a vault gate");
    let up = settle(&mut state, Msg::Cleared(vault), &cx);
    assert!(matches!(
        up.as_slice(),
        [Out::Top(faraday_kernel::Top::Cleared(g))] if *g == vault
    ));
    // Between the ask and the answer: a lock, New key's page left (the message the product sends
    // for it) and the Devices sheet's Cancel (what Back sends over it). The answer then goes
    // up as nobody's, and does not reach the area even if it comes by another way.
    for between in 0..3 {
        let mut state = Device::start(&mut Carried::empty(), &cx).0;
        let gate = show_held(&mut state, &cx);
        match between {
            0 => state.at_lock(),
            1 => {
                let _ = settle(&mut state, keys(faraday_keys_area::Msg::Left), &cx);
            }
            _ => {
                let _ = settle(&mut state, Msg::devices_away(), &cx);
            }
        }
        let outs = settle(&mut state, Msg::Cleared(gate), &cx);
        assert!(matches!(outs.as_slice(), [Out::Top(_)]));
        assert!(!shown(&state));
        let _ = settle(&mut state, keys(faraday_keys_area::Msg::Cleared(gate)), &cx);
        assert!(!shown(&state));
    }
}

/// Invariant: The Lock sheet coming up over the Devices sheet ends the press that waited under it: its late answer shows nothing.
/// Regression: The ask survived the Lock sheet replacing the Devices sheet, so the area kept a record that no sheet could answer.
/// Owner: app
#[test]
fn a_lock_sheet_over_the_devices_sheet_ends_the_ask() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let gate = show_held(&mut state, &cx);
    let lock = Msg::Power(faraday_power::Msg::Show(faraday_power::Which::LockAsk));
    let _ = settle(&mut state, lock, &cx);
    let _ = settle(&mut state, keys(faraday_keys_area::Msg::Cleared(gate)), &cx);
    assert!(!shown(&state));
}

/// Invariant: A scan Add a key asked for fills Add a key's line, and a lock or a page left between the ask and the text drops it.
/// Regression: The device composite dropped the area's scan, so no text ever came back; or kept the ask across a lock or a page left, so a scan nobody waited for landed in Add a key.
/// Owner: app
#[test]
fn a_scan_add_a_key_asked_for_fills_its_line() {
    let view = TestView::device();
    let cx = view.ctx();
    let text = || SecretText::of("xprv-scanned");
    let open_form = |state: &mut State| {
        let form = faraday_keys_area::Msg::AddKey(faraday_add_key::Msg::Form(Form::Xprv.code()));
        let _ = settle(state, keys(form), &cx);
    };
    // Add a key draws no Scan yet: the ask is the message its press will send, lifted by the
    // area (`Out::Scan`) and routed here as the composite routes it.
    let ready = |state: &mut State| {
        open_form(state);
        let ask = keys(faraday_keys_area::Msg::Asked(faraday_keys_area::Ask::Scan(
            faraday_keys_area::Asker::AddKey,
            faraday_kernel::ScanFor::Key,
        )));
        let outs = settle(state, ask, &cx);
        assert!(matches!(outs.as_slice(), [Out::Camera(true)]));
    };
    let read = |state: &mut State| settle(state, Msg::Scan(faraday_scan::Msg::Read(text())), &cx);
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    ready(&mut state);
    assert!(!state.keys().add_key().typed());
    let _ = read(&mut state);
    assert!(state.keys().add_key().typed());
    // A lock, and a page left, between the ask and the text; the form is shown again after, so
    // only the dropped ask keeps the text out.
    for lock in [true, false] {
        let mut state = Device::start(&mut Carried::empty(), &cx).0;
        ready(&mut state);
        if lock {
            state.at_lock();
        } else {
            let _ = settle(&mut state, keys(faraday_keys_area::Msg::Left), &cx);
        }
        open_form(&mut state);
        // Each record is dropped on its own: the composite's (reverting its wipe in `update` or
        // `at_lock` leaves one) and the area's (an answer sent to the area directly lands nowhere).
        assert!(state.waiting.scanned().is_none());
        let _ = settle(
            &mut state,
            keys(faraday_keys_area::Msg::Scanned(text())),
            &cx,
        );
        assert!(!state.keys().add_key().typed());
        let _ = read(&mut state);
        assert!(!state.keys().add_key().typed());
    }
}

/// Invariant: A backup the last build carried that does not read is named in a notice the device passes on at start, so the person is told it was dropped.
/// Regression: The device composite throws away what the wallets area tells at start, so a backup in progress is gone with nothing said.
/// Owner: app
#[test]
fn a_kept_backup_that_does_not_read_is_named_at_the_device_start() {
    let view = TestView::device();
    let cx = view.ctx();
    let body = "version\t3\nflow\tgpg\t0\t0\t0\t\t\t1\nplan\tzz\t\t0\t0\tp\n";
    let mut bad = Carried::from_carry(
        faraday_port::storage::Carry {
            inbox: Vec::new(),
            outbox: Vec::new(),
            kept: vec![(
                faraday_text::Text::of("backup_flow.kept"),
                faraday_port::bytes::Bytes::new(body.as_bytes().to_vec()),
            )],
        },
        false,
    );
    let (_, fx) = Device::start(&mut bad, &cx);
    assert_eq!(seen(fx).notes.len(), 1);
    let (_, fx) = Device::start(&mut Carried::empty(), &cx);
    assert!(seen(fx).notes.is_empty());
}
