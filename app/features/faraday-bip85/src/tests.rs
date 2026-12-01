//! Child keys' rules: what the flow derives for the published vectors, what an index takes, and
//! when the value is gone.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::keys::Network;
use faraday_kernel::session::{self, FileView, KeyView, WaitingItem, WalletView};
use faraday_kernel::{AtLock, Ctx, Edits, KeyId, Notice, StepFlow, WalletId};
use faraday_keys::Keys;
use faraday_port::event::Key;

use crate::state::Child;
use crate::{Bip85, Out, Own, Press, Refusal, Step};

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
    let mut keys = Keys::on(Network::Mainnet);
    let fp = keys
        .add_xprv(test_compute(), master, "vectors")
        .expect("the published master loads");
    (Session { keys }, fp.0)
}

fn with_cx<R>(s: &Session, tv: &TestView, f: impl FnOnce(&Ctx<'_>) -> R) -> R {
    let mut cx = tv.ctx();
    cx.view.session = s;
    f(&cx)
}

/// What the eye shows for the flow as it stands: asks the device check, answers it, reads.
fn eye(flow: &mut Bip85, cx: &Ctx<'_>) -> Option<String> {
    let fx = seen(flow.own(Own::Press(Press::Show), cx));
    let gate = fx.outs.iter().find_map(|o| match o {
        Out::Reveal(g) => Some(*g),
        _ => None,
    })?;
    let _ = flow.own(Own::Cleared(gate), cx);
    match &flow.child {
        Child::Shown(v) => Some(v.as_str().to_owned()),
        Child::Hidden => None,
    }
}

fn to_value(flow: &mut Bip85, fp: [u8; 4], app: u8, length: usize, cx: &Ctx<'_>) {
    let _ = flow.own(Own::Press(Press::Pick(fp)), cx);
    assert!(flow.forward(cx).is_ok());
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
        let _ = flow.notice(&Notice::Left, cx);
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
        let _ = flow.own(Own::Cleared(gate), cx);
        assert!(!flow.shown());
    });
}
