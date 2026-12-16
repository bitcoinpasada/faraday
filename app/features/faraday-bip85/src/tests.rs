//! Child keys' rules: what the flow derives for the published vectors, what an index takes, and
//! when the value is gone.

use faraday_app_test::{TestView, changed, seen, test_compute, with_show};
use faraday_bip::keys::{Fingerprint, Network};
use faraday_kernel::reveal::Answer as Cleared;
use faraday_kernel::session::{self, FileView, KeyView, WaitingItem, WalletView};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::vaults::{self, Change as VaultChange};
use faraday_kernel::{AtLock, Ctx, Edits, Gate, KeyId, Line, Onward, StepFlow, WalletId, Worded};
use faraday_keys::Keys;
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::event::Key;
use faraday_present::ShowFlow;
use faraday_strings::EN;
use faraday_vault::Record;
use faraday_vault::records::{self, field, kind};

use crate::{App, Bip85, Out, Own, Press, Refusal, Step, Toast};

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

/// BIP-85's published child extended private key, a key of its own.
fn xprv_case() -> &'static str {
    CASES
        .iter()
        .find(|c| c.0 == "xprv")
        .map(|c| c.3)
        .expect("the xprv vector")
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

/// Invariant: The index takes ASCII digits only, at most ten of them, a lone zero replaced by the first digit, and Next is refused for a number past the published maximum.
/// Regression: A letter or an eleventh digit was taken, or an index past 2147483647 went on to a derivation.
/// Owner: app
#[test]
fn the_index_takes_digits_and_the_published_maximum() {
    let (s, fp) = session();
    let tv = TestView::device_on(Network::Mainnet);
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 0, 24, cx);
        let _ = flow.open(Step::Index);
        for c in ['a', '-', '5', '0', '7'] {
            let _ = flow.own(Own::Key(Key::Char(c)), cx);
        }
        assert_eq!(flow.index.as_str(), "507");
        for c in "12345678901".chars() {
            let _ = flow.own(Own::Key(Key::Char(c)), cx);
        }
        assert_eq!(flow.index.len(), 10);
        assert!(matches!(flow.forward(cx), Err(Refusal::BadIndex)));
        flow.index = faraday_port::Text::of("2147483647");
        assert!(flow.forward(cx).is_ok());
    });
}

/// Invariant: In Practice no value is derived: the eye is refused and nothing shows.
/// Regression: Practice derived a child from a sample key.
/// Owner: app
#[test]
fn practice_derives_nothing() {
    let (s, fp) = session();
    let tv = TestView::demo();
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        flow.key = Some(fp);
        flow.at = Step::Value;
        assert!(matches!(
            flow.refuses(&Own::Press(Press::Show), &cx.view),
            Some(Refusal::Practice)
        ));
        assert!(eye(&mut flow, cx).is_none());
    });
}

/// Invariant: A value shown is gone when its card is left, when the screen is left, when an edit changes what it is and at a lock, and an answer of the device check that comes after an edit shows nothing.
/// Regression: A child stayed in the state after Back, Left or a lock, or a late device-check answer showed a value for an index since changed.
/// Owner: app
#[test]
fn a_shown_child_goes_and_a_late_answer_shows_nothing() {
    let (s, fp) = session();
    let tv = TestView::device_on(Network::Mainnet);
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 0, 24, cx);
        assert!(eye(&mut flow, cx).is_some());
        assert!(flow.holds().typed);
        flow.back();
        flow.hide();
        assert!(!flow.shown());

        to_value(&mut flow, fp, 0, 24, cx);
        assert!(eye(&mut flow, cx).is_some());
        let _ = faraday_app_test::left(&mut flow, cx);
        assert!(!flow.shown());

        to_value(&mut flow, fp, 0, 24, cx);
        assert!(eye(&mut flow, cx).is_some());
        flow.at_lock();
        assert!(!flow.shown());
        assert!(!flow.holds().any());

        // The check is asked, the index changes, and the old answer comes.
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 0, 24, cx);
        let fx = seen(flow.own(Own::Press(Press::Show), cx));
        let Some(Out::Reveal(gate)) = fx.outs.into_iter().next() else {
            panic!("the eye asks the device check");
        };
        let _ = flow.own(Own::Press(Press::Index(true)), cx);
        let _ = flow.own(Own::Reveal(Cleared::cleared(gate)), cx);
        assert!(!flow.shown());
        assert_eq!(drawn_open(&flow, cx), None);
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

/// Invariant: A typed index BIP-85 does not take leaves the Index step unanswered, so the Value card cannot be opened from Your choices, and Enter on the Index card continues as Next does.
/// Regression: The Index step stayed answered after an edit made the index invalid, so the Value card opened on an index of 0, and Enter did nothing against the card's line "Enter continues".
/// Owner: app
#[test]
fn an_invalid_index_does_not_open_the_value_card_and_enter_continues() {
    let (s, fp) = session();
    let tv = TestView::device_on(Network::Mainnet);
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 0, 24, cx);
        assert!(flow.open(Step::Index));
        assert_eq!(flow.at, Step::Index);
        for c in "5555555555".chars() {
            let _ = flow.own(Own::Key(Key::Char(c)), cx);
        }
        assert!(flow.index().is_none());
        assert!(matches!(
            flow.onward(&cx.view),
            Onward::Refused(Refusal::BadIndex)
        ));
        let _ = flow.open(Step::Value);
        assert_eq!(flow.at, Step::Index, "the Value row opens nothing");
        let _ = flow.own(Own::Key(Key::Enter), cx);
        assert_eq!(flow.at, Step::Index, "Enter is refused as Next is");

        let _ = flow.own(Own::Key(Key::Backspace), cx);
        assert_eq!(flow.index.as_str(), "555555555");
        let _ = flow.own(Own::Key(Key::Enter), cx);
        assert_eq!(flow.at, Step::Value);
    });
}

/// Invariant: The Key step draws no Continue (picking a key goes on) and a Continue with no key is refused by the flow; with no vault open the way to one stands in Save's place, live, and Save is not drawn; with one open Save is live and names the vault.
/// Regression: Next went on with no key, or Save was drawn refused beside the way with no vault open, or its label read "Save into {}" with the placeholder unfilled.
/// Owner: app
#[test]
fn the_key_is_needed_and_save_names_the_open_vault() {
    let (s, fp) = session();
    let tv = TestView::device_on(Network::Mainnet);
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        // The Key step is one choice: picking a key goes on by itself, so it draws no Continue.
        assert!(matches!(flow.onward(&cx.view), Onward::Hidden));
        assert!(matches!(flow.forward(cx), Err(Refusal::NoKey)));
        to_value(&mut flow, fp, 0, 12, cx);
        assert_eq!(drawn(&flow, cx, EN.vaults_make_a_vault), Some(Drawn::Live));
        assert_eq!(drawn(&flow, cx, "Save into Vault"), None);
    });
    let tv = with_vault();
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 0, 12, cx);
        assert_eq!(drawn(&flow, cx, "Save into Test vault"), Some(Drawn::Live));
    });
}

/// Invariant: What Save puts into the vault is a password as an entry, words as a key, anything else as a note; the child seed mark is written only when the person answers Yes, and the made-online mark only for a key made online.
/// Regression: Words were recorded as a child seed of their parent after No, a kind took another kind's arm, or the mark of a key made online was dropped (main ef67367d4).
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

        for app in [3u8, 1] {
            let mut flow = Bip85::new();
            to_value(&mut flow, fp, app, if app == 3 { 64 } else { 0 }, cx);
            let rec = put_record(seen(flow.own(Own::Press(Press::Save), cx)));
            assert_eq!(rec.kind, kind::NOTE);
        }

        for (answer, child) in [(false, false), (true, true)] {
            let mut flow = Bip85::new();
            to_value(&mut flow, fp, 0, 12, cx);
            let asked = seen(flow.own(Own::Press(Press::Save), cx));
            assert!(asked.changes.is_empty(), "words ask before they are put");
            let rec = put_record(seen(flow.own(Own::Press(Press::Record(answer)), cx)));
            assert_eq!(rec.kind, kind::KEY);
            assert_eq!(rec.field(field::KEY_CHILD).is_some(), child);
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

/// Invariant: A saved value's toast says its title is in the vault, and an answer of the vault that is not of the live ask says nothing.
/// Regression: The toast carried no title, or an answer to a value since edited toasted the new value.
/// Owner: app
#[test]
fn the_toast_names_the_value_that_was_saved() {
    let (s, fp) = session();
    let tv = with_vault();
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 3, 64, cx);
        let ticket = flow.ticket;
        assert!(
            seen(flow.own(Own::Put(ticket, Ok(())), cx)).notes.len() == 1,
            "the live ask is toasted"
        );
        assert!(
            seen(flow.own(Own::Put(ticket.wrapping_sub(1), Ok(())), cx))
                .notes
                .is_empty()
        );
        with_show(
            |show| match Toast::InVault(App::Hex, Some(fp), 7).words(show) {
                Line::Filled(t) => {
                    assert!(t.as_str().contains("index 7"), "{}", t.as_str());
                    assert!(t.as_str().contains(EN.bip85_app_hex), "{}", t.as_str());
                    assert!(t.as_str().ends_with("is in the vault"), "{}", t.as_str());
                }
                Line::Fixed(_) => panic!("a toast that names its value"),
            },
        );
    });
}

/// Invariant: A Save the vault refuses says why in the words the vault gives everywhere: a full vault that it holds no more, and a vault that holds the key, by its name, that it already holds it; neither says no vault is open.
/// Regression: Every refusal of the vault's Put toasted "No vault is open" (the live `Own::Put` path drew it for a full vault), so a full vault or a key already held read as a vault never opened.
/// Owner: app
#[test]
fn a_save_the_vault_refuses_says_why_in_the_vaults_words() {
    use faraday_kernel::vaults::PutRefusal;
    let (s, fp) = session();
    let tv = with_vault();
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 3, 64, cx);
        let ticket = flow.ticket;
        let said = |why: PutRefusal| {
            with_show(
                |show| match crate::update::put_refused(why, &cx.view).words(show) {
                    Line::Fixed(t) => t.to_owned(),
                    Line::Filled(t) => t.as_str().to_owned(),
                },
            )
        };
        assert_eq!(said(PutRefusal::NoRoom), EN.vaults_slot_too_small);
        assert_eq!(
            said(PutRefusal::Holds),
            faraday_port::Text::fill(EN.vault_holds_key, &[&faraday_port::Text::of("Test vault")])
                .as_str()
        );
        assert_eq!(said(PutRefusal::Unwritable), EN.vaults_cannot_write);
        assert_eq!(
            said(PutRefusal::Short(300)),
            faraday_port::Text::fill(EN.vault_error_memory, &[&faraday_port::Text::num(300)])
                .as_str()
        );
        assert_eq!(said(PutRefusal::NoVault), EN.bip85_no_vault_is_open);
        let fx = seen(flow.own(Own::Put(ticket, Err(PutRefusal::NoRoom)), cx));
        assert_eq!(fx.notes.len(), 1, "the live ask's refusal is toasted");
        let drawn = with_show(|show| match fx.notes[0].words(show) {
            Line::Fixed(t) => t.to_owned(),
            Line::Filled(t) => t.as_str().to_owned(),
        });
        assert_eq!(drawn, EN.vaults_slot_too_small);
    });
}

/// Invariant: Load as a key is drawn for child words only and asks "Record it as a child seed?" first; the answer sends the session one change naming the key, the word count, the index and the answer, with no words in it, and Practice refuses it.
/// Regression: Load went to the session unasked, sent the wrong index or word count, was drawn for a password, or worked in Practice.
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
    let practice = TestView::demo();
    with_cx(&s, &practice, |cx| {
        let mut flow = Bip85::new();
        flow.key = Some(fp);
        flow.at = Step::Value;
        assert_eq!(
            drawn(&flow, cx, EN.bip85_load_as_a_key),
            Some(Drawn::Refused)
        );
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

/// Invariant: The session's answer to Load as a key toasts the key added when it carries the live ticket, and an answer of an older ask says nothing.
/// Regression: A late answer toasted a key for a child since edited, or the answer was never worded.
/// Owner: app
#[test]
fn the_sessions_answer_to_load_is_toasted_once_for_the_live_ticket() {
    let (s, fp) = session();
    let tv = TestView::device_on(Network::Mainnet).with_selftest_passed();
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        to_value(&mut flow, fp, 0, 12, cx);
        let live = flow.ticket;
        let stale = seen(flow.own(
            Own::Loaded(
                live.wrapping_sub(1),
                Err(faraday_keys::Refusal::Words(faraday_port::Text::new())),
            ),
            cx,
        ));
        assert!(stale.notes.is_empty());
        let now = seen(flow.own(
            Own::Loaded(
                live,
                Err(faraday_keys::Refusal::Words(faraday_port::Text::new())),
            ),
            cx,
        ));
        assert_eq!(now.notes.len(), 1);
    });
}

/// Invariant: A Save the vault refuses for want of memory names both figures: it asks what this computer has free, then toasts what the record needs and what is free, in MiB; an answer to an older ask toasts nothing.
/// Regression: The toast said only "Memory is short", with neither the need nor the free figure, so the person could not tell how much to free.
/// Owner: app
#[test]
fn a_save_refused_for_memory_names_the_need_and_the_free_figure() {
    use faraday_kernel::vaults::PutRefusal;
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
        assert_eq!(
            fx.notes.len(),
            1,
            "the refusal is toasted once the figure is in"
        );
        let drawn = with_show(|show| match fx.notes[0].words(show) {
            Line::Fixed(t) => t.to_owned(),
            Line::Filled(t) => t.as_str().to_owned(),
        });
        let need = faraday_port::Text::fill(EN.vaults_mib, &[&faraday_port::Text::num(300)]);
        let free = faraday_port::Text::fill(EN.vaults_gib, &[&faraday_port::Text::num(2)]);
        assert_eq!(
            drawn,
            faraday_port::Text::fill(EN.vaults_needs_this_computer, &[&need, &free]).as_str()
        );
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

/// Invariant: Save as a file offers the value to the Secret out sheet under `main`'s names: child words as a words file named by their own fingerprint and holding the words alone (nothing of the key they come from, F166), a password as a file named by nothing of the key or the index and holding itself alone (F172), any other value named by the key, the application and the index with its path; the sheet offers no vault for it (the card's Save does), and Practice refuses it.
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
    let practice = TestView::demo();
    with_cx(&s, &practice, |cx| {
        let mut flow = Bip85::new();
        flow.key = Some(fp);
        flow.at = Step::Value;
        assert!(matches!(
            flow.refuses(&Own::Press(Press::File), &cx.view),
            Some(Refusal::Practice)
        ));
        assert!(filed(&mut flow, cx).is_none());
    });
}

/// Invariant: With no key chosen, the only loaded key is the key and the flow stands on Application, both when the flow starts and when a key comes in after (the scope is built before any key is loaded); with two keys it stands on the Key card, a key taken by itself is given up when a second comes in before any press, and a key chosen is never changed by a key coming in.
/// Regression: The flow opened on the Key card with one key loaded, because its start ran when the scope was built and no key was loaded then; or, picking the first key loaded, it opened on that key with two loaded.
/// Owner: app
#[test]
fn the_only_loaded_key_is_the_key() {
    use faraday_kernel::shared::Changed;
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

/// Invariant: Once child words are loaded as a key, Make a wallet asks for a wallet begun on that key and Explore for Explore set on that key, by its place in the session (the second of two here); with nothing loaded neither asks anything.
/// Regression: Make a wallet opened Make a new wallet with no key chosen, or Explore opened on whatever key it stood on before.
/// Owner: app
#[test]
fn the_loaded_keys_offers_ask_for_that_key() {
    // Two keys: the loaded one is the second, so a place taken for the first fails.
    let (mut s, _) = session();
    let fp = s
        .keys
        .add_xprv(test_compute(), xprv_case(), "child")
        .expect("the published child xprv loads")
        .0;
    let tv = TestView::device_on(Network::Mainnet);
    with_cx(&s, &tv, |cx| {
        let mut flow = Bip85::new();
        assert!(
            seen(flow.own(Own::Press(Press::Wallet), cx))
                .outs
                .is_empty(),
            "nothing loaded"
        );
        assert!(
            seen(flow.own(Own::Press(Press::Explore), cx))
                .outs
                .is_empty()
        );
        flow.loaded = Some(fp);
        let outs = seen(flow.own(Own::Press(Press::Wallet), cx)).outs;
        assert!(
            matches!(outs.as_slice(), [Out::MakeWallet(f)] if *f == fp),
            "a wallet begun on the loaded key"
        );
        let outs = seen(flow.own(Own::Press(Press::Explore), cx)).outs;
        assert!(
            matches!(
                outs.as_slice(),
                [Out::Explore(1), Out::Go(faraday_kernel::Tool::Explore)]
            ),
            "Explore set on the loaded key"
        );
    });
}

/// Invariant: The press that shows the child works the derivation out once, for the device check's answer: the card on the Value step, the eye's ask, a note of the time and every redraw work nothing out, and the answer derives the one child (KeyDerive, once) that the drawing then lends.
/// Regression: The child was derived on every frame or every message while it was shown, or again on each part of the press, so a shown secret cost the Pi a derivation a frame.
/// Owner: app
#[test]
fn showing_the_child_derives_it_once_for_the_press() {
    use faraday_crypto::work::Work;
    use faraday_kernel::{FactsChanged, Notice};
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
