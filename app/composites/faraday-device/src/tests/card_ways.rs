//! The ways over from the read card of a scanner opened for one kind: each lands in the flow that
//! takes it, with the code (`docs/SCANNING.md` §5.3), and a camera that answers late.

use faraday_app_test::{TestView, seen};
use faraday_kernel::feature::SetupInto;
use faraday_kernel::session::FileKind;
use faraday_kernel::{Carried, Ctx, Feature, Top};
use faraday_port::bytes::Bytes;
use faraday_port::{AskId, Order};
use faraday_scan::{Press, Way};

use super::{camera_on, settle};
use crate::{Area, Ask, CameraChild, Device, Msg, Out, Page, State};

const SETUP: &str = "otpauth://totp/Mail:me?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=Mail";
const STREAM: AskId = AskId {
    generation: 1,
    n: 1,
};

/// Add a key's Scan, `code` read by the camera and standing on the card.
fn carded(code: &[u8], cx: &Ctx<'_>) -> State {
    read_for(Area::Keys, faraday_kernel::ScanFor::AddKey, code, cx)
}

/// A scan `who` asked for, `code` read by the camera.
fn read_for(who: Area, scan: faraday_kernel::ScanFor, code: &[u8], cx: &Ctx<'_>) -> State {
    let mut state = Device::start(&mut Carried::empty(), cx).0;
    let _ = settle(&mut state, Msg::AreaAsked(who, Ask::Scan(scan)), cx);
    let _ = settle(&mut state, camera_on(1, STREAM), cx);
    let fact = faraday_port::event::CameraFact::Code {
        stream: STREAM,
        bytes: Bytes::new(code.to_vec()),
    };
    let _ = settle(&mut state, Msg::CameraFact(fact), cx);
    state
}

/// Presses the card's way `way`.
fn go(state: &mut State, way: &Way, cx: &Ctx<'_>) -> Vec<Out> {
    let at = state
        .scan
        .read()
        .card()
        .and_then(|card| card.ways().iter().position(|w| w == way))
        .expect("the card offers the way");
    // Each message in the order it was queued, as the runtime takes them: a way may send two.
    let mut waiting = std::collections::VecDeque::from([Msg::Scan(Press::Go(at).into())]);
    let mut outs = Vec::new();
    while let Some(msg) = waiting.pop_front() {
        let fx = seen(Device::update(state, msg, cx));
        outs.extend(fx.outs);
        waiting.extend(fx.thens);
    }
    outs
}

/// Invariant: Sign, on the card of a PSBT read by Add a key's Scan, files the PSBT as it was read, and Spend opens on that very file.
/// Regression: The sheet closed, nothing opened and the PSBT was lost.
/// Owner: app
#[test]
fn sign_on_a_psbt_read_elsewhere_opens_spend_on_it() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("scanned.psbt", FileKind::Psbt);
    let cx = view.ctx();
    let psbt = super::sweep_scan::binary_psbt();
    let mut state = carded(&psbt, &cx);
    // The press queues the filing: its change is the PSBT's own bytes.
    let at = Msg::Scan(Press::Go(0).into());
    let mut waiting = vec![at];
    let mut changes = Vec::new();
    while let Some(msg) = waiting.pop() {
        let fx = seen(Device::update(&mut state, msg, &cx));
        waiting.extend(fx.thens);
        changes.extend(fx.changes);
    }
    let (change, reply) = faraday_app_test::changed(changes.remove(0));
    let faraday_kernel::AnyChange::Session(faraday_kernel::session::Change::PutInbox(put)) = change
    else {
        panic!("the PSBT is filed");
    };
    assert_eq!(put.bytes.expose(), &psbt);
    let file = cx.view.session.inbox()[0].id;
    let arrived = faraday_kernel::session::Arrived {
        file,
        name: put.name,
        how: faraday_kernel::session::Arrival::Listed,
    };
    let done = faraday_kernel::session::Done::PutInbox(Ok(arrived));
    let filed = reply(faraday_kernel::Done::Session(done)).0;
    let outs = settle(&mut state, filed, &cx);
    let spend = Page::Signing(faraday_signing_area::Page::Spend);
    assert!(
        outs.iter()
            .any(|o| matches!(o, Out::Open(p) if *p == spend))
    );
    assert!(!state.scan.open());
}

/// Invariant: Add this key, on the card of a seed read by a scanner for something else, opens Add a key with the seed's sheet over it, holding the seed.
/// Regression: The card's way closed the sheet and loaded nothing (main 87ac43fd0).
/// Owner: app
#[test]
fn add_this_key_on_a_seed_read_elsewhere_opens_its_sheet() {
    let words = faraday_app_test::test_seeds()[0];
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let scan = faraday_kernel::ScanFor::Psbt;
    let mut state = read_for(Area::Signing, scan, words.words.as_bytes(), &cx);
    let outs = go(&mut state, &Way::Key, &cx);
    let entry = Page::Keys(faraday_keys_area::Page::Entry);
    assert!(
        outs.iter()
            .any(|o| matches!(o, Out::Open(p) if *p == entry))
    );
    // The card is gone, so what is held is the sheet's.
    assert!(!state.scan.open());
    assert!(faraday_kernel::AtLock::holds(&state).typed);
}

/// Invariant: A setup code read by a scanner for a key goes up to the vault owner with the vault file the button named, the code whole.
/// Regression: The sheet closed and the code was lost, or it went to another vault.
/// Owner: app
#[test]
fn unlock_takes_a_setup_code_to_the_vault_it_names() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("Home.kdbx", FileKind::Vault);
    let cx = view.ctx();
    let file = cx.view.session.inbox()[0].id;
    let mut state = carded(SETUP.as_bytes(), &cx);
    let way = Way::Unlock(file, faraday_text::Text::of("Home"));
    let outs = go(&mut state, &way, &cx);
    assert!(outs.iter().any(|o| matches!(
        o,
        Out::Top(Top::SetupCode(code, SetupInto::Locked(f, _)))
            if *f == file && code.as_str() == SETUP
    )));
}

/// Invariant: A camera that comes on for a scan ended since is turned off, and never while another holder has the camera: that would end the holder's picture.
/// Regression: Scan, Camera in Add randomness, Cancel, and then the scan's late answer turned off the camera randomness was reading.
/// Owner: app
#[test]
fn a_late_camera_is_turned_off_only_where_nobody_holds_one() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let off = |taken: bool| {
        let mut state = Device::start(&mut Carried::empty(), &cx).0;
        let ask = Ask::Scan(faraday_kernel::ScanFor::AddKey);
        let _ = settle(&mut state, Msg::AreaAsked(Area::Keys, ask), &cx);
        if taken {
            let _ = settle(&mut state, Msg::Camera(CameraChild::Keys, true), &cx);
        }
        let _ = settle(&mut state, Msg::Scan(Press::Cancel.into()), &cx);
        let mut orders = Vec::new();
        let mut waiting = vec![camera_on(1, STREAM)];
        while let Some(msg) = waiting.pop() {
            let fx = seen(Device::update(&mut state, msg, &cx));
            orders.extend(fx.orders);
            waiting.extend(fx.thens);
        }
        orders.iter().any(|o| matches!(o, Order::CameraOff))
    };
    assert!(off(false));
    assert!(!off(true));
}
