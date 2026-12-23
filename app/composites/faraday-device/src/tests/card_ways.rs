//! The ways over from the read card of a scanner opened for one kind: each lands in the flow that
//! takes it, with the code (`docs/SCANNING.md` §5.3), and a camera that answers late.

use faraday_app_test::{TestView, seen};
use faraday_kernel::feature::{SetupAnswer, SetupInto};
use faraday_kernel::session::FileKind;
use faraday_kernel::{Carried, Ctx, Feature, Top};
use faraday_port::bytes::Bytes;
use faraday_port::{AskId, Order};
use faraday_scan::{Press, Way};

use super::{camera_on, settle};
use crate::{Area, Ask, CameraChild, Device, Msg, Out, Page, State};

const SETUP: &str = "otpauth://totp/Mail:me?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=Mail";
const AEZEED: &str = "ability liquid travel stem barely drastic pact cupboard apple thrive morning oak feature tissue couch old math inform success suggest drink motion know royal";
/// BOLT 11's own example, a donation of any amount.
const INVOICE: &str = "lnbc1pvjluezsp5zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zyg3zygspp5qqqsyqcyq5rqwzqfqqqsyqcyq5rqwzqfqqqsyqcyq5rqwzqfqypqdpl2pkx2ctnv5sxxmmwwd5kgetjypeh2ursdae8g6twvus8g6rfwvs8qun0dfjkxaq9qrsgq357wnc5r2ueh7ck6q93dj32dlqnls087fxdwk8qakdyafkq3yap9us6v52vjjsrvywa6rt52cm9r9zqt8r2t7mlcwspyetp5h2tztugp9lfyql";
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
    pressed(state, way, cx).0
}

/// The same, with how many notes were said.
fn pressed(state: &mut State, way: &Way, cx: &Ctx<'_>) -> (Vec<Out>, usize) {
    let at = state
        .scan
        .read()
        .card()
        .and_then(|card| card.ways().iter().position(|w| w == way))
        .expect("the card offers the way");
    // Each message in the order it was queued, as the runtime takes them: a way may send two.
    sent(state, Msg::Scan(Press::Go(at).into()), cx)
}

/// What `msg`, and each message it queues in turn, sends up, and how many notes were said.
fn sent(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> (Vec<Out>, usize) {
    let mut waiting = std::collections::VecDeque::from([msg]);
    let (mut outs, mut notes) = (Vec::new(), 0);
    while let Some(msg) = waiting.pop_front() {
        let fx = seen(Device::update(state, msg, cx));
        outs.extend(fx.outs);
        notes += fx.notes.len() + fx.refused.len();
        waiting.extend(fx.thens);
    }
    (outs, notes)
}

/// A flow that does not take a read card's code as it stands, and what makes it take it.
struct Unready {
    code: &'static str,
    way: Way,
    /// Leaves the flow holding what a person typed.
    typed: fn() -> Msg,
    /// Clears it.
    cleared: fn() -> Msg,
}

/// Invariant: A way over whose flow cannot take the code leaves the card up with the code, says why and opens nothing; what the person typed there stays; and once it is cleared the same press hands the code over and the scan ends.
/// Regression: The card went first: an aezeed, a seed, an invoice or a message was lost where the flow held something else, or took the place of what a person had typed.
/// Owner: app
#[test]
fn a_way_whose_flow_cannot_take_the_code_leaves_the_card() {
    use faraday_keys_area::Msg as K;
    let rows = [
        Unready {
            code: faraday_app_test::test_seeds()[0].words,
            way: Way::Key,
            typed: || {
                Msg::Keys(K::AddKey(faraday_add_key::Msg::Key(
                    faraday_port::event::Key::Char('a'),
                )))
            },
            cleared: || {
                Msg::Keys(K::AddKey(faraday_add_key::Msg::Begin(
                    faraday_add_key::Begin::add_a_key(),
                )))
            },
        },
        Unready {
            code: AEZEED,
            way: Way::Lightning,
            typed: || lightning_words("ability liquid"),
            cleared: || lightning_words(""),
        },
        Unready {
            code: INVOICE,
            way: Way::Invoice,
            typed: || invoice_typed("lnbc1"),
            cleared: || invoice_typed(""),
        },
        Unready {
            code: "a plain message",
            way: Way::SignMessage,
            typed: || message("another"),
            cleared: || message(""),
        },
    ];
    let view = TestView::device()
        .with_selftest_passed()
        .with_key(faraday_app_test::test_seeds()[0])
        .with_loaded_wallet(faraday_testkit::kits()[1].clone());
    let cx = view.ctx();
    for row in rows {
        let what = &row.way;
        let mut state = read_for(
            Area::Signing,
            faraday_kernel::ScanFor::Psbt,
            row.code.as_bytes(),
            &cx,
        );
        let _ = sent(&mut state, (row.typed)(), &cx);
        let (outs, notes) = pressed(&mut state, what, &cx);
        assert!(outs.is_empty(), "{what:?} opens nothing");
        assert_eq!(notes, 1, "{what:?} says why");
        assert!(
            state.scan.read().card().is_some(),
            "{what:?}: the card stands"
        );
        let _ = sent(&mut state, (row.cleared)(), &cx);
        let outs = go(&mut state, what, &cx);
        assert!(
            outs.iter().any(|o| matches!(o, Out::Open(_))),
            "{what:?} is taken now"
        );
        assert!(!state.scan.open(), "{what:?} ends the scan");
    }
}

fn lightning_words(words: &str) -> Msg {
    use faraday_lightning::{LightningOwn, Msg as L};
    let fill = faraday_text_field::Msg::Fill(faraday_text::secret::SecretText::of(words));
    Msg::Tools(faraday_tools_area::Msg::Lightning(L::Lightning(
        faraday_kernel::FlowMsg::Own(LightningOwn::Words(fill)),
    )))
}

fn invoice_typed(text: &str) -> Msg {
    use faraday_lightning::{InvoiceOwn, Msg as L};
    let fill = faraday_text_field::Msg::Fill(faraday_text::secret::SecretText::of(text));
    Msg::Tools(faraday_tools_area::Msg::Lightning(L::Invoice(
        faraday_kernel::FlowMsg::Own(InvoiceOwn::Field(fill)),
    )))
}

fn message(text: &str) -> Msg {
    let text = faraday_text::secret::SecretText::of(text);
    Msg::Signing(faraday_signing_area::Msg::sign_message_text(text))
}

/// Invariant: A private key the Sweep sheet refuses (one of another network, or one while another waits there) stays on the card, and the sheet is as it was; so does a seed while Add a key is adding a key, and an aezeed with a stick in.
/// Regression: The card went, and the key or the words with it.
/// Owner: app
#[test]
fn a_secret_its_flow_refuses_stays_on_the_card() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let test_net = "cMahea7zqjxrtgAbB7LSGbcQUr1uX1ojuat9jZodMN87JcbXMTcA";
    let scan = faraday_kernel::ScanFor::Psbt;
    let mut state = read_for(Area::Signing, scan, test_net.as_bytes(), &cx);
    let (_, notes) = pressed(&mut state, &Way::Sweep, &cx);
    assert_eq!(notes, 1);
    assert!(state.scan.read().card().is_some() && !state.wallets.sweep_open());
    // A key waits on the Sweep sheet already: it is not replaced, and once it is done with the
    // other is taken.
    let other = "KyZpNDKnfs94vbrwhJneDi77V6jF64PWPF8x5cdJb8ifgg2DUc9d";
    let mut state = read_for(Area::Signing, scan, other.as_bytes(), &cx);
    let first = b"KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn".to_vec();
    let first = faraday_wallets_area::Msg::sweep_card(Bytes::new(first));
    let _ = sent(&mut state, Msg::Wallets(first), &cx);
    assert!(state.wallets.sweep_open());
    let (_, notes) = pressed(&mut state, &Way::Sweep, &cx);
    assert_eq!(notes, 1);
    assert!(state.scan.read().card().is_some());
    let done = Msg::Wallets(faraday_wallets_area::Msg::sweep_close());
    let _ = sent(&mut state, done, &cx);
    let _ = go(&mut state, &Way::Sweep, &cx);
    assert!(!state.scan.open() && state.wallets.sweep_open());
    // A key is being added: the seed waits on the card.
    let words = faraday_app_test::test_seeds()[0].words;
    let mut state = read_for(Area::Signing, scan, words.as_bytes(), &cx);
    let typed = faraday_add_key::Msg::Typed {
        words: faraday_text::secret::SecretText::of(faraday_app_test::test_seeds()[1].words),
        passphrase: faraday_text::secret::SecretText::new(),
    };
    let _ = sent(
        &mut state,
        Msg::Keys(faraday_keys_area::Msg::AddKey(typed)),
        &cx,
    );
    let (_, notes) = pressed(&mut state, &Way::Key, &cx);
    assert_eq!(notes, 1);
    assert!(state.scan.read().card().is_some());
    let mut state = read_for(Area::Signing, scan, AEZEED.as_bytes(), &cx);
    let stick = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let (outs, notes) = pressed(&mut state, &Way::Lightning, &stick.ctx());
    assert!(outs.is_empty() && notes == 1);
    assert!(state.scan.read().card().is_some());
    assert!(!state.tools.lightning().words_typed());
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

/// Invariant: Add this key, on the card of a seed read by a scanner for something else, opens Add a key with the seed's sheet over it, holding the seed, whatever form Add a key was left on.
/// Regression: The card's way closed the sheet and loaded nothing (main 87ac43fd0), or the seed went in as one part of a Seed XOR.
/// Owner: app
#[test]
fn add_this_key_on_a_seed_read_elsewhere_opens_its_sheet() {
    let words = faraday_app_test::test_seeds()[0];
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let scan = faraday_kernel::ScanFor::Psbt;
    let mut state = read_for(Area::Signing, scan, words.words.as_bytes(), &cx);
    // Add a key was left on Seed XOR, with nothing in it: the seed is no part of one.
    let xor = faraday_add_key::Msg::Form(faraday_forms::Form::Xor.code());
    let _ = sent(
        &mut state,
        Msg::Keys(faraday_keys_area::Msg::AddKey(xor)),
        &cx,
    );
    let outs = go(&mut state, &Way::Key, &cx);
    let entry = Page::Keys(faraday_keys_area::Page::Entry);
    assert!(
        outs.iter()
            .any(|o| matches!(o, Out::Open(p) if *p == entry))
    );
    // The card is gone, so what is held is the sheet's: Add a key itself holds nothing of it.
    assert!(!state.scan.open());
    assert!(faraday_kernel::AtLock::holds(&state).typed);
    assert!(!state.keys.add_key().holds_any());
}

/// Invariant: A setup code read by a scanner for a key goes up to the vault owner with the vault file the button named, the code whole, and the card stands until the owner says it took it; refused, it is offered again.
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
    for answer in [SetupAnswer::Refused, SetupAnswer::Taken] {
        let outs = go(&mut state, &way, &cx);
        let ticket = outs.iter().find_map(|o| match o {
            Out::Top(Top::SetupCode(t, code, SetupInto::Locked(f, _)))
                if *f == file && code.as_str() == SETUP =>
            {
                Some(*t)
            }
            _ => None,
        });
        assert!(state.scan.read().card().is_some(), "nobody has it yet");
        let ticket = ticket.expect("the code goes up");
        let _ = sent(&mut state, Msg::SetupAnswered(ticket, answer), &cx);
        assert_eq!(state.scan.open(), answer == SetupAnswer::Refused);
    }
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

/// Invariant: A camera that comes on for Add randomness after the person left its Camera is turned off, and never while the scan reads by it.
/// Regression: Camera in Add randomness, another source, then a page's Scan: the first ask's late answer turned off the camera the scan was reading.
/// Owner: app
#[test]
fn a_late_camera_of_randomness_leaves_the_scans_running() {
    use faraday_kernel::session::OwnSource;
    use faraday_randomness::{Msg as R, Press as P};
    let camera = faraday_port::camera::CameraInfo {
        id: faraday_port::camera::CameraId(faraday_text::Text::of("camera")),
        name: faraday_text::Text::of("Camera"),
    };
    let view = TestView::device()
        .with_selftest_passed()
        .with_cameras(vec![camera]);
    let cx = view.ctx();
    let randomness = |m| Msg::Keys(faraday_keys_area::Msg::Randomness(m));
    let off = |scanning: bool| {
        let mut state = Device::start(&mut Carried::empty(), &cx).0;
        for source in [OwnSource::Camera, OwnSource::Dice] {
            let _ = sent(&mut state, randomness(P::Source(source).into()), &cx);
        }
        if scanning {
            let ask = Ask::Scan(faraday_kernel::ScanFor::AddKey);
            let _ = sent(&mut state, Msg::AreaAsked(Area::Keys, ask), &cx);
        }
        let started = faraday_port::camera::Started { stream: STREAM };
        let late = randomness(R::Camera(faraday_app_test::nth_ticket(1), Ok(started)));
        let mut waiting = vec![late];
        let mut orders = Vec::new();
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
