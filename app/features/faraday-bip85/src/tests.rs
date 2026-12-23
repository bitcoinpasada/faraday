//! Child keys' rules: what the flow derives for the published vectors, what an index takes, and
//! when the value is gone.

use faraday_app_test::{TestView, changed, seen, test_compute, with_show};
use faraday_bip::bip39::Language;
use faraday_bip::keys::{Fingerprint, Network};
use faraday_kernel::effects::Note;
use faraday_kernel::reveal::Answer as Cleared;
use faraday_kernel::session::{self, FileView, KeyView, WaitingItem, WalletView};
use faraday_kernel::shared::{AnyChange, Changed, Done};
use faraday_kernel::vaults::{self, Change as VaultChange, PutRefusal};
use faraday_kernel::{
    AtLock, Carried, Ctx, Edits, Feature, Gate, KeyId, Line, Notice, Onward, StepFlow, WalletId,
    Worded,
};
use faraday_keys::Keys;
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::event::Key;
use faraday_present::ShowFlow;
use faraday_strings::EN;
use faraday_vault::Record;
use faraday_vault::records::{self, field, kind};

use crate::{App, Bip85, Msg, Out, Own, Press, Refusal, State, Step, Toast};

/// BIP-85's published test vectors (`tools/vectors/bip85/vectors.json`): name, application, length, value.
const CASES: &[(&str, u8, usize, &str)] = &[
    (
        "12 English words",
        0,
        12,
        "girl mad pet galaxy egg matter matrix prison refuse sense ordinary nose",
    ),
    (
        "18 English words",
        0,
        18,
        "near account window bike charge season chef number sketch tomorrow excuse sniff circle vital hockey outdoor supply token",
    ),
    (
        "24 English words",
        0,
        24,
        "puppy ocean match cereal symbol another shed magic wrap hammer bulb intact gadget divorce twin tonight reason outdoor destroy simple truth cigar social volcano",
    ),
    (
        "wif",
        1,
        0,
        "Kzyv4uF39d4Jrw2W7UryTHwZr1zQVNk4dAFyqE6BuMrMh1Za7uhp",
    ),
    (
        "xprv",
        2,
        0,
        "xprv9s21ZrQH143K2srSbCSg4m4kLvPMzcWydgmKEnMmoZUurYuBuYG46c6P71UGXMzmriLzCCBvKQWBUv3vPB3m1SATMhp3uEjXHJ42jFg7myX",
    ),
    (
        "hex",
        3,
        64,
        "492db4698cf3b73a5a24998aa3e9d7fa96275d85724a91e71aa2d645442f878555d078fd1f1f67e368976f04137b1f7a0d19232136ca50c44614af72b5582a5c",
    ),
    ("base64", 4, 21, "dKLoepugzdVJvdL56ogNV"),
    ("base85", 5, 12, "_s`{TW89)i4`"),
];

const MASTER: &str = "xprv9s21ZrQH143K2LBWUUQRFXhucrQqBpKdRRxNVq2zBqsx8HVqFk2uYo8kmbaLLHRdqtQpUm98uKfu3vca1LqdGhUtyoFnCNkfmXRyPXLjbKb";

struct Session {
    keys: Keys,
}

impl session::Read for Session {
    fn keys(&self) -> &Keys {
        &self.keys
    }
    fn key(&self, _id: KeyId) -> Option<KeyView<'_>> {
        None
    }
    fn wallets(&self) -> &[WalletView] {
        &[]
    }
    fn wallet(&self, _id: WalletId) -> Option<&WalletView> {
        None
    }
    fn waiting(&self) -> &[WaitingItem] {
        &[]
    }
    fn inbox(&self) -> &[FileView] {
        &[]
    }
    fn outbox(&self) -> &[FileView] {
        &[]
    }
    fn seeded(&self) -> bool {
        true
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

/// The published master of BIP-85's vectors, loaded as a key.
fn session() -> (Session, [u8; 4]) {
    let master = MASTER;
    let mut keys = Keys::on(Network::Mainnet, true);
    let fp = keys
        .add_xprv(test_compute(), master, "vectors")
        .expect("the published master loads");
    (Session { keys }, fp.0)
}

/// The same, the key noted as made on an online computer.
fn session_made_online() -> (Session, [u8; 4]) {
    let (mut s, fp) = session();
    s.keys.note_made_online(Fingerprint(fp));
    (s, fp)
}

struct Shelf(OpenVaults, VaultId);

impl vaults::Read for Shelf {
    fn open(&self) -> &OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<VaultId> {
        Some(self.1)
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

/// A device view with an open vault named "Test vault".
fn with_vault() -> TestView {
    let (store, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    TestView::device_on(Network::Mainnet).with_vaults(Box::new(Shelf(store, id)))
}

/// How a control is drawn.
#[derive(Debug, PartialEq, Eq)]
enum Drawn {
    Live,
    Refused,
    Off,
}

/// Every button the card draws: its label and how it is drawn.
fn buttons(flow: &Bip85, cx: &Ctx<'_>) -> Vec<(String, Drawn)> {
    with_show(|show| {
        let mut out = Vec::new();
        for block in ShowFlow::card(flow, &cx.view, show).0 {
            if let Block::Buttons(list) = block {
                out.extend(list.into_iter().map(|b| {
                    let how = match b.offered {
                        Offered::Yes(_) => Drawn::Live,
                        Offered::Refused(..) => Drawn::Refused,
                        Offered::No => Drawn::Off,
                    };
                    (b.label.as_str().to_owned(), how)
                }));
            }
        }
        out
    })
}

/// How the card draws the button with `label`.
fn drawn(flow: &Bip85, cx: &Ctx<'_>, label: &str) -> Option<Drawn> {
    buttons(flow, cx)
        .into_iter()
        .find_map(|(l, how)| (l == label).then_some(how))
}

/// The value of the card's fact under `label`.
fn fact(flow: &Bip85, cx: &Ctx<'_>, label: &str) -> Option<String> {
    with_show(|show| {
        ShowFlow::card(flow, &cx.view, show)
            .0
            .into_iter()
            .find_map(|block| match block {
                Block::Fact {
                    label: l, value, ..
                } if l.as_str() == label => Some(value.as_str().to_owned()),
                _ => None,
            })
    })
}

/// What `faraday-keys` derives for the key `fp` as hex of `bytes` at `index`, the value the flow
/// is to show.
fn keys_hex(s: &Session, fp: [u8; 4], bytes: usize, index: u32) -> String {
    let place = s.keys.position_of(fp).expect("the key");
    s.keys
        .bip85_child(
            test_compute(),
            place,
            faraday_keys::bip85::App::Hex(bytes),
            index,
            faraday_keys::Reveal::Bip85Child,
        )
        .expect("a child")
        .as_str()
        .to_owned()
}

/// The `Put` record a flow's change carries.
fn put_record(fx: faraday_app_test::Seen<crate::Msg, Out>) -> Record {
    let mut fx = fx;
    assert_eq!(fx.changes.len(), 1, "one record put");
    match changed(fx.changes.remove(0)).0 {
        AnyChange::Vaults(VaultChange::Put(put)) => put.record,
        _ => panic!("a record put into the vault"),
    }
}

/// A toast's words, to tell one from another: what they say is the strings'.
fn said(line: Line) -> String {
    match line {
        Line::Fixed(t) => t.to_owned(),
        Line::Filled(t) => t.as_str().to_owned(),
    }
}

/// What the toast expected says.
fn expected(toast: &Toast) -> String {
    with_show(|show| said(toast.words(show)))
}

/// What each toast of an update says.
fn says(notes: &[Note]) -> Vec<String> {
    with_show(|show| notes.iter().map(|n| said(n.words(show))).collect())
}

fn with_cx<R>(s: &Session, tv: &TestView, f: impl FnOnce(&Ctx<'_>) -> R) -> R {
    let mut cx = tv.ctx();
    cx.view.session = s;
    f(&cx)
}

/// The value as the Value card draws it, and what its eye sends where the eye is offered.
fn drawn_value(flow: &Bip85, cx: &Ctx<'_>) -> (String, Option<Press>) {
    use faraday_organisms::RevealForm;
    use faraday_present::FlowPress;
    with_show(|show| {
        ShowFlow::card(flow, &cx.view, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Reveal(m) => Some((
                    m.rows()
                        .next()
                        .map(|(_, v)| v.to_owned())
                        .unwrap_or_default(),
                    match m.form() {
                        RevealForm::Masked {
                            offered: Offered::Yes(FlowPress::Own(p)),
                            ..
                        } => Some(p.clone()),
                        _ => None,
                    },
                )),
                _ => None,
            })
    })
    .unwrap_or_else(|| panic!("the Value card draws the value"))
}

/// The drawn eye pressed: the gate it asks the device check under, if it asks.
fn eye_asked(flow: &mut Bip85, cx: &Ctx<'_>) -> Option<Gate> {
    let press = drawn_value(flow, cx).1?;
    seen(flow.own(Own::Press(press), cx))
        .outs
        .iter()
        .find_map(|o| match o {
            Out::Reveal(g) => Some(*g),
            _ => None,
        })
}

/// Show pressed past its refusal: the gate it asks the device check under.
fn shown_asked(flow: &mut Bip85, cx: &Ctx<'_>) -> Gate {
    let outs = seen(flow.own(Own::Press(Press::Show), cx)).outs;
    let [Out::Reveal(gate)] = outs.as_slice() else {
        panic!("the eye asks the device check");
    };
    *gate
}

fn answer(flow: &mut Bip85, gate: Gate, cx: &Ctx<'_>) {
    let _ = flow.own(Own::Reveal(Cleared::cleared(gate)), cx);
}

/// The value drawn, unless the mask stands in its place.
fn drawn_open(flow: &Bip85, cx: &Ctx<'_>) -> Option<String> {
    let (v, _) = drawn_value(flow, cx);
    (v != "\u{2022}".repeat(8)).then_some(v)
}

/// What the eye shows for the flow as it stands: presses the drawn eye, answers its ask, reads
/// what the card draws.
fn eye(flow: &mut Bip85, cx: &Ctx<'_>) -> Option<String> {
    let gate = eye_asked(flow, cx)?;
    answer(flow, gate, cx);
    drawn_open(flow, cx)
}

fn to_value(flow: &mut Bip85, fp: [u8; 4], app: u8, length: usize, cx: &Ctx<'_>) {
    let _ = flow.own(Own::Press(Press::Pick(fp)), cx);
    let _ = flow.own(Own::Press(Press::App(app)), cx);
    if flow.app.has_length() {
        let up = length > flow.length;
        for _ in 0..64 {
            if flow.length == length {
                break;
            }
            let _ = flow.own(Own::Press(Press::Length(up)), cx);
        }
        assert_eq!(flow.length, length);
    }
    if flow.at == Step::App {
        assert!(flow.forward(cx).is_ok());
    }
    assert!(flow.forward(cx).is_ok());
    assert_eq!(flow.at, Step::Value);
}

/// Invariant: Each application the flow offers, at the length and index it was given, shows the value BIP-85 publishes for the published master, and nothing before the device check answers.
/// Regression: The flow mapped an application, a length or the index to the wrong derivation (words for bytes, a length off by a step), so a child came out other than the standard's.
/// Owner: app
#[test]
fn the_published_vectors_come_out_of_the_flow() {
    let (s, fp) = session();
    let tv = TestView::device_on(Network::Mainnet);
    with_cx(&s, &tv, |cx| {
        for (name, app, length, value) in CASES {
            let mut flow = Bip85::new();
            to_value(&mut flow, fp, *app, *length, cx);
            assert!(!flow.shown(), "{name}: nothing shows before the check");
            assert_eq!(eye(&mut flow, cx).as_deref(), Some(*value), "{name}");
        }
    });
}

/// Invariant: In Practice no child is derived for anything: showing, saving, loading and a file are each refused, and a device check's answer or a file asked for all the same gives nothing.
/// Regression: One of the ways a child leaves the card went without the refusal, or without the check where it is derived, so a sample key's child came out in Practice.
/// Owner: app
#[test]
fn practice_derives_nothing() {
    let (s, fp) = session();
    let tv = TestView::demo().with_selftest_passed();
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 0, 24, cx);
        for press in [Press::Show, Press::Save, Press::Load, Press::File] {
            assert!(matches!(
                flow.refuses(&Own::Press(press), &cx.view),
                Some(Refusal::Practice)
            ));
        }
        let gate = shown_asked(&mut flow, cx);
        answer(&mut flow, gate, cx);
        assert!(!flow.shown());
        assert!(filed(&mut flow, cx).is_none());
    });
}

/// Invariant: A child shown is gone when its card is left by Back or for another step, when the page is left and at a lock, and is masked when the card is come back to; an answer of the device check that comes after an edit shows nothing.
/// Regression: The child stood open again on the way back to its card, or a late answer showed the value of an index since changed.
/// Owner: app
#[test]
fn a_shown_child_goes_and_a_late_answer_shows_nothing() {
    let (s, _) = session();
    let tv = TestView::device_on(Network::Mainnet);
    with_cx(&s, &tv, |cx| {
        let send = |state: &mut State, m: Msg| seen(<Bip85 as Feature>::update(state, m, cx));
        let press = |p: Press| Msg::Own(Own::Press(p));
        // The only key loaded is the key: Application, Index, then the value shown.
        let shown = || {
            let (mut state, _) = <Bip85 as Feature>::start(&mut Carried::empty(), cx);
            let _ = send(&mut state, Msg::Forward);
            let _ = send(&mut state, Msg::Forward);
            let outs = send(&mut state, press(Press::Show)).outs;
            let [Out::Reveal(gate)] = outs.as_slice() else {
                panic!("the eye asks the device check");
            };
            let _ = send(&mut state, Msg::Own(Own::Reveal(Cleared::cleared(*gate))));
            assert!(state.inner().shown());
            assert!(AtLock::holds(&state).typed);
            state
        };
        for away in [Msg::Back, Msg::Open(Step::App)] {
            let mut state = shown();
            let _ = send(&mut state, away);
            assert!(!state.inner().shown());
            let _ = send(&mut state, Msg::Open(Step::Value));
            assert!(
                !AtLock::holds(&state).any(),
                "nothing kept for the way back"
            );
        }
        let mut state = shown();
        let _ = <Bip85 as Feature>::notice(&mut state, &Notice::Left, cx);
        assert!(!state.inner().shown() && !AtLock::holds(&state).any());
        let mut state = shown();
        AtLock::at_lock(&mut state);
        assert!(!state.inner().shown() && !AtLock::holds(&state).any());

        // The check is asked, the index changes, and the old answer comes.
        let mut state = shown();
        let _ = send(&mut state, press(Press::Show));
        let outs = send(&mut state, press(Press::Show)).outs;
        let [Out::Reveal(gate)] = outs.as_slice() else {
            panic!("the eye asks again");
        };
        let _ = send(&mut state, press(Press::Index(true)));
        let _ = send(&mut state, Msg::Own(Own::Reveal(Cleared::cleared(*gate))));
        assert!(!state.inner().shown());
    });
}

/// Invariant: Another child starts the flow again on the key already taken and an answer of the device check to an ask made before it shows nothing, whether it comes at once or after the next ask; the next ask is its own and shows the child.
/// Regression: A flow rebuilt for Another began its count of asks again, so the answer to the earlier ask was taken for the new one's and showed a child nobody asked for.
/// Owner: app
#[test]
fn an_answer_to_an_ask_before_another_shows_nothing() {
    let (s, fp) = session();
    let tv = TestView::device_on(Network::Mainnet);
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 0, 24, cx);
        let old = eye_asked(&mut flow, cx).expect("the eye asks the device check");
        let _ = flow.own(Own::Press(Press::Another), cx);
        assert_eq!(flow.at, Step::App, "Another begins again on the key taken");
        assert_eq!(flow.key, Some(fp));
        to_value(&mut flow, fp, 0, 24, cx);
        answer(&mut flow, old, cx);
        assert_eq!(drawn_open(&flow, cx), None, "the earlier ask's answer");
        let fresh = eye_asked(&mut flow, cx).expect("the eye asks again");
        assert_ne!(fresh, old, "the new ask has a gate of its own");
        answer(&mut flow, old, cx);
        assert_eq!(
            drawn_open(&flow, cx),
            None,
            "the earlier ask's answer, late"
        );
        answer(&mut flow, fresh, cx);
        assert!(drawn_open(&flow, cx).is_some(), "the new ask's own answer");
    });
}

/// Invariant: The child is drawn masked in its field (eight bullets, never the value nor its length) until the device check answers the drawn eye's own latest ask: an unasked answer, an earlier ask's or another gate's shows nothing; the Devices sheet's hide between the ask and the answer keeps the ask, so one press and its answer show the child; the eye open hides it asking nothing.
/// Regression: The eye shows the child without the device check, a stray or stale answer shows it, or the Devices sheet's hide dropped the ask so the eye had to be pressed twice.
/// Owner: app
#[test]
fn the_child_shows_only_for_the_answer_to_the_eyes_own_ask() {
    let (s, fp) = session();
    let tv = TestView::device_on(Network::Mainnet);
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 0, 24, cx);
        assert_eq!(drawn_open(&flow, cx), None);
        answer(&mut flow, Gate::app(8), cx);
        assert_eq!(drawn_open(&flow, cx), None);
        let first = eye_asked(&mut flow, cx).unwrap_or_else(|| panic!("the eye asks"));
        let second = eye_asked(&mut flow, cx).unwrap_or_else(|| panic!("the eye asks again"));
        assert_ne!(first, second);
        answer(&mut flow, first, cx);
        answer(&mut flow, Gate::app(second.get() + 1), cx);
        assert_eq!(drawn_open(&flow, cx), None);
        let _ = flow.notice(&faraday_kernel::Notice::Hide, cx);
        flow.hide();
        answer(&mut flow, second, cx);
        let child = drawn_open(&flow, cx).unwrap_or_default();
        assert_eq!(child.split_whitespace().count(), 24, "{child}");
        assert_eq!(eye_asked(&mut flow, cx), None);
        assert_eq!(drawn_open(&flow, cx), None);
    });
}

/// BIP-85's published paths for `CASES`, in the same order.
const PATHS: [&str; 8] = [
    "m/83696968'/39'/0'/12'/0'",
    "m/83696968'/39'/0'/18'/0'",
    "m/83696968'/39'/0'/24'/0'",
    "m/83696968'/2'/0'",
    "m/83696968'/32'/0'",
    "m/83696968'/128169'/64'/0'",
    "m/83696968'/707764'/21'/0'",
    "m/83696968'/707785'/12'/0'",
];

/// Invariant: The Value card names the derivation path BIP-85 publishes for each application, and the index typed or stepped to is the one derived and the one in the path.
/// Regression: The derivation took index 0 whatever the person chose, or the path shown and written into the vault's note named another index or purpose than the value came from.
/// Owner: app
#[test]
fn the_index_chosen_is_the_one_derived_and_shown() {
    let (s, fp) = session();
    let tv = TestView::device_on(Network::Mainnet);
    with_cx(&s, &tv, |cx| {
        for ((name, app, length, _), path) in CASES.iter().zip(PATHS) {
            let mut flow = Bip85::new();
            to_value(&mut flow, fp, *app, *length, cx);
            assert_eq!(
                fact(&flow, cx, EN.bip85_path).as_deref(),
                Some(path),
                "{name}"
            );
        }

        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 3, 64, cx);
        let at_zero = eye(&mut flow, cx).expect("a value");
        assert!(flow.open(Step::Index));
        for _ in 0..7 {
            let _ = flow.own(Own::Press(Press::Index(true)), cx);
        }
        assert!(flow.forward(cx).is_ok());
        assert_eq!(
            fact(&flow, cx, EN.bip85_path).as_deref(),
            Some("m/83696968'/128169'/64'/7'")
        );
        let at_seven = eye(&mut flow, cx).expect("a value");
        assert_ne!(at_seven, at_zero);
        assert_eq!(at_seven, keys_hex(&s, fp, 64, 7));
        assert_eq!(at_zero, keys_hex(&s, fp, 64, 0));
    });
}

/// Invariant: The index goes up to BIP-85's 2147483647; one past it leaves the Index step unanswered, so neither Enter, Continue nor the Value row of Your choices opens the value.
/// Regression: The step stayed answered after an edit made the index invalid, so the Value card opened on an index of 0.
/// Owner: app
#[test]
fn an_index_past_the_last_opens_no_value() {
    let (s, fp) = session();
    let tv = TestView::device_on(Network::Mainnet);
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 0, 24, cx);
        assert!(flow.open(Step::Index));
        for c in "2147483648".chars() {
            let _ = flow.own(Own::Key(Key::Char(c)), cx);
        }
        assert!(matches!(
            flow.onward(&cx.view),
            Onward::Refused(Refusal::BadIndex)
        ));
        assert!(flow.forward(cx).is_err());
        let _ = flow.own(Own::Key(Key::Enter), cx);
        let _ = flow.open(Step::Value);
        assert_eq!(flow.at, Step::Index);

        for key in [Key::Backspace, Key::Char('7'), Key::Enter] {
            let _ = flow.own(Own::Key(key), cx);
        }
        assert_eq!(flow.at, Step::Value);
        assert_eq!(flow.index(), Some(2_147_483_647));
    });
}

/// Invariant: What Save puts into the vault is the value itself with where it came from: a password as an entry, words as a key, anything else as a note; the child seed mark names the parent, the length and the index and is written only when the person answers Yes, and the made-online mark only for a key made online.
/// Regression: Words were recorded as a child seed of their parent after No, or of another index; a note went without its path or its value; or the mark of a key made online was dropped (main ef67367d4).
/// Owner: app
#[test]
fn save_puts_the_kind_and_marks_main_does() {
    let (s, fp) = session();
    let tv = with_vault();
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 4, 21, cx);
        let rec = put_record(seen(flow.own(Own::Press(Press::Save), cx)));
        assert_eq!(rec.kind, kind::ENTRY);
        assert_eq!(rec.field(field::PASSWORD), Some(CASES[6].3.as_bytes()));
        assert_eq!(rec.field(field::NOTES), Some(PATHS[6].as_bytes()));

        for ((_, app, length, value), path) in CASES[3..6].iter().zip(&PATHS[3..6]) {
            let mut flow = Bip85::new();
            to_value(&mut flow, fp, *app, *length, cx);
            let rec = put_record(seen(flow.own(Own::Press(Press::Save), cx)));
            assert_eq!(rec.kind, kind::NOTE);
            let note = core::str::from_utf8(rec.field(field::NOTE).expect("a note")).expect("text");
            assert!(note.lines().any(|l| l == *value) && note.lines().any(|l| l == *path));
        }

        for (answer, child) in [(false, false), (true, true)] {
            let mut flow = Bip85::new();
            to_value(&mut flow, fp, 0, 12, cx);
            if child {
                let _ = flow.own(Own::Press(Press::Index(true)), cx);
            }
            let asked = seen(flow.own(Own::Press(Press::Save), cx));
            assert!(asked.changes.is_empty(), "words ask before they are put");
            let rec = put_record(seen(flow.own(Own::Press(Press::Record(answer)), cx)));
            assert_eq!(rec.kind, kind::KEY);
            let of = rec
                .field(field::KEY_CHILD)
                .map(faraday_vault::child::child_of);
            let own = Some(faraday_vault::child::ChildOf {
                parent: fp,
                language: 0,
                words: 12,
                index: 1,
            });
            assert_eq!(of, child.then_some(own));
            if !child {
                let words = CASES[0].3;
                let m = faraday_keys::words::parse(test_compute(), Language::English, words)
                    .expect("the published words");
                let payload = records::words_payload(&m);
                assert_eq!(rec.field(field::KEY), Some(&payload[..]));
            }
            assert!(!records::is_made_online(&rec));
        }
    });
    let (online, fp) = session_made_online();
    with_cx(&online, &tv, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 0, 12, cx);
        let _ = flow.own(Own::Press(Press::Save), cx);
        let rec = put_record(seen(flow.own(Own::Press(Press::Record(false)), cx)));
        assert!(records::is_made_online(&rec));
    });
}

/// Invariant: The vault's answer to a Save is said of the value that was saved: in the vault by its application, key and index, or the vault's own reason; an answer that comes after the value was edited says nothing.
/// Regression: Every refusal was said as no vault open, so a full vault read as one never opened; or a late answer named the value edited since.
/// Owner: app
#[test]
fn the_vaults_answer_is_said_of_the_value_saved() {
    let (s, fp) = session();
    let tv = with_vault();
    with_cx(&s, &tv, |cx| {
        let answered = |done: Result<(), PutRefusal>, edited: bool| {
            let mut flow = Bip85::new();
            to_value(&mut flow, fp, 3, 64, cx);
            let mut fx = seen(flow.own(Own::Press(Press::Save), cx));
            let (_, reply) = changed(fx.changes.remove(0));
            if edited {
                let _ = flow.own(Own::Press(Press::Index(true)), cx);
            }
            let msg = reply(Done::Vaults(vaults::Done::Put(done))).0;
            let Msg::Own(own) = msg else {
                panic!("the answer is the flow's own message");
            };
            says(&seen(flow.own(own, cx)).notes)
        };
        let label = faraday_present::vault_put::vault_label(&cx.view);
        assert!(label.is_some());
        assert_eq!(
            answered(Ok(()), false),
            [expected(&Toast::InVault(App::Hex, Some(fp), 0))]
        );
        assert_eq!(
            answered(Err(PutRefusal::Holds), false),
            [expected(&Toast::Refused(PutRefusal::Holds, label))]
        );
        assert_eq!(
            answered(Err(PutRefusal::NoVault), false),
            [expected(&Toast::NoVault)]
        );
        assert!(answered(Ok(()), true).is_empty());
        assert!(answered(Err(PutRefusal::NoRoom), true).is_empty());
    });
}

/// Invariant: Load as a key is drawn for child words only and asks "Record it as a child seed?" first; the answer sends the session one change naming the key, the word count, the index and the answer, with no words in it.
/// Regression: Load went to the session unasked, sent the wrong index or word count, or was drawn for a password.
/// Owner: app
#[test]
fn load_as_a_key_asks_then_sends_the_child_to_the_session() {
    let (s, fp) = session();
    let tv = TestView::device_on(Network::Mainnet).with_selftest_passed();
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 4, 21, cx);
        assert_eq!(drawn(&flow, cx, EN.bip85_load_as_a_key), None);

        for record in [false, true] {
            let mut flow = Bip85::new();
            to_value(&mut flow, fp, 0, 18, cx);
            assert_eq!(drawn(&flow, cx, EN.bip85_load_as_a_key), Some(Drawn::Live));
            let _ = flow.own(Own::Press(Press::Index(true)), cx);
            let asked = seen(flow.own(Own::Press(Press::Load), cx));
            assert!(asked.changes.is_empty(), "the answer comes first");
            assert_eq!(flow.asking, Some(crate::To::Load));
            let mut sent = seen(flow.own(Own::Press(Press::Record(record)), cx));
            assert_eq!(sent.changes.len(), 1);
            match changed(sent.changes.remove(0)).0 {
                AnyChange::Session(session::Change::AddChild(add)) => {
                    assert_eq!(add.parent, Fingerprint(fp));
                    assert_eq!((add.words, add.index, add.record), (18, 1, record));
                }
                _ => panic!("a child added as a key"),
            }
        }
    });
}

/// Invariant: "Record it as a child seed?" is answered only for the value it was asked of: once the value is edited, Back is pressed, the page is hidden or left, its answer saves and loads nothing.
/// Regression: The question stayed after an edit, so Yes recorded or loaded the child of another index than the one asked about.
/// Owner: app
#[test]
fn a_question_left_behind_saves_and_loads_nothing() {
    let (s, fp) = session();
    let tv = with_vault();
    type Away = fn(&mut Bip85, &Ctx<'_>);
    let ways: [Away; 4] = [
        |flow, cx| drop(flow.own(Own::Press(Press::Index(true)), cx)),
        |flow, _| {
            let _ = flow.back();
        },
        |flow, cx| drop(flow.notice(&Notice::Hide, cx)),
        |flow, cx| drop(flow.notice(&Notice::Left, cx)),
    ];
    with_cx(&s, &tv, |cx| {
        for ask in [Press::Save, Press::Load] {
            for away in ways {
                let mut flow = Bip85::new();
                to_value(&mut flow, fp, 0, 12, cx);
                let _ = flow.own(Own::Press(ask.clone()), cx);
                assert!(flow.asking.is_some());
                away(&mut flow, cx);
                let fx = seen(flow.own(Own::Press(Press::Record(true)), cx));
                assert!(fx.changes.is_empty());
            }
        }
    });
}

/// Invariant: Load as a key is refused at the press before the self-test has passed, before "Record it as a child seed?" is asked; with a stick in it is offered, and the device's Pull sheet holds the press until the stick is out.
/// Regression: The question was asked and the session refused only after the answer, so a person answered for a key that could not load; or Load with a stick in was a refusal where FLOWS opens the Pull sheet.
/// Owner: app
#[test]
fn load_as_a_key_is_refused_before_the_self_test_and_offered_with_a_stick_in() {
    let (s, fp) = session();
    let before = TestView::device_on(Network::Mainnet);
    let stick = TestView::device_on(Network::Mainnet)
        .with_selftest_passed()
        .with_stick_attached();
    with_cx(&s, &before, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 0, 12, cx);
        assert_eq!(
            drawn(&flow, cx, EN.bip85_load_as_a_key),
            Some(Drawn::Refused)
        );
        assert!(matches!(
            flow.refuses(&Own::Press(Press::Load), &cx.view),
            Some(Refusal::SelfTest)
        ));
    });
    with_cx(&s, &stick, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 0, 12, cx);
        assert_ne!(
            drawn(&flow, cx, EN.bip85_load_as_a_key),
            Some(Drawn::Refused)
        );
        assert!(crate::loads_a_key(&faraday_kernel::FlowMsg::Own(
            Own::Press(Press::Load)
        )));
    });
}

/// Invariant: The session's answer to Load as a key is that of the child asked for: a refusal is said, a key loaded has its offers, Make a wallet begun on that key and Explore set on it by its place (the second of two here), which go once the key is taken out; after an edit neither answer says or offers anything.
/// Regression: The offers were of the parent or of the first key, or a late answer offered a key for a child since edited.
/// Owner: app
#[test]
fn the_sessions_answer_to_load_is_that_childs() {
    let seeds = faraday_app_test::test_seeds();
    let view = || TestView::device_on(Network::Mainnet).with_selftest_passed();
    // The second key stands for the child the session made.
    let tv = view().with_key(seeds[0]).with_key(seeds[1]);
    let cx = tv.ctx();
    let keys = cx.view.session.keys();
    let fp = |i: usize| keys.info(i).expect("a key").fingerprint.0;
    let child = cx.view.session.key_ids()[1];
    let answered = |done: Result<KeyId, faraday_keys::Refusal>, edited: bool| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp(0), 0, 12, &cx);
        let _ = flow.own(Own::Press(Press::Load), &cx);
        let mut fx = seen(flow.own(Own::Press(Press::Record(false)), &cx));
        let (_, reply) = changed(fx.changes.remove(0));
        if edited {
            let _ = flow.own(Own::Press(Press::Index(true)), &cx);
        }
        let msg = reply(Done::Session(session::Done::AddChild(done))).0;
        let Msg::Own(own) = msg else {
            panic!("the answer is the flow's own message");
        };
        let notes = seen(flow.own(own, &cx)).notes;
        (flow, notes)
    };
    let offers = |flow: &mut Bip85| {
        let mut outs = seen(flow.own(Own::Press(Press::Wallet), &cx)).outs;
        outs.extend(seen(flow.own(Own::Press(Press::Explore), &cx)).outs);
        outs
    };
    let no = || Err(faraday_keys::Refusal::Moving);
    let (mut flow, notes) = answered(no(), false);
    assert_eq!(
        says(&notes),
        [expected(&Toast::NotAdded(faraday_keys::Refusal::Moving))]
    );
    assert!(offers(&mut flow).is_empty());
    let (mut flow, notes) = answered(no(), true);
    assert!(notes.is_empty() && offers(&mut flow).is_empty());
    let (mut flow, _) = answered(Ok(child), true);
    assert!(offers(&mut flow).is_empty());

    let (mut flow, _) = answered(Ok(child), false);
    assert!(matches!(
        offers(&mut flow).as_slice(),
        [Out::MakeWallet(f), Out::Explore(1), Out::Go(faraday_kernel::Tool::Explore)] if *f == fp(1)
    ));
    let without = view().with_key(seeds[0]);
    let any = Changed::Settings(faraday_kernel::settings::Changed::Choices);
    let _ = flow.notice(&Notice::Shared(&any), &without.ctx());
    assert!(offers(&mut flow).is_empty());
}

/// Invariant: A Save the vault refuses for want of memory names both figures: it asks what this computer has free, then toasts what the record needs and what is free, in MiB; an answer to an older ask toasts nothing.
/// Regression: The toast said only "Memory is short", with neither the need nor the free figure, so the person could not tell how much to free.
/// Owner: app
#[test]
fn a_save_refused_for_memory_names_the_need_and_the_free_figure() {
    let (s, fp) = session();
    let tv = with_vault();
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 3, 64, cx);
        let ticket = flow.ticket;
        let mut fx = seen(flow.own(Own::Put(ticket, Err(PutRefusal::Short(300))), cx));
        assert!(fx.notes.is_empty(), "the toast waits for the free figure");
        assert_eq!(fx.asks.len(), 1, "what is free is asked");
        let ask = fx.asks.remove(0);
        let msg = faraday_app_test::answer(ask, faraday_port::Answer::Memory(Some(2048)));
        let faraday_kernel::FlowMsg::Own(own) = msg else {
            panic!("the answer is the flow's own message");
        };
        let fx = seen(flow.own(own, cx));
        assert_eq!(says(&fx.notes), [expected(&Toast::Short(300, Some(2048)))]);
        let late = seen(flow.own(Own::Memory((ticket.wrapping_sub(1), 300), Some(2048)), cx));
        assert!(
            late.notes.is_empty(),
            "an older ask's answer toasts nothing"
        );
    });
}

/// What Save as a file offered the Secret out sheet, or none.
fn filed(flow: &mut Bip85, cx: &Ctx<'_>) -> Option<faraday_kernel::SecretOut> {
    let mut fx = seen(flow.own(Own::Press(Press::File), cx));
    match fx.outs.pop() {
        Some(Out::Secret(out)) if fx.outs.is_empty() => Some(*out),
        _ => None,
    }
}

/// Invariant: Save as a file offers the value to the Secret out sheet under `main`'s names: child words as a words file named by their own fingerprint and holding the words alone (nothing of the key they come from, F166), a password as a file named by nothing of the key or the index and holding itself alone (F172), any other value named by the key, the application and the index with its path; the sheet offers no vault for it (the card's Save does).
/// Regression: A child seed's file named its parent or held its path, so the file told whose child it was; a password file named its key; or the sheet put child words into the vault as a plain note, past "Record it as a child seed?".
/// Owner: app
#[test]
fn save_as_a_file_offers_the_value_under_mains_names() {
    let (s, fp) = session();
    let tv = TestView::device_on(Network::Mainnet);
    with_cx(&s, &tv, |cx| {
        let parent = faraday_keys::fp_text(Fingerprint(fp));
        let parent = parent.as_str().to_ascii_lowercase();
        for (name, app, length, value) in CASES {
            let mut flow = Bip85::new();
            to_value(&mut flow, fp, *app, *length, cx);
            let out = filed(&mut flow, cx).unwrap_or_else(|| panic!("{name}: offered"));
            let file = core::str::from_utf8(&out.bytes.expose()[..]).expect("text");
            assert!(matches!(out.keep, faraday_kernel::Keep::None), "{name}");
            match app {
                0 => {
                    let own =
                        faraday_keys::identity::fingerprint_of_words(test_compute(), value, "")
                            .expect("words");
                    let own = faraday_keys::fp_text(own).as_str().to_ascii_lowercase();
                    assert_eq!(out.name.as_str(), format!("{own}-words.txt"), "{name}");
                    assert_eq!(file, format!("{value}\n"), "{name}");
                }
                4 | 5 => {
                    assert_eq!(out.name.as_str(), "password.txt", "{name}");
                    assert_eq!(file, format!("{value}\n"), "{name}");
                }
                _ => {
                    assert!(out.name.as_str().starts_with(&format!("bip85-{parent}-")));
                    assert!(out.name.as_str().ends_with("-0.txt"), "{name}");
                    assert_eq!(
                        file,
                        format!("{}\n{value}\n", flow.path().as_str()),
                        "{name}"
                    );
                }
            }
        }
    });
}

/// Invariant: With no key chosen, the only loaded key is the key and the flow stands on Application, both when the flow starts and when a key comes in after (the scope is built before any key is loaded); with two keys it stands on the Key card, a key taken by itself is given up when a second comes in before any press, and a key chosen is never changed by a key coming in.
/// Regression: The flow opened on the Key card with one key loaded, because its start ran when the scope was built and no key was loaded then; or, picking the first key loaded, it opened on that key with two loaded.
/// Owner: app
#[test]
fn the_only_loaded_key_is_the_key() {
    let tv = TestView::device_on(Network::Mainnet);
    let any = Changed::Settings(faraday_kernel::settings::Changed::Choices);
    let none = Session {
        keys: Keys::on(Network::Mainnet, true),
    };
    let (one, fp) = session();
    let mut flow = with_cx(&none, &tv, |cx| {
        let (flow, _) = <Bip85 as StepFlow>::start(&mut faraday_kernel::Carried::empty(), cx);
        assert_eq!((flow.key, flow.at), (None, Step::Key));
        flow
    });
    with_cx(&one, &tv, |cx| {
        let _ = flow.notice(&faraday_kernel::Notice::Shared(&any), cx);
        assert_eq!((flow.key, flow.at), (Some(fp), Step::App));
        let (started, _) = <Bip85 as StepFlow>::start(&mut faraday_kernel::Carried::empty(), cx);
        assert_eq!((started.key, started.at), (Some(fp), Step::App));
    });
    let (mut two, _) = session();
    two.keys
        .add_xprv(test_compute(), CASES[4].3, "other")
        .expect("the vector's child xprv loads");
    with_cx(&two, &tv, |cx| {
        let mut fresh = Bip85::new();
        let _ = fresh.notice(&faraday_kernel::Notice::Shared(&any), cx);
        assert_eq!((fresh.key, fresh.at), (None, Step::Key));
        // The key taken by itself is given up when a second comes in before any press.
        let _ = flow.notice(&faraday_kernel::Notice::Shared(&any), cx);
        assert_eq!(
            (flow.key, flow.at),
            (None, Step::Key),
            "two keys: the Key card"
        );
    });
    with_cx(&one, &tv, |cx| {
        let mut flow = Bip85::new();
        flow.key = Some([1, 2, 3, 4]);
        let _ = flow.notice(&faraday_kernel::Notice::Shared(&any), cx);
        assert_eq!(flow.key, Some([1, 2, 3, 4]), "a chosen key stays");
    });
}

/// Invariant: A key brought in by Add a key is the parent where the person was choosing one; from a later step the parent stays the one chosen, and a child shown is hidden either way.
/// Regression: Adding a key from the Value card changed the parent under the application and index chosen, so the next child was another key's.
/// Owner: app
#[test]
fn a_key_added_is_the_parent_only_where_one_is_chosen() {
    let (s, fp) = session();
    let tv = TestView::device_on(Network::Mainnet);
    let new = [1, 2, 3, 4];
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        let _ = flow.own(Own::Took(new), cx);
        assert_eq!(flow.key(), Some(new));
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 0, 24, cx);
        assert!(eye(&mut flow, cx).is_some());
        let _ = flow.own(Own::Took(new), cx);
        assert_eq!(flow.key(), Some(fp));
        assert!(!flow.shown());
    });
}

/// Invariant: The press that shows the child works the derivation out once, for the device check's answer: the card on the Value step, the eye's ask, a note of the time and every redraw work nothing out, and the answer derives the one child (KeyDerive, once) that the drawing then lends.
/// Regression: The child was derived on every frame or every message while it was shown, or again on each part of the press, so a shown secret cost the Pi a derivation a frame.
/// Owner: app
#[test]
fn showing_the_child_derives_it_once_for_the_press() {
    use faraday_crypto::work::Work;
    use faraday_kernel::FactsChanged;
    let (s, fp) = session();
    let tv = TestView::device_on(Network::Mainnet);
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 0, 24, cx);
        faraday_app_test::forget_counts();
        let gate = eye_asked(&mut flow, cx).unwrap_or_else(|| panic!("the eye asks"));
        let _ = flow.notice(&Notice::Facts(FactsChanged::Time), cx);
        assert_eq!(
            faraday_app_test::counted(),
            [],
            "asking the eye works nothing out"
        );
        answer(&mut flow, gate, cx);
        assert_eq!(faraday_app_test::counted(), [Work::KeyDerive]);
        assert!(drawn_open(&flow, cx).is_some());
        faraday_app_test::forget_counts();
        let _ = flow.notice(&Notice::Facts(FactsChanged::Time), cx);
        assert!(drawn_open(&flow, cx).is_some());
        assert_eq!(
            faraday_app_test::counted(),
            [],
            "a shown child costs nothing again"
        );
    });
}
