//! The scan feature: what a code read in the scan's stream does, and what a late or foreign one
//! does not.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{AtLock, Carried, Feature, ScanFor, route};
use faraday_port::AskId;
use faraday_port::bytes::Bytes;
use faraday_text::secret::SecretText;

use faraday_present::Present;

use crate::{Beside, Model, Msg, Out, Press, Scan, State};

/// BIP 93's test vector 2, a codex32 share.
const CODEX32_SHARE: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
const WIF: &str = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";
const XPUB: &str = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";
const HEX_LINE: &str = "abababababababababababababababababababababababababababababababab";
const OTPAUTH: &str = "otpauth://totp/Mail:me?secret=JBSWY3DPEHPK3PXP&issuer=Mail";

const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                     abandon abandon about";

fn stream(n: u32) -> AskId {
    AskId { generation: 1, n }
}

fn code(text: &str) -> Bytes {
    Bytes::new(text.as_bytes().to_vec())
}

fn started(view: &TestView) -> State {
    let cx = view.ctx();
    let mut carried = Carried::empty();
    <Scan as Feature>::start(&mut carried, &cx).0
}

/// Sends `msg`, and answers a card asked for as a parent that knows nothing around the code does.
fn send(state: &mut State, view: &TestView, msg: Msg) -> Vec<Out> {
    send_beside(state, view, msg, Beside::default())
}

fn send_beside(state: &mut State, view: &TestView, msg: Msg, beside: Beside) -> Vec<Out> {
    let mut outs = seen(route::<Scan>(state, msg, &view.ctx())).outs;
    if let Some(at) = outs.iter().position(|o| matches!(o, Out::Card(..)))
        && let Out::Card(ticket, whole) = outs.remove(at)
    {
        let card = Msg::Card(ticket, whole, beside);
        outs.extend(seen(route::<Scan>(state, card, &view.ctx())).outs);
    }
    outs
}

/// Sends an ask that brings the camera on (a scan, Scan again), and the camera's answer to it.
pub(crate) fn begun(state: &mut State, view: &TestView, ask: Msg, stream: AskId) -> Vec<Out> {
    let mut fx = seen(route::<Scan>(state, ask, &view.ctx()));
    let answer = camera_answers(&mut fx, Ok(stream));
    let mut outs = fx.outs;
    outs.extend(send(state, view, answer));
    outs
}

fn read_text(outs: &[Out]) -> Option<&str> {
    outs.iter().find_map(|o| match o {
        Out::Read(_, t) => Some(t.as_str()),
        Out::Camera(_)
        | Out::Code(..)
        | Out::Way(..)
        | Out::TypeWords
        | Out::OwnCode
        | Out::Closed
        | Out::Received(_)
        | Out::Card(..)
        | Out::Late
        | Out::Hide => None,
    })
}

/// Invariant: A code of the stream the scan reads is taken: a seed read for a key scan goes to the asker as text and the camera goes off; a code of any other stream, one that comes before the camera named its stream and one after the scan has ended is dropped and says nothing.
/// Regression: A late code of an earlier stream answers a scan that has since been asked again, or a code after the scan ended reaches the asker.
/// Owner: app
#[test]
fn a_code_is_taken_only_from_the_stream_the_scan_reads() {
    let view = TestView::device().with_selftest_passed();
    let mut s = started(&view);
    let mut fx = seen(route::<Scan>(&mut s, Msg::Ask(ScanFor::Key), &view.ctx()));
    assert!(matches!(fx.outs.as_slice(), [Out::Camera(true)]));
    // The camera has not named its stream yet.
    assert!(
        send(
            &mut s,
            &view,
            Msg::Code {
                stream: stream(1),
                code: code(WORDS)
            }
        )
        .is_empty()
    );
    let answer = camera_answers(&mut fx, Ok(stream(2)));
    let _ = send(&mut s, &view, answer);
    // Another stream's code is dropped.
    assert!(
        send(
            &mut s,
            &view,
            Msg::Code {
                stream: stream(1),
                code: code(WORDS)
            }
        )
        .is_empty()
    );
    let outs = send(
        &mut s,
        &view,
        Msg::Code {
            stream: stream(2),
            code: code(WORDS),
        },
    );
    assert_eq!(read_text(&outs), Some(WORDS));
    assert!(outs.iter().any(|o| matches!(o, Out::Camera(false))));
    // The scan is over: the same stream's next code is late.
    assert!(
        send(
            &mut s,
            &view,
            Msg::Code {
                stream: stream(2),
                code: code(WORDS)
            }
        )
        .is_empty()
    );
}

/// Invariant: A scan asked again after an earlier one starts from nothing: the earlier scan's stream is forgotten, so its code is dropped.
/// Regression: A code of the first scan's stream is taken by the scan asked for next.
/// Owner: app
#[test]
fn a_scan_asked_again_forgets_the_stream_of_the_one_before() {
    let view = TestView::device().with_selftest_passed();
    let mut s = started(&view);
    let _ = begun(&mut s, &view, Msg::Ask(ScanFor::Key), stream(1));
    let _ = send(&mut s, &view, Msg::Ask(ScanFor::Key));
    assert!(
        send(
            &mut s,
            &view,
            Msg::Code {
                stream: stream(1),
                code: code(WORDS)
            }
        )
        .is_empty()
    );
}

/// Invariant: A code the scan names a secret and does not take (a seed read for a file) leaves the camera on and sends nothing up; a code the ask does not take is shown as a card with the camera off, and a lock drops the card with the code on it.
/// Regression: A seed read for a file reaches the asker, or a card with a seed on it survives a lock.
/// Owner: app
#[test]
fn a_code_the_ask_does_not_take_is_refused_or_carded_and_a_lock_drops_it() {
    let view = TestView::device().with_selftest_passed();
    let mut s = started(&view);
    let _ = begun(&mut s, &view, Msg::Ask(ScanFor::File), stream(1));
    let outs = send(
        &mut s,
        &view,
        Msg::Code {
            stream: stream(1),
            code: code(WORDS),
        },
    );
    assert!(outs.is_empty());
    assert!(s.read().note().is_some());
    // A PSBT scan reading a plain note: not taken, so the card stands in the picture's place.
    let _ = begun(&mut s, &view, Msg::Ask(ScanFor::Psbt), stream(2));
    let outs = send(
        &mut s,
        &view,
        Msg::Code {
            stream: stream(2),
            code: code("a note, not a PSBT"),
        },
    );
    assert!(matches!(outs.as_slice(), [Out::Camera(false)]));
    assert!(s.read().card().is_some());
    assert!(s.holds().typed);
    s.at_lock();
    assert!(s.read().card().is_none());
    assert!(!s.open());
}

const PSBT_V2: &str = "70736274ff01020402000000010401010105010201fb040200000000010e200b0ad921419c1c8719735d72dc739f9ea9e0638d1fe4c1eef0f9944084815fc8010f0400000000000103080008af2f000000000104160014c430f64c4756da310dbd1a085572ef299926272c000103088bbdeb0b0000000001041600144dd193ac964a56ac1b9e1cca8454fe2f474f851300";

fn unhex(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .filter_map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect()
}

/// A cosigner's native SegWit multisig account key, with its origin.
const ACCOUNT_KEY: &str = "[0f056943/48h/0h/0h/2h]xpub6EfEGa5isJbQFSswM5Uptw5BSq2Td1ZDJr3QUNUcMySpC7itZ3ccypVHtLPnvMzKQ2qxrAgH49vhVxRcaQLFbixAVRR8RACrYTp88Uv9h8Z";

/// A scan for `ask` that read `text` and stands on the card.
fn carded(view: &TestView, ask: ScanFor, text: &str) -> State {
    let mut s = started(view);
    let _ = begun(&mut s, view, Msg::Ask(ask), stream(1));
    let outs = send(
        &mut s,
        view,
        Msg::Code {
            stream: stream(1),
            code: code(text),
        },
    );
    assert!(matches!(outs.as_slice(), [Out::Camera(false)]));
    s
}

/// Invariant: The read card a parent shows for a waiting key slot's scan goes on, by Scan again, as that slot's scan: the account key read next goes up.
/// Regression: Scan again went on as plain Home's Scan, which refuses an account key, so the slot stayed empty.
/// Owner: app
#[test]
fn scan_again_on_a_card_a_parent_showed_takes_what_its_ask_takes() {
    let view = TestView::device().with_selftest_passed();
    let mut s = started(&view);
    let held = Msg::Held(
        ScanFor::HomeForSlot,
        faraday_scan_part::Kind::Text,
        code("a note"),
        Beside::default(),
    );
    let _ = send(&mut s, &view, held);
    assert!(s.read().card().is_some());
    let _ = begun(&mut s, &view, Msg::Press(Press::Again), stream(1));
    let outs = send(
        &mut s,
        &view,
        Msg::Code {
            stream: stream(1),
            code: code(ACCOUNT_KEY),
        },
    );
    assert!(
        matches!(
            outs.as_slice(),
            [
                Out::Camera(false),
                Out::Read(faraday_scan_part::Kind::AccountKey, _)
            ]
        ),
        "{}",
        outs.len()
    );
}

/// Invariant: A whole code the ask takes that is no UTF-8, a PSBT in its binary form, goes up as its bytes and what it is, and the camera goes off; it is not shown as a card.
/// Regression: A raw binary PSBT or Krux code is shown as a card, or dropped, because only text goes up.
/// Owner: app
#[test]
fn a_whole_code_that_is_no_utf_8_goes_up_as_its_bytes() {
    let view = TestView::device().with_selftest_passed();
    let mut s = started(&view);
    let _ = begun(&mut s, &view, Msg::Ask(ScanFor::Psbt), stream(1));
    let raw = unhex(PSBT_V2);
    assert!(core::str::from_utf8(&raw).is_err());
    let outs = send(
        &mut s,
        &view,
        Msg::Code {
            stream: stream(1),
            code: Bytes::new(raw.clone()),
        },
    );
    let [Out::Camera(false), Out::Code(kind, bytes)] = outs.as_slice() else {
        panic!("not the camera off and the code: {}", outs.len());
    };
    assert_eq!(*kind, faraday_scan_part::Kind::Psbt);
    assert_eq!(bytes.expose(), &raw);
    assert!(!s.open());
}

/// The ticket the way over went up with.
fn way(outs: Vec<Out>) -> faraday_kernel::Ticket {
    match outs.as_slice() {
        [Out::Way(ticket, _)] => *ticket,
        other => panic!("not a way alone: {}", other.len()),
    }
}

/// Invariant: A way over pressed on the read card goes up with the code once, and the card stands with it until the flow says it took it: then the scan ends and nothing of the code stays in its state, and where the flow refuses it the same press asks again; an answer to a scan begun since ends nothing; Scan again turns the camera on afresh and forgets the stream; Cancel ends the scan with the camera off and tells the asker the scan closed; while a stick is in, Scan again is refused and says why.
/// Regression: The card went before anybody had the code, so a flow that could not take it lost it; a press on the card does nothing, the code stays held after a way, Scan again keeps the first scan's stream, or Cancel leaves the asker's sheet waiting for a code.
/// Owner: app
#[test]
fn the_cards_presses_take_a_way_scan_again_or_end_the_scan() {
    let view = TestView::device().with_selftest_passed();
    // A way over.
    let mut s = carded(&view, ScanFor::Psbt, "a note, not a PSBT");
    let ticket = way(send(&mut s, &view, Msg::Press(Press::Go(0))));
    assert!(s.read().card().is_some(), "nobody has the code yet");
    let twice = send(&mut s, &view, Msg::Press(Press::Go(0)));
    assert!(twice.is_empty(), "asked once");
    let _ = send(&mut s, &view, Msg::WayRefused(ticket));
    assert!(s.read().card().is_some());
    let again = way(send(&mut s, &view, Msg::Press(Press::Go(0))));
    let _ = send(&mut s, &view, Msg::WayTaken(ticket));
    assert!(
        s.read().card().is_some(),
        "the refused ask's answer is late"
    );
    let _ = send(&mut s, &view, Msg::WayTaken(again));
    assert!(!s.open());
    assert!(s.read().card().is_none());
    // A share read for a PSBT scan is a secret: after its way nothing of it is held.
    let mut s = carded(&view, ScanFor::Psbt, CODEX32_SHARE);
    assert!(s.holds().typed);
    let ticket = way(send(&mut s, &view, Msg::Press(Press::Go(0))));
    assert!(s.holds().typed, "the card still has it");
    let _ = send(&mut s, &view, Msg::WayTaken(ticket));
    assert!(!s.holds().typed);
    // Scan again.
    let mut s = carded(&view, ScanFor::Psbt, "a note, not a PSBT");
    let outs = send(&mut s, &view, Msg::Press(Press::Again));
    assert!(matches!(outs.as_slice(), [Out::Camera(true)]));
    assert!(s.open() && s.read().card().is_none());
    assert!(
        send(
            &mut s,
            &view,
            Msg::Code {
                stream: stream(1),
                code: code("a note, not a PSBT")
            }
        )
        .is_empty()
    );
    // Cancel.
    let mut s = carded(&view, ScanFor::Psbt, "a note, not a PSBT");
    // The read turned the camera off already: Cancel only closes.
    let outs = send(&mut s, &view, Msg::Press(Press::Cancel));
    assert!(matches!(outs.as_slice(), [Out::Closed]));
    assert!(!s.open() && s.read().card().is_none());
    // A stick in the way of Scan again.
    let stuck = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let s = carded(&view, ScanFor::Psbt, "a note, not a PSBT");
    let cx = stuck.ctx();
    assert!(<Scan as Feature>::refuses(&s, &Msg::Press(Press::Again), &cx.view).is_some());
    assert!(<Scan as Feature>::refuses(&s, &Msg::Press(Press::Go(0)), &cx.view).is_none());
}

/// Invariant: Paste asks the clipboard and reads its answer as a code of the scan; the answer of an earlier Paste, and one that comes after the scan ended, is dropped.
/// Regression: A late clipboard answer is taken by a scan it was not asked for.
/// Owner: app
#[test]
fn paste_asks_the_clipboard_and_takes_only_its_own_answer() {
    let demo = TestView::demo().with_selftest_passed();
    let cx = demo.ctx();
    let ask = |state: &mut State, press: Press| seen(route::<Scan>(state, Msg::Press(press), &cx));
    // Each Paste asks again; an answer of the earlier ask is late while the scan is still open,
    // the answer of the later one is taken.
    let mut s = started(&demo);
    let _ = send(&mut s, &demo, Msg::Ask(ScanFor::Key));
    assert!(foot_presses(&s, &demo).contains(&Press::Paste));
    let mut first = ask(&mut s, Press::Paste);
    let mut second = ask(&mut s, Press::Paste);
    assert_eq!((first.asks.len(), second.asks.len()), (1, 1));
    let answered = |fx: &mut faraday_app_test::Seen<Msg, Out>| {
        faraday_app_test::answer(
            fx.asks.remove(0),
            faraday_port::Answer::Clipboard(Ok(SecretText::of(WORDS))),
        )
    };
    let early = answered(&mut first);
    let later = answered(&mut second);
    assert!(send(&mut s, &demo, early).is_empty());
    assert!(s.open());
    let outs = send(&mut s, &demo, later);
    assert_eq!(read_text(&outs), Some(WORDS));
    // An answer that comes after the scan was cancelled is dropped.
    let _ = send(&mut s, &demo, Msg::Ask(ScanFor::Key));
    let mut third = ask(&mut s, Press::Paste);
    let late = answered(&mut third);
    let _ = send(&mut s, &demo, Msg::Press(Press::Cancel));
    assert!(send(&mut s, &demo, late).is_empty());
}

fn long_text() -> faraday_text::Text {
    faraday_text::Text::of(&"wsh(sortedmulti(2,[73c5da0a/48h/0h/0h/2h]xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8)) ".repeat(20))
}

fn shown(title: &str, text: faraday_text::Text, secret: bool) -> crate::QrShow {
    crate::QrShow {
        title: crate::Title::Made(faraday_text::Text::of(title)),
        source: faraday_qr::send::Source::Text(text),
        secret,
        caution: None,
        whole: None,
        one_code: false,
        parts: false,
        picture: None,
        wallet: None,
    }
}

/// Invariant: A long text is shown as codes in turn, each up for the pace the settings keep; choosing the pace puts the frames on that pace and asks the settings to keep it; a larger part size makes fewer frames; numbered parts are offered for text and a secret's view offers no format.
/// Regression: The animation stays on its first code, a pace chosen is lost, or a secret's view offers a format that shows it in the clear.
/// Owner: app
#[test]
fn a_long_text_is_shown_in_turn_at_the_pace_chosen() {
    let view = TestView::device().with_selftest_passed().with_now(10_000);
    let mut s = started(&view);
    let cx = view.ctx();
    let _ = route::<Scan>(
        &mut s,
        Msg::Shown(shown("Descriptor", long_text(), false)),
        &cx,
    );
    let q = s.qr().expect("the view is on show");
    let n = q.count();
    assert!(n > 1);
    // The settings' pace is 500 ms: the second code is up from 500 ms on.
    assert_eq!(q.frame_at(10_000), 0);
    assert_eq!(q.frame_at(10_499), 0);
    assert_eq!(q.frame_at(10_500), 1);
    assert_eq!(q.formats().len(), 3);
    // The 5 a second pace is 200 ms a frame, and the settings are asked to keep it.
    let fx = seen(route::<Scan>(&mut s, Msg::Press(Press::QrSpeed(2)), &cx));
    assert_eq!(fx.changes.len(), 1);
    assert_eq!(s.qr().map(|q| q.frame_at(10_200)), Some(1));
    // A larger part size makes fewer frames.
    let _ = send(&mut s, &view, Msg::Press(Press::QrPart(2)));
    assert!(s.qr().is_some_and(|q| q.count() < n));
    // A secret's view offers no format.
    let _ = route::<Scan>(&mut s, Msg::Shown(shown("Key", long_text(), true)), &cx);
    assert!(s.qr().is_some_and(|q| q.formats().is_empty()));
}

/// Invariant: A secret's code goes off the screen with the idle warning and with a lock; a public one stays through the warning and goes with a lock; Done puts it away.
/// Regression: A secret's code stays on the screen after the idle warning hid secrets, or after a lock.
/// Owner: app
#[test]
fn a_secrets_code_goes_with_the_idle_warning_and_every_code_with_a_lock() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut s = started(&view);
    let _ = route::<Scan>(&mut s, Msg::Shown(shown("Key", long_text(), true)), &cx);
    s.hide();
    assert!(s.qr().is_none());
    let _ = route::<Scan>(&mut s, Msg::Shown(shown("Key", long_text(), false)), &cx);
    s.hide();
    assert!(s.qr().is_some());
    s.at_lock();
    assert!(s.qr().is_none());
    let _ = route::<Scan>(&mut s, Msg::Shown(shown("Key", long_text(), false)), &cx);
    let _ = send(&mut s, &view, Msg::Press(Press::QrDone));
    assert!(s.qr().is_none());
}

/// The line inside the scan's picture, or none while no scan is on show.
fn line_of(s: &State, view: &TestView) -> String {
    view.showing(|v, show| match <Scan as Present>::present(s, v, show) {
        Model::Scan(sheet) => sheet.state.as_str().to_owned(),
        Model::Closed | Model::Qr(_) => String::new(),
    })
}

/// The foot's presses of the scan on show, or none while no sheet is.
fn foot_presses(s: &State, view: &TestView) -> Vec<Press> {
    view.showing(|v, show| match <Scan as Present>::present(s, v, show) {
        Model::Scan(sheet) => sheet
            .foot
            .iter()
            .filter_map(|f| match &f.offered {
                faraday_organisms::Offered::Yes(p) => Some(p.clone()),
                _ => None,
            })
            .collect(),
        Model::Closed | Model::Qr(_) => Vec::new(),
    })
}

/// The presses of the aids the scanner hands the host strip.
fn aid_presses(s: &State, view: &TestView) -> Vec<Press> {
    view.showing(|v, show| {
        let model = <Scan as Present>::present(s, v, show);
        <Scan as faraday_present::Present>::aids(&model, v, show)
            .buttons()
            .iter()
            .filter_map(|a| match &a.offered {
                faraday_organisms::Offered::Yes(p) => Some(p.clone()),
                _ => None,
            })
            .collect()
    })
}

/// Invariant: Paste is drawn on a scan only where the shell has a clipboard and the scan is no copy check (which compares what the camera reads), vault entry's or GPG paperkey's.
/// Regression: Paste is drawn on the copy check's scan, or on a shell with no clipboard, where `main` drew none (main 6c935d371).
/// Owner: app
#[test]
fn paste_is_drawn_only_where_main_drew_it() {
    let demo = TestView::demo().with_selftest_passed();
    let mut s = started(&demo);
    let _ = send(&mut s, &demo, Msg::Ask(ScanFor::Any));
    assert!(foot_presses(&s, &demo).contains(&Press::Paste));
    for ask in [ScanFor::CheckCopy, ScanFor::Entries, ScanFor::Paperkey] {
        let mut s = started(&demo);
        let _ = send(&mut s, &demo, Msg::Ask(ask));
        assert!(!foot_presses(&s, &demo).contains(&Press::Paste), "{ask:?}");
    }
    let device = TestView::device().with_selftest_passed();
    let mut s = started(&device);
    let _ = send(&mut s, &device, Msg::Ask(ScanFor::Any));
    assert!(!foot_presses(&s, &device).contains(&Press::Paste));
}

/// Invariant: A scan of a seed draws Type the words instead and a scan for anything else draws none; pressing it ends the scan, puts the camera off and tells the asker.
/// Regression: A scan of a seed had no way to the typed words, so a person whose camera could not read the code had only Paste or Cancel.
/// Owner: app
#[test]
fn a_scan_of_a_seed_offers_typing_the_words_instead() {
    let view = TestView::device().with_selftest_passed();
    for (ask, drawn) in [
        (ScanFor::Key, true),
        (ScanFor::Psbt, false),
        (ScanFor::Wallet, false),
    ] {
        let mut s = started(&view);
        let _ = send(&mut s, &view, Msg::Ask(ask));
        assert_eq!(
            foot_presses(&s, &view).contains(&Press::WordsInstead),
            drawn,
            "{ask:?}"
        );
    }
    let mut s = started(&view);
    let _ = send(&mut s, &view, Msg::Ask(ScanFor::Key));
    let outs = send(&mut s, &view, Msg::Press(Press::WordsInstead));
    assert!(
        matches!(outs.as_slice(), [Out::Camera(false), Out::TypeWords]),
        "{}",
        outs.len()
    );
    assert!(foot_presses(&s, &view).is_empty(), "the scan is over");
}

/// Invariant: Check a signer's scanners hand the host strip Load sample PSBT and Load sample PSBT, signed elsewhere (never in their foot) only where the product gives Practice's sample pairs, and the press ends the scan with that side's sample as what it read (a base64 PSBT as text, a binary one as a PSBT's code); no other scan offers them (`docs/MODES.md` §5.3).
/// Regression: The device, which carries no samples, offered a sample button that did nothing, the Returned scanner handed over the Sent sample, or a binary sample (Practice's own pair) went nowhere.
/// Owner: app
#[test]
fn check_a_signers_scanners_offer_practices_sample_pairs() {
    static SIGNER: faraday_kernel::SignerSamples = faraday_kernel::SignerSamples {
        sent: b"psbt\xff\x01",
        returned: b"returned",
        elsewhere_sent: b"elsewhere-sent",
        elsewhere_returned: b"elsewhere-returned",
    };
    static SET: faraday_kernel::PracticeSamples = faraday_kernel::PracticeSamples {
        handouts: &[],
        public: &[],
        nodes: &[],
        signer: Some(&SIGNER),
        texts: &[],
    };
    let practice = TestView::demo().with_selftest_passed().with_samples(&SET);
    let device = TestView::device().with_selftest_passed();
    for (view, ask, drawn) in [
        (&practice, ScanFor::CheckSent, true),
        (&practice, ScanFor::CheckReturned, true),
        (&practice, ScanFor::Psbt, false),
        (&device, ScanFor::CheckSent, false),
    ] {
        let mut s = started(view);
        let _ = send(&mut s, view, Msg::Ask(ask));
        let aids = aid_presses(&s, view);
        let foot = foot_presses(&s, view);
        for elsewhere in [false, true] {
            assert_eq!(
                aids.contains(&Press::Sample(elsewhere)),
                drawn,
                "{ask:?} {elsewhere}"
            );
            assert!(
                !foot.contains(&Press::Sample(elsewhere)),
                "never drawn in the foot"
            );
        }
    }
    for (ask, elsewhere, want) in [
        (ScanFor::CheckSent, true, "elsewhere-sent"),
        (ScanFor::CheckReturned, true, "elsewhere-returned"),
        (ScanFor::CheckReturned, false, "returned"),
    ] {
        let mut s = started(&practice);
        let _ = send(&mut s, &practice, Msg::Ask(ask));
        let outs = send(&mut s, &practice, Msg::Press(Press::Sample(elsewhere)));
        assert_eq!(read_text(&outs), Some(want), "{ask:?} {elsewhere}");
        assert!(foot_presses(&s, &practice).is_empty(), "the scan is over");
    }
    let mut s = started(&practice);
    let _ = send(&mut s, &practice, Msg::Ask(ScanFor::CheckSent));
    let outs = send(&mut s, &practice, Msg::Press(Press::Sample(false)));
    assert!(
        outs.iter()
            .any(|o| matches!(o, Out::Code(faraday_scan_part::Kind::Psbt, b)
            if b.expose() == b"psbt\xff\x01")),
        "a binary sample goes up as a PSBT's code"
    );
    let mut s = started(&device);
    let _ = send(&mut s, &device, Msg::Ask(ScanFor::CheckSent));
    let outs = send(&mut s, &device, Msg::Press(Press::Sample(true)));
    assert!(read_text(&outs).is_none(), "no sample on the device");
}

/// Invariant: Scan my copy of a Krux code hands the host strip Load sample Krux code in Practice alone, and the press ends the scan and says so to the asker, which holds the code; no other scan of a copy offers it.
/// Regression: Practice had no way through Scan my copy without a code drawn on paper, or the device offered a sample.
/// Owner: app
#[test]
fn a_krux_codes_copy_scan_offers_the_code_made_in_practice() {
    static SET: faraday_kernel::PracticeSamples = faraday_kernel::PracticeSamples {
        handouts: &[],
        public: &[],
        nodes: &[],
        signer: None,
        texts: &[],
    };
    let practice = TestView::demo().with_selftest_passed().with_samples(&SET);
    let device = TestView::device().with_selftest_passed();
    for (view, ask, offered) in [
        (&practice, ScanFor::CheckKef, true),
        (&practice, ScanFor::CheckCopy, false),
        (&device, ScanFor::CheckKef, false),
    ] {
        let mut s = started(view);
        let _ = send(&mut s, view, Msg::Ask(ask));
        assert_eq!(aid_presses(&s, view).contains(&Press::OwnCode), offered);
        let outs = send(&mut s, view, Msg::Press(Press::OwnCode));
        assert_eq!(outs.iter().any(|o| matches!(o, Out::OwnCode)), offered);
        assert_eq!(foot_presses(&s, view).is_empty(), offered);
    }
}

/// Invariant: Pasting nothing says "Nothing to paste" once, as a note that goes with its time, and the scan's own line does not keep it.
/// Regression: The words stay under the picture until the next code, where `main` showed them a short while.
/// Owner: app
#[test]
fn nothing_to_paste_is_a_note_and_not_a_kept_line() {
    let demo = TestView::demo().with_selftest_passed();
    let cx = demo.ctx();
    let mut s = started(&demo);
    let _ = send(&mut s, &demo, Msg::Ask(ScanFor::Key));
    let mut fx = seen(route::<Scan>(&mut s, Msg::Press(Press::Paste), &cx));
    let msg = faraday_app_test::answer(
        fx.asks.remove(0),
        faraday_port::Answer::Clipboard(Ok(SecretText::of("  "))),
    );
    let fx = seen(route::<Scan>(&mut s, msg, &cx));
    assert_eq!(fx.notes.len(), 1);
    assert!(s.read().note().is_none());
    assert!(s.open());
}

/// Invariant: A seed read by a key scan while a stick is in goes nowhere: the line says the stick comes out first, the camera stays on and nothing of the seed is held.
/// Regression: A seed is carried into a key scan while a stick is in, or stays in the scan's state after its refusal.
/// Owner: app
#[test]
fn a_key_scan_waits_for_the_stick_and_holds_nothing_it_read() {
    let stuck = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let mut s = started(&stuck);
    let _ = begun(&mut s, &stuck, Msg::Ask(ScanFor::Key), stream(1));
    let read = Msg::Code {
        stream: stream(1),
        code: code(WORDS),
    };
    assert!(send(&mut s, &stuck, read).is_empty());
    assert!(s.open() && s.read().card().is_none());
    assert_eq!(
        s.read().note(),
        Some(&faraday_scan_part::Note::Refused(
            faraday_scan_part::Why::StickIn
        ))
    );
    assert!(!s.holds().typed);
}

/// Invariant: Sign a message's scan hands up the code's own text, white space and all, and refuses a code that is no UTF-8; the message is what was scanned.
/// Regression: A code holding "hello" and a line end is signed as "hello", or a binary code is signed as its lossy text.
/// Owner: app
#[test]
fn the_message_scan_hands_up_the_codes_own_text() {
    let view = TestView::device().with_selftest_passed();
    let mut s = started(&view);
    let _ = begun(&mut s, &view, Msg::Ask(ScanFor::Message), stream(1));
    let sent = |s: &mut State, bytes: &[u8]| {
        send(
            s,
            &view,
            Msg::Code {
                stream: stream(1),
                code: Bytes::new(bytes.to_vec()),
            },
        )
    };
    assert!(sent(&mut s, &[0x68, 0xff, 0x69]).is_empty());
    assert!(s.open());
    let outs = sent(&mut s, b"hello\n");
    assert_eq!(read_text(&outs), Some("hello\n"));
}

/// A scan for `ask` that read `text`: what went up and whether a card stands.
fn read_for(ask: ScanFor, text: &str) -> (Vec<Out>, bool) {
    let view = TestView::device().with_selftest_passed();
    let mut s = started(&view);
    let _ = begun(&mut s, &view, Msg::Ask(ask), stream(1));
    let outs = send(
        &mut s,
        &view,
        Msg::Code {
            stream: stream(1),
            code: code(text),
        },
    );
    (outs, s.read().card().is_some())
}

/// Invariant: Sweep's scan hands up a WIF and nothing else that is a secret; seed words are named and the camera stays on.
/// Regression: Sweep's scan cards the WIF it is for, or hands seed words up to the sheet that takes a private key alone.
/// Owner: app
#[test]
fn sweeps_scan_hands_up_a_wif_and_not_a_seed() {
    let (outs, card) = read_for(ScanFor::Sweep, WIF);
    assert_eq!(read_text(&outs), Some(WIF));
    assert!(!card);
    let (outs, card) = read_for(ScanFor::Sweep, WORDS);
    assert!(outs.is_empty() && !card);
}

/// Invariant: Electrum's seed words read by Add a key's own Scan go up to it as text and the camera goes off; read by any other key scan (Check my copy's, New key's, Make a wallet's, Wallets' Scan a key) they go up nowhere and the read card names them as Electrum seed words.
/// Regression: Every key scan hands Electrum's words up, so Check my copy refuses them as a mistyped BIP-39 seed and New key, Make a wallet and Wallets drop them with nothing said; or Add a key's Scan cards them with no way over.
/// Owner: app
#[test]
fn only_add_a_keys_scan_hands_up_electrums_words() {
    const ELECTRUM: &str =
        "bitter grass shiver impose acquire brush forget axis eager alone wine silver";
    let (outs, card) = read_for(ScanFor::AddKey, ELECTRUM);
    assert_eq!(read_text(&outs), Some(ELECTRUM));
    assert!(!card);
    let view = TestView::device().with_selftest_passed();
    let s = carded(&view, ScanFor::Key, ELECTRUM);
    assert_eq!(
        s.read().card().map(faraday_scan_part::Card::kind),
        Some(faraday_scan_part::Kind::ElectrumSeed)
    );
}

/// Invariant: A key slot's scan hands up an account key and a cosigner's scan hands up an account key alone; a wallet description read for a cosigner is carded.
/// Regression: A cosigner's scan hands up a whole wallet description, as the wallet scan does.
/// Owner: app
#[test]
fn a_cosigner_scan_hands_up_an_account_key_alone() {
    let (outs, _) = read_for(ScanFor::Cosigner, XPUB);
    assert_eq!(read_text(&outs), Some(XPUB));
    let (outs, _) = read_for(ScanFor::Xpub(2), XPUB);
    assert_eq!(read_text(&outs), Some(XPUB));
    let wallet = format!("wpkh([73c5da0a/84h/0h/0h]{XPUB}/<0;1>/*)");
    let (outs, card) = read_for(ScanFor::Cosigner, &wallet);
    assert!(read_text(&outs).is_none() && card);
    let (outs, _) = read_for(ScanFor::Wallet, &wallet);
    assert_eq!(read_text(&outs), Some(wallet.as_str()));
}

/// Invariant: A key slot's scan of Make a new wallet hands up a seed, a share of a key and a Krux code, each of which loads the slot's key, and names an extended private key with the camera still on; with a stick in it hands neither up and says the stick's line. Restore's key slot hands up no secret at all.
/// Regression: A seed, a share or a Krux code on a new wallet's slot was shown on the read card with no way into the slot, or was loaded with a stick in; or a seed went up to Restore's slot, which checks a wallet's public keys.
/// Owner: app
#[test]
fn a_new_wallets_slot_takes_a_seed_and_a_share_and_restores_takes_none() {
    for text in [WORDS, CODEX32_SHARE] {
        let (outs, card) = read_for(ScanFor::SlotKey(2), text);
        assert_eq!(read_text(&outs), Some(text));
        assert!(!card);
        let (outs, _) = read_for(ScanFor::Xpub(2), text);
        assert!(read_text(&outs).is_none(), "{text}");
        let stuck = TestView::device()
            .with_selftest_passed()
            .with_stick_attached();
        let mut s = started(&stuck);
        let _ = begun(&mut s, &stuck, Msg::Ask(ScanFor::SlotKey(2)), stream(1));
        let read = Msg::Code {
            stream: stream(1),
            code: code(text),
        };
        assert!(send(&mut s, &stuck, read).is_empty(), "{text}");
        assert_eq!(
            s.read().note(),
            Some(&faraday_scan_part::Note::Refused(
                faraday_scan_part::Why::StickIn
            ))
        );
    }
    let krux = faraday_testkit::krux_code(WORDS.as_bytes(), "krux test", b"paper").expect("sealed");
    for (ask, goes) in [(ScanFor::SlotKey(2), true), (ScanFor::Xpub(2), false)] {
        let view = TestView::device().with_selftest_passed();
        let mut s = started(&view);
        let _ = begun(&mut s, &view, Msg::Ask(ask), stream(1));
        let read = Msg::Code {
            stream: stream(1),
            code: Bytes::new(krux.clone()),
        };
        let outs = send(&mut s, &view, read);
        let up = |o: &Out| {
            matches!(
                o,
                Out::Code(faraday_scan_part::Kind::Kef, _)
                    | Out::Read(faraday_scan_part::Kind::Kef, _)
            )
        };
        assert_eq!(outs.iter().any(up), goes, "{ask:?}");
    }
    let (outs, card) = read_for(
        ScanFor::SlotKey(2),
        "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi",
    );
    assert!(outs.is_empty() && !card, "the camera stays on");
}

/// Invariant: Sign a message's scan names a codex32 string and takes no signed message; Sweep's scan names a codex32 string and a setup code; a 64-digit hex code on a PSBT scan is carded as text, not refused as a key.
/// Regression: A hex code is refused as a private key on a PSBT scan, a codex32 string or setup code is carded on Sweep's or Sign a message's scan, or a signed message goes up as the message.
/// Owner: app
#[test]
fn a_secret_a_scan_takes_none_of_is_named_not_carded() {
    let (outs, card) = read_for(ScanFor::Psbt, HEX_LINE);
    assert!(outs.len() == 1 && card);
    for text in [CODEX32_SHARE, OTPAUTH] {
        let (outs, card) = read_for(ScanFor::Sweep, text);
        assert!(outs.is_empty() && !card, "{text}");
    }
    let (outs, card) = read_for(ScanFor::Message, CODEX32_SHARE);
    assert!(outs.is_empty() && !card);
    let signed = format!(
        "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq\nH{}=\nhello",
        "A".repeat(86)
    );
    let (outs, _) = read_for(ScanFor::Message, &signed);
    assert!(read_text(&outs).is_none());
}

/// A Krux envelope: its raw bytes, which are no text.
fn krux_envelope() -> Vec<u8> {
    faraday_codec::kef::VERSIONS
        .iter()
        .find_map(|v| faraday_codec::kef::wrap(b"id", *v, 100_000, &[0xff; 64]).ok())
        .expect("a version that fits")
}

/// Invariant: Scan a Krux code takes a Krux code alone: its text form goes up as text and its raw bytes as a code, anything else is refused with "That is not a Krux code" and the camera stays on, a code with a stick in is refused with the stick line, and Paste is not drawn.
/// Regression: A Krux scan cards a seed or a PSBT with ways to use it, hands a code up with a stick in, or draws Paste.
/// Owner: app
#[test]
fn a_krux_scan_takes_a_krux_code_and_nothing_else() {
    let bytes = krux_envelope();
    let text = faraday_codec::kef::encode(faraday_codec::kef::Form::Base43, &bytes).expect("text");
    let view = TestView::device().with_selftest_passed();
    let (outs, _) = read_for(ScanFor::Krux, &text);
    assert_eq!(read_text(&outs), Some(text.as_str()));
    let mut s = started(&view);
    let _ = begun(&mut s, &view, Msg::Ask(ScanFor::Krux), stream(1));
    let sent = |s: &mut State, view: &TestView, b: &[u8]| {
        send(
            s,
            view,
            Msg::Code {
                stream: stream(1),
                code: Bytes::new(b.to_vec()),
            },
        )
    };
    // A seed is named as one, anything else is "not a Krux code"; the camera stays on.
    for other in [CODEX32_SHARE, WORDS, XPUB, HEX_LINE] {
        assert!(sent(&mut s, &view, other.as_bytes()).is_empty());
        assert!(s.open() && s.read().card().is_none());
        assert!(matches!(
            s.read().note(),
            Some(faraday_scan_part::Note::Refused(
                faraday_scan_part::Why::NotKrux | faraday_scan_part::Why::Secret(_)
            ))
        ));
    }
    let _ = sent(&mut s, &view, XPUB.as_bytes());
    assert_eq!(
        s.read().note(),
        Some(&faraday_scan_part::Note::Refused(
            faraday_scan_part::Why::NotKrux
        ))
    );
    let outs = sent(&mut s, &view, &bytes);
    assert!(
        matches!(outs.as_slice(), [Out::Camera(false), Out::Code(kind, _)] if *kind == faraday_scan_part::Kind::Kef)
    );
    let stuck = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let mut s = started(&stuck);
    let _ = begun(&mut s, &stuck, Msg::Ask(ScanFor::Krux), stream(1));
    assert!(sent(&mut s, &stuck, text.as_bytes()).is_empty());
    assert_eq!(
        s.read().note(),
        Some(&faraday_scan_part::Note::Refused(
            faraday_scan_part::Why::StickIn
        ))
    );
    assert!(!s.pastes());
}

/// A signed message's text: an address, a signature line and the message, ending in a line end.
fn signed_message() -> String {
    format!(
        "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq\nH{}=\nhello\n",
        "A".repeat(86)
    )
}

/// Invariant: Check a message's scan hands up a signed message with its white space and plain text as they were read, and names every secret kind; a code of another kind is carded.
/// Regression: Check a message shares Sign a message's scan, which cards a signed message with a way the device drops, or hands a secret up as the message.
/// Owner: app
#[test]
fn check_a_messages_scan_takes_a_signed_message_and_names_a_secret() {
    let signed = signed_message();
    let (outs, card) = read_for(ScanFor::CheckMessage, &signed);
    assert_eq!(read_text(&outs), Some(signed.as_str()));
    assert!(!card);
    let (outs, card) = read_for(ScanFor::CheckMessage, "a note");
    assert_eq!(read_text(&outs), Some("a note"));
    assert!(!card);
    for text in [CODEX32_SHARE, WORDS, WIF, OTPAUTH] {
        let (outs, card) = read_for(ScanFor::CheckMessage, text);
        assert!(outs.is_empty() && !card, "{text}");
    }
    let (outs, card) = read_for(
        ScanFor::CheckMessage,
        "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq",
    );
    assert!(outs.len() == 1 && card);
}

/// Invariant: A vault's setup-code scan hands up a TOTP setup code and carries any other code as the read card, and draws no Paste.
/// Regression: The vault entry's scan shares Add a key's, which takes a seed and draws Paste, or hands up a code the vault cannot take.
/// Owner: app
#[test]
fn a_vaults_setup_code_scan_takes_a_totp_code_alone() {
    let (outs, card) = read_for(ScanFor::Entries, OTPAUTH);
    assert_eq!(read_text(&outs), Some(OTPAUTH));
    assert!(!card);
    let (outs, card) = read_for(ScanFor::Entries, XPUB);
    assert!(read_text(&outs).is_none() && card);
    let (outs, card) = read_for(ScanFor::Entries, WORDS);
    assert!(read_text(&outs).is_none() && card);
}

/// Invariant: The paperkey scan hands up every code to the restore to check, reads nothing while a stick is in, and draws no Paste.
/// Regression: The paperkey scan is a copy check that reads with a stick in, or carries a code its restore never sees.
/// Owner: app
#[test]
fn the_paperkey_scan_hands_up_every_code_and_reads_none_with_a_stick_in() {
    for text in [HEX_LINE, "not a paperkey line", XPUB] {
        let (outs, card) = read_for(ScanFor::Paperkey, text);
        assert_eq!(read_text(&outs), Some(text));
        assert!(!card);
    }
    let stuck = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let mut s = started(&stuck);
    let _ = begun(&mut s, &stuck, Msg::Ask(ScanFor::Paperkey), stream(1));
    let outs = send(
        &mut s,
        &stuck,
        Msg::Code {
            stream: stream(1),
            code: code(HEX_LINE),
        },
    );
    assert!(outs.is_empty() && s.open());
    assert_eq!(
        s.read().note(),
        Some(&faraday_scan_part::Note::Refused(
            faraday_scan_part::Why::StickIn
        ))
    );
}

/// The Qr sheet's foot presses on show, or none while no Qr sheet is.
fn qr_foot(s: &State, view: &TestView) -> Vec<Press> {
    view.showing(|v, show| match <Scan as Present>::present(s, v, show) {
        Model::Qr(q) => q
            .png
            .iter()
            .chain([&q.done])
            .filter_map(|f| match &f.offered {
                faraday_organisms::Offered::Yes(p) => Some(p.clone()),
                _ => None,
            })
            .collect(),
        Model::Closed | Model::Scan(_) => Vec::new(),
    })
}

/// Invariant: A Lightning node id's sheet, a silent payments address's and a silent payments record's each keep their one code as a picture named for what it holds, written to the Outbox with no hold, and offer no picture past the one code or for a secret.
/// Regression: Only a wallet's descriptor had a picture; the node id, the silent payments address and its record were codes with none.
/// Owner: app
#[test]
fn a_node_id_and_a_silent_address_are_kept_as_pictures_named_for_them() {
    use faraday_kernel::session::Change;
    use faraday_kernel::shared::AnyChange;
    use faraday_kernel::{CodeOf, NodeKind};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let id = "02".to_owned() + &"ab".repeat(32);
    let mut names: Vec<faraday_text::Text> = Vec::new();
    for (of, text, holds) in [
        (CodeOf::NodeId(NodeKind::Lnd), id.as_str(), "02ababab"),
        (
            CodeOf::SilentAddress([1, 2, 3, 4]),
            "sp1qqexample",
            "01020304",
        ),
        (
            CodeOf::SilentRecord([1, 2, 3, 4]),
            "silent-payments 1\nsp1qqexample",
            "01020304",
        ),
    ] {
        let mut s = started(&view);
        let show = crate::QrShow::public(of, faraday_text::Text::of(text));
        let _ = route::<Scan>(&mut s, Msg::Shown(show), &cx);
        assert!(qr_foot(&s, &view) == vec![Press::QrPng, Press::QrDone]);
        let mut fx = seen(route::<Scan>(&mut s, Msg::Press(Press::QrPng), &cx));
        let (any, _) = faraday_app_test::changed(fx.changes.remove(0));
        let AnyChange::Session(Change::PutOutbox(put)) = any else {
            panic!("a write to the Outbox");
        };
        assert!(put.name.contains(holds) && put.name.ends_with(".png"));
        assert!(!names.contains(&put.name), "a name of its own");
        assert_eq!(
            put.admit,
            faraday_kernel::session::Admit::Public(faraday_kernel::session::PublicFile::Picture)
        );
        assert!(put.bytes.expose().starts_with(b"\x89PNG"));
        names.push(put.name);
    }
}

/// Invariant: A wallet's descriptor shown as one static code offers PNG: its press puts it in the Outbox as public, a PNG labelled with the wallet's name, its key and the checksum, and the Outbox's answer is told; codes in turn, a secret and a value with no picture's words offer no PNG, and a press with none on offer writes nothing.
/// Regression: PNG is offered on a secret or on codes in turn (where `main` offered it only for one code of public content), the picture goes out under a hold or a wrong name, or a press writes a file the sheet did not offer.
/// Owner: app
#[test]
fn a_wallets_one_code_is_kept_as_a_labelled_png() {
    use faraday_kernel::session::{self, Change};
    use faraday_kernel::shared::{AnyChange, Done};
    let kit = faraday_testkit::kits()
        .into_iter()
        .find(|k| k.id == "spending")
        .expect("the test wallet");
    let view = TestView::device()
        .with_selftest_passed()
        .with_loaded_wallet(kit);
    let cx = view.ctx();
    let w = &cx.view.session.wallets()[0];
    let text = w.policy.to_descriptor_checksummed();
    let mut s = started(&view);
    let show = crate::QrShow::public(faraday_kernel::CodeOf::Descriptor(w.id), text.clone());
    let _ = route::<Scan>(&mut s, Msg::Shown(show), &cx);
    assert_eq!(s.qr().map(crate::QrView::count), Some(1));
    assert!(qr_foot(&s, &view) == vec![Press::QrPng, Press::QrDone]);
    // Its lines name the wallet, its key and the descriptor's checksum, to tell it from another's.
    let p = crate::words::descriptor_picture(w, &faraday_strings::EN);
    let fp = faraday_organisms::fp_text(w.policy.keys()[0].fingerprint().expect("its key's").0);
    let labelled = |what: &str| p.lines.iter().any(|l| l.contains(what));
    assert!(p.title.contains(w.name.as_str()));
    assert!(labelled(&fp) && labelled(w.policy.checksum()));
    let mut fx = seen(route::<Scan>(&mut s, Msg::Press(Press::QrPng), &cx));
    assert_eq!(fx.changes.len(), 1);
    let (any, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let AnyChange::Session(Change::PutOutbox(put)) = any else {
        panic!("a write to the Outbox");
    };
    assert_eq!(put.name, p.name);
    assert_eq!(
        put.admit,
        faraday_kernel::session::Admit::Public(faraday_kernel::session::PublicFile::Picture)
    );
    assert!(put.bytes.expose().starts_with(b"\x89PNG"));
    let (msg, _) = reply(Done::Session(session::Done::PutOutbox(Ok(
        faraday_kernel::FileId::minted(0),
    ))));
    let fx = seen(route::<Scan>(&mut s, msg, &cx));
    assert_eq!(fx.notes.len(), 1);
    // Codes in turn offer no PNG, and the press writes nothing.
    let long = crate::QrShow::public(faraday_kernel::CodeOf::Descriptor(w.id), long_text());
    let _ = route::<Scan>(&mut s, Msg::Shown(long), &cx);
    assert!(s.qr().is_some_and(|q| q.count() > 1));
    assert!(qr_foot(&s, &view) == vec![Press::QrDone]);
    let fx = seen(route::<Scan>(&mut s, Msg::Press(Press::QrPng), &cx));
    assert!(fx.changes.is_empty());
    // A secret, and a code whose opener gave no picture's words, offer none.
    let _ = route::<Scan>(&mut s, Msg::Shown(shown("Key", text.clone(), true)), &cx);
    assert!(qr_foot(&s, &view) == vec![Press::QrDone]);
    let _ = route::<Scan>(&mut s, Msg::Shown(shown("Spending", text, false)), &cx);
    assert!(qr_foot(&s, &view) == vec![Press::QrDone]);
}

/// Invariant: The sheet of a wallet's descriptor, and the picture it offers of it, say first to back up before receiving while a key of the wallet waits for its backup, and not while none does.
/// Regression: The code of a new wallet's descriptor, which makes its addresses, gave no warning (main 6b6f01d22).
/// Owner: app
#[test]
fn a_waiting_keys_wallet_says_so_on_its_code_and_picture() {
    let said = |held: bool| {
        let kit = faraday_testkit::kits()
            .into_iter()
            .find(|k| k.id == "spending")
            .expect("the test wallet");
        let mut view = TestView::device()
            .with_selftest_passed()
            .with_key(faraday_testkit::test_seeds()[0])
            .with_loaded_wallet(kit);
        if held {
            view = view.with_held_key();
        }
        let cx = view.ctx();
        let w = &cx.view.session.wallets()[0];
        let text = w.policy.to_descriptor_checksummed();
        let show = crate::QrShow::public(faraday_kernel::CodeOf::Descriptor(w.id), text);
        let mut s = started(&view);
        let _ = route::<Scan>(&mut s, Msg::Shown(show), &cx);
        let qr = s.qr().expect("the code");
        let picture = qr.picture(&cx.view).expect("its picture");
        let caution = qr.caution().cloned();
        let on_picture = caution
            .as_ref()
            .is_some_and(|c| picture.lines.first() == Some(c));
        (caution.is_some(), on_picture)
    };
    assert_eq!(said(true), (true, true));
    assert_eq!(said(false), (false, false));
}

/// One choice row as the tests read it: its words with their presses, and the chosen index.
type QrRow = (Vec<(&'static str, Press)>, Option<usize>);

/// The Qr sheet's choice rows on show, each as its words, presses and chosen index.
fn qr_rows(s: &State, view: &TestView) -> Vec<QrRow> {
    view.showing(|v, show| match <Scan as Present>::present(s, v, show) {
        Model::Qr(q) => q.rows.iter().map(|r| (r.items.clone(), r.chosen)).collect(),
        Model::Closed | Model::Scan(_) => Vec::new(),
    })
}

/// The presses the page draws for the Qr sheet on show, on a wide panel.
fn qr_hits(s: &State, view: &TestView) -> Vec<Press> {
    view.showing(|v, show| {
        let model = <Scan as Present>::present(s, v, show);
        faraday_app_test::hits_of((480, 4000), |ui| {
            <Scan as faraday_present::Page>::draw(&model, ui)
        })
        .into_iter()
        .map(|h| h.press)
        .collect()
    })
}

/// Invariant: The Qr sheet of a long text offers its format, part size and speed as three rows with the one in use chosen, each option a hit the page draws, and pressing a drawn hit makes that option the chosen one; a secret's view offers no format row.
/// Regression: The page stops drawing a choice row (or draws it with no hit), the model's chosen index is not the choice in use, or a drawn option's press leaves the choice unchanged.
/// Owner: app
#[test]
fn the_qr_sheets_choices_are_segmented_rows_with_the_one_in_use_chosen() {
    let view = TestView::device().with_selftest_passed().with_now(10_000);
    let mut s = started(&view);
    let cx = view.ctx();
    let _ = route::<Scan>(
        &mut s,
        Msg::Shown(shown("Descriptor", long_text(), false)),
        &cx,
    );
    let rows = qr_rows(&s, &view);
    assert_eq!(rows.len(), 3, "format, part size and speed");
    assert_eq!(rows[0].1, Some(0));
    assert_eq!(rows[1].1, Some(s.qr().expect("on show").part_now()));
    assert_eq!(rows[2].1, Some(s.qr().expect("on show").speed_now()));
    let hits = qr_hits(&s, &view);
    for row in &rows {
        for (_, press) in &row.0 {
            assert!(hits.contains(press), "the page draws every offered option");
        }
    }
    let drawn = |want: Press| {
        hits.iter()
            .find(|h| **h == want)
            .cloned()
            .expect("the page draws it")
    };
    let _ = send(&mut s, &view, Msg::Press(drawn(Press::QrFormat(1))));
    let _ = send(&mut s, &view, Msg::Press(drawn(Press::QrPart(2))));
    let _ = send(&mut s, &view, Msg::Press(drawn(Press::QrSpeed(2))));
    let after = qr_rows(&s, &view);
    assert_eq!(after[0].1, Some(1), "BBQr is chosen");
    assert_eq!(after[1].1, Some(2), "the large part size is chosen");
    assert_eq!(after[2].1, Some(2), "the fastest speed is chosen");
    assert!(
        s.qr()
            .is_some_and(|q| q.format_now() == faraday_qr::send::Format::Bbqr)
    );
    let _ = route::<Scan>(&mut s, Msg::Shown(shown("Key", long_text(), true)), &cx);
    assert_eq!(qr_rows(&s, &view).len(), 2, "no format row for a secret");
}

/// Invariant: A secret shown as a code (an entry's TOTP secret) is one plain code of its text, marked Secret, with no format or part size to choose, no picture and no text printed under it; a text too long for one code makes no code, and the sheet says it cannot.
/// Regression: The secret's code was drawn in the page without the sheet's Secret mark, or came as animated UR frames that an authenticator cannot read, or offered formats and a picture that leave the secret on a stick.
/// Owner: app
#[test]
fn a_secret_code_is_one_plain_marked_code_and_a_long_one_makes_none() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut s = started(&view);
    let show = |text: faraday_text::Text| {
        Msg::Shown(crate::QrShow::secret(
            faraday_text::Text::of("Mail · TOTP secret"),
            text,
        ))
    };
    let _ = route::<Scan>(&mut s, show(faraday_text::Text::of(OTPAUTH)), &cx);
    let Some(q) = s.qr() else {
        panic!("the code is up")
    };
    assert!(q.secret() && q.count() == 1 && q.whole().is_none());
    assert!(q.formats().is_empty() && !q.offers_png(&cx.view));
    assert_eq!(q.made(), faraday_qr::send::Made::KeyOne);
    // Too long for one code at the version a scanner reads: none, and no animation instead.
    let mut s = started(&view);
    let _ = route::<Scan>(&mut s, show(long_text()), &cx);
    assert!(s.qr().is_none());
}

/// Electrum's `test_electrum_seed_segwit` words: English words whose BIP-39 checksum fails.
const ELECTRUM_SEGWIT: &str =
    "bitter grass shiver impose acquire brush forget axis eager alone wine silver";

/// Invariant: Home's Scan names English words whose BIP-39 checksum fails and that are a standard or segwit Electrum seed as Electrum's words, pointing to their form, and hands nothing up; words that are no seed of either kind keep the checksum line.
/// Regression: An Electrum seed scanned is called mistyped BIP-39 words, so the person never learns that Add a key takes it as Electrum seed words.
/// Owner: app
#[test]
fn home_scan_names_electrums_words_and_points_to_their_form() {
    use faraday_scan_part::{Kind, Note, Why};
    let line = |text: &str| {
        let view = TestView::device().with_selftest_passed();
        let mut s = started(&view);
        let _ = begun(&mut s, &view, Msg::Ask(ScanFor::Any), stream(1));
        let outs = send(
            &mut s,
            &view,
            Msg::Code {
                stream: stream(1),
                code: code(text),
            },
        );
        assert!(outs.is_empty() && s.read().card().is_none(), "{text}");
        match s.read().note() {
            Some(Note::Refused(Why::Secret(kind))) => *kind,
            _ => panic!("named on the line: {text}"),
        }
    };
    for text in [ELECTRUM_SEGWIT, &ELECTRUM_SEGWIT.to_uppercase()] {
        assert_eq!(line(text), Kind::ElectrumSeed);
    }
    // The same words with one changed are no Electrum seed either.
    let changed = ELECTRUM_SEGWIT.replace("silver", "zoo");
    assert_eq!(line(&changed), Kind::BadChecksum);
}

/// Invariant: The scan turns the camera on and off itself: an ask asks `camera::On` and tells the parent it holds the camera; asked again over a running stream it turns that off before asking, with no off told; an answer that comes after Cancel is turned off and not kept; a camera that does not start is off with no order and the sheet says so; a lock that stopped asks again for a stream that ran.
/// Regression: The scan only told its parent the camera was on and never asked for it, so no camera came on and nothing it read reached the scan.
/// Owner: app
#[test]
fn the_scan_asks_the_camera_and_turns_it_off_at_its_end() {
    use faraday_port::Order;
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = started(&view);
    let mut fx = seen(route::<Scan>(&mut s, Msg::Ask(ScanFor::Psbt), &cx));
    assert_eq!(fx.asks.len(), 1, "the camera is asked");
    assert!(fx.orders.is_empty());
    assert!(matches!(fx.outs.as_slice(), [Out::Camera(true)]));
    let answer = camera_answers(&mut fx, Ok(stream(1)));
    let _ = send(&mut s, &view, answer);
    let mut asked = seen(route::<Scan>(&mut s, Msg::Ask(ScanFor::Psbt), &cx));
    assert!(matches!(asked.orders.as_slice(), [Order::CameraOff]));
    assert_eq!(asked.asks.len(), 1);
    assert!(
        matches!(asked.outs.as_slice(), [Out::Camera(true)]),
        "no off told"
    );
    let cancel = Msg::Press(Press::Cancel);
    let fx = seen(route::<Scan>(&mut s, cancel, &cx));
    assert!(matches!(fx.orders.as_slice(), [Order::CameraOff]));
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Camera(false), Out::Closed]
    ));
    let late = camera_answers(&mut asked, Ok(stream(2)));
    let late = send(&mut s, &view, late);
    assert!(
        matches!(late.as_slice(), [Out::Late]),
        "a late stream is not told"
    );

    let _ = send(&mut s, &view, Msg::Ask(ScanFor::Psbt));
    let starting = line_of(&s, &view);
    let none = faraday_port::camera::Failure::Unavailable;
    let fx = seen(route::<Scan>(&mut s, Msg::Unstarted(none), &cx));
    assert!(fx.orders.is_empty());
    assert!(matches!(fx.outs.as_slice(), [Out::Camera(false)]));
    assert!(s.open(), "the sheet stays");
    assert_ne!(line_of(&s, &view), starting, "the sheet says why");
    let fx = seen(route::<Scan>(&mut s, Msg::Press(Press::Cancel), &cx));
    assert!(fx.orders.is_empty(), "no camera to turn off");

    let _ = begun(&mut s, &view, Msg::Ask(ScanFor::Psbt), stream(3));
    let again = seen(<Scan as Feature>::notice(
        &mut s,
        &faraday_kernel::Notice::LockStopped,
        &cx,
    ));
    assert_eq!(
        again.asks.len(),
        1,
        "a lock that stopped asks the camera again"
    );
}

/// Invariant: A file waiting for the stick is shown as a code of itself where a wallet reads it and in the file envelope otherwise, a secret file's as a secret; a signed message whose key waits for its backup is held from it, and only that.
/// Regression: Show as QR gave a wallet's file in an envelope no wallet reads, offered a secret file's code as a public one, or sent out a message before its key was backed up.
/// Owner: app
#[test]
fn a_file_is_shown_as_what_reads_it_and_a_waiting_message_is_held() {
    use faraday_kernel::session::{FileKind, FileView};
    use faraday_kernel::shared::HeldFiles;
    use faraday_qr::send::Source;
    let file = |kind, secret| FileView {
        id: faraday_kernel::FileId::minted(1),
        name: faraday_text::Text::of("a.txt"),
        kind,
        secret,
    };
    let show = |kind, secret| crate::QrShow::waiting(&file(kind, secret), &code("text"));
    assert!(matches!(
        show(FileKind::Wallet, false).source,
        Source::Text(_)
    ));
    assert!(matches!(
        show(FileKind::Psbt, false).source,
        Source::Psbt(_)
    ));
    let words = show(FileKind::Words, true);
    assert!(matches!(words.source, Source::File(..)) && words.secret);
    let mut held = HeldFiles::none();
    let waits = |kind, held: &HeldFiles| crate::update::message_waits(&file(kind, false), held);
    assert!(!waits(FileKind::Message, &held));
    held.add("A.TXT");
    assert!(waits(FileKind::Message, &held));
    assert!(!waits(FileKind::Wallet, &held));
}

/// The camera's answer to the scan's ask in `fx`: the stream it names, or why it gives none.
fn camera_answers(
    fx: &mut faraday_app_test::Seen<Msg, Out>,
    answer: Result<AskId, faraday_port::camera::Failure>,
) -> Msg {
    let answer = answer.map(|stream| faraday_port::camera::Started { stream });
    faraday_app_test::answer(fx.asks.remove(0), faraday_port::Answer::Camera(answer))
}

/// Sends `msg` and every message the update sends itself; the orders made on the way.
fn settled(s: &mut State, view: &TestView, msg: Msg) -> Vec<faraday_port::Order> {
    let mut waiting = vec![msg];
    let mut orders = Vec::new();
    while let Some(msg) = waiting.pop() {
        let fx = seen(route::<Scan>(s, msg, &view.ctx()));
        orders.extend(fx.orders);
        waiting.extend(fx.thens);
    }
    orders
}

/// Invariant: The scan reads the stream of its own ask of the camera: an answer to an ask before it, a stream or a failure, changes nothing and orders nothing, and the answer to its own is the stream whose codes it takes; a stream that comes with no ask waiting is told to the parent, and ordered off by nobody here.
/// Regression: Scan, Cancel and Scan again before the camera answered left the scan on the first ask's dead stream, so every code before the camera was dropped, or a late failure ended it.
/// Owner: app
#[test]
fn only_the_answer_to_the_scans_last_ask_is_its_camera() {
    use faraday_port::camera::Failure;
    let view = TestView::device().with_selftest_passed();
    for first in [Ok(stream(1)), Err(Failure::Unavailable)] {
        let mut s = started(&view);
        let ask = |s: &mut State| seen(route::<Scan>(s, Msg::Ask(ScanFor::Key), &view.ctx()));
        let mut early = ask(&mut s);
        let _ = send(&mut s, &view, Msg::Press(Press::Cancel));
        let mut own = ask(&mut s);
        let starting = line_of(&s, &view);
        assert!(settled(&mut s, &view, camera_answers(&mut early, first)).is_empty());
        assert_eq!(line_of(&s, &view), starting);
        assert!(settled(&mut s, &view, camera_answers(&mut own, Ok(stream(2)))).is_empty());
        let read = Msg::Code {
            stream: stream(2),
            code: code(WORDS),
        };
        assert_eq!(read_text(&send(&mut s, &view, read)), Some(WORDS));
        let mut late = ask(&mut s);
        let _ = send(&mut s, &view, Msg::Press(Press::Cancel));
        let late = camera_answers(&mut late, Ok(stream(3)));
        assert!(matches!(send(&mut s, &view, late).as_slice(), [Out::Late]));
    }
}

/// Invariant: A camera taken from the scan before it answered stays with who took it: the scan's late answer turns nothing off.
/// Regression: The scan's late stream was turned off by an order that ended the new holder's.
/// Owner: app
#[test]
fn a_late_answer_leaves_the_camera_with_who_took_it() {
    let view = TestView::device().with_selftest_passed();
    let mut s = started(&view);
    let mut fx = seen(route::<Scan>(&mut s, Msg::Ask(ScanFor::Key), &view.ctx()));
    let taken = Msg::Unstarted(faraday_port::camera::Failure::InUse);
    let _ = send(&mut s, &view, taken);
    let late = camera_answers(&mut fx, Ok(stream(1)));
    assert!(settled(&mut s, &view, late).is_empty());
}

/// Invariant: A stream that ends by itself is said in the picture's place, over what was said of the last code; the reason a wallet was not loaded stays where the camera never started.
/// Regression: The line of a code refused before stayed, and a dead picture gave no reason.
/// Owner: app
#[test]
fn a_stream_that_ends_is_said_over_the_last_codes_line() {
    let view = TestView::device().with_selftest_passed();
    let why = faraday_port::camera::Failure::Unavailable;
    let mut s = started(&view);
    let _ = begun(&mut s, &view, Msg::Ask(ScanFor::File), stream(1));
    let read = Msg::Code {
        stream: stream(1),
        code: code(WORDS),
    };
    let _ = send(&mut s, &view, read);
    let refused = line_of(&s, &view);
    let ended = Msg::Ended {
        stream: stream(1),
        why,
    };
    let _ = send(&mut s, &view, ended);
    assert_ne!(line_of(&s, &view), refused);
    assert!(s.read().note().is_none());
    let not_loaded = Msg::Refused(ScanFor::Home, faraday_text::Text::of("two keys alike"));
    let _ = send(&mut s, &view, not_loaded);
    let said = line_of(&s, &view);
    let _ = send(&mut s, &view, Msg::Unstarted(why));
    assert_eq!(line_of(&s, &view), said);
    // So does it where the camera answered and its stream ended a moment later (Windows), and so
    // does what Receive did with a file.
    let not_loaded = Msg::Refused(ScanFor::Home, faraday_text::Text::of("two keys alike"));
    let _ = begun(&mut s, &view, not_loaded, stream(2));
    let gone = |n| Msg::Ended {
        stream: stream(n),
        why,
    };
    let _ = send(&mut s, &view, gone(2));
    assert_eq!(line_of(&s, &view), said);
    let _ = begun(&mut s, &view, Msg::Ask(ScanFor::Transfer), stream(3));
    let kept = faraday_scan_part::Receive::Saved(faraday_text::Text::of("a.txt"));
    let _ = send(&mut s, &view, Msg::Say(kept));
    let saved = line_of(&s, &view);
    let _ = send(&mut s, &view, gone(3));
    assert_eq!(line_of(&s, &view), saved);
}

/// Invariant: Where another camera is chosen, the line about a code the last one read is gone, whether the new one starts or not.
/// Regression: The refused code's line stood over the reason the camera chosen gave no picture.
/// Owner: app
#[test]
fn another_camera_chosen_drops_the_last_ones_line() {
    let camera = |id: &str| faraday_port::camera::CameraInfo {
        id: faraday_port::camera::CameraId(faraday_text::Text::of(id)),
        name: faraday_text::Text::of(id),
    };
    let view = TestView::device()
        .with_selftest_passed()
        .with_cameras(vec![camera("a"), camera("b")]);
    let mut s = started(&view);
    let _ = begun(&mut s, &view, Msg::Ask(ScanFor::File), stream(1));
    let read = Msg::Code {
        stream: stream(1),
        code: code(WORDS),
    };
    let _ = send(&mut s, &view, read);
    assert!(s.read().note().is_some());
    let mut fx = seen(route::<Scan>(
        &mut s,
        Msg::Press(Press::Camera(1)),
        &view.ctx(),
    ));
    let none = camera_answers(&mut fx, Err(faraday_port::camera::Failure::Unavailable));
    let _ = send(&mut s, &view, none);
    assert!(s.read().note().is_none());
}

/// The ways of the card `text` stands on, read by a Scan the PSBT, with what the parent knows.
fn ways_for(view: &TestView, text: &str, beside: Beside) -> Vec<faraday_scan_part::Way> {
    let mut s = started(view);
    let _ = begun(&mut s, view, Msg::Ask(ScanFor::Psbt), stream(1));
    let read = Msg::Code {
        stream: stream(1),
        code: code(text),
    };
    let _ = send_beside(&mut s, view, read, beside);
    let card = s.read().card().expect("the code is carded");
    card.ways().to_vec()
}

/// Invariant: A scanner opened for one kind offers a setup code the vault in Files by its own name and file, or making one where there is none; and text a signing only where Sign a message has a wallet to offer.
/// Regression: The card was made as if nothing stood around the code, so it offered to make a vault to a person who has one, and never a signing.
/// Owner: app
#[test]
fn the_card_offers_what_stands_around_the_code() {
    use faraday_scan_part::Way;
    const SETUP: &str =
        "otpauth://totp/Mail:me?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=Mail";
    let none = TestView::device().with_selftest_passed();
    assert_eq!(ways_for(&none, SETUP, Beside::default()), [Way::MakeVault]);
    let vault = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("Home.kdbx", faraday_kernel::session::FileKind::Vault);
    let file = vault.ctx().view.session.inbox()[0].id;
    let unlock = Way::Unlock(file, faraday_text::Text::of("Home"));
    assert_eq!(ways_for(&vault, SETUP, Beside::default()), [unlock]);
    let signs = Beside {
        signs_messages: true,
        ..Beside::default()
    };
    assert_eq!(ways_for(&none, "a note", Beside::default()), [Way::Keep]);
    assert_eq!(
        ways_for(&none, "a note", signs),
        [Way::Keep, Way::SignMessage]
    );
}

/// Invariant: A seed's card names the key the seed makes with no passphrase, by its fingerprint, in either form a scanner reads it, and no word of it.
/// Regression: The card said a seed alone, so the person could not tell whose it was before adding it.
/// Owner: app
#[test]
fn a_seeds_card_names_its_key() {
    let view = TestView::device().with_selftest_passed();
    let digits = "0000".repeat(11) + "0003";
    for text in [WORDS, &digits] {
        let s = carded(&view, ScanFor::Psbt, text);
        let read = s.read();
        let facts = read.card().expect("the seed is carded").facts();
        let shown: Vec<_> = facts
            .iter()
            .map(|f| crate::fact(f, &faraday_strings::EN))
            .collect();
        assert!(
            matches!(shown.as_slice(), [line] if line.contains("73c5da0a")),
            "{shown:?}"
        );
    }
}

/// Invariant: What the parent says of a code comes back to the card of its own ask alone: after Cancel it stands on no card.
/// Regression: The answer of a scan that had ended put a code, which may be a secret, on the next scan's card.
/// Owner: app
#[test]
fn a_card_answered_after_the_scan_ended_shows_nothing() {
    let view = TestView::device().with_selftest_passed();
    let mut s = started(&view);
    let _ = begun(&mut s, &view, Msg::Ask(ScanFor::Psbt), stream(1));
    let read = Msg::Code {
        stream: stream(1),
        code: code(WORDS),
    };
    let mut outs = seen(route::<Scan>(&mut s, read, &view.ctx())).outs;
    let Some(Out::Card(ticket, whole)) = outs.pop() else {
        panic!("the parent is asked");
    };
    let _ = send(&mut s, &view, Msg::Press(Press::Cancel));
    let _ = begun(&mut s, &view, Msg::Ask(ScanFor::Psbt), stream(2));
    let _ = send(&mut s, &view, Msg::Card(ticket, whole, Beside::default()));
    assert!(s.read().card().is_none());
}

/// Invariant: A Paste answered after a code put the read card up changes nothing: the card stands, and nothing goes up.
/// Regression: The clipboard's text took the card's place, or went to the asker from under it.
/// Owner: app
#[test]
fn a_paste_answered_under_the_read_card_is_dropped() {
    let demo = TestView::demo().with_selftest_passed();
    let mut s = started(&demo);
    let _ = begun(&mut s, &demo, Msg::Ask(ScanFor::Key), stream(1));
    let mut fx = seen(route::<Scan>(&mut s, Msg::Press(Press::Paste), &demo.ctx()));
    let read = Msg::Code {
        stream: stream(1),
        code: code("a note, not a key"),
    };
    let _ = send(&mut s, &demo, read);
    let late = faraday_app_test::answer(
        fx.asks.remove(0),
        faraday_port::Answer::Clipboard(Ok(SecretText::of(WORDS))),
    );
    assert!(send(&mut s, &demo, late).is_empty());
    let card = s.read().card().map(faraday_scan_part::Card::kind);
    assert_eq!(card, Some(faraday_scan_part::Kind::Text));
}
