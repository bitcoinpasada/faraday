//! Restore's Keys: a custom path the seeds' keys are taken at, and a cosigner's xpub typed.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{AtLock, FlowMsg, Onward, StepFlow, route, session};
use faraday_organisms::content::Block;
use faraday_port::event::Key;
use faraday_present::ShowFlow;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::tests::pick::pick_key;
use crate::tests::{
    ABANDON, DESCRIPTION, MULTI, ORDINARY, at_seeds, drawn, press, refusals, row_heads, say,
    started,
};
use crate::{Count, Own, Refusal, State, Step};

/// The first receive addresses of `wpkh` over the test phrase's key at m/0'/7, from Bitcoin Core
/// 31.1: `deriveaddresses` of `wpkh(tprv…/0h/7/0/*)` over [0,2], the master key from the phrase
/// by Python's standard library (PBKDF2 and HMAC-SHA512), on regtest, the HRP written `bc`.
const AT_CUSTOM: [&str; 3] = [
    "bc1quhdwdy2ycn7gx6wsvk64ja4qexjn0ae9sp9a4z",
    "bc1qp5gqmx7978gjedsxmul4npqpf3cw9q52624y3u",
    "bc1q074vjjzlvhldcptzyx90sn7c3ch3jq7wt8emgs",
];

/// The keys of [`DESCRIPTION`], at m/48'/0'/1'/2', and the addresses Bitcoin Core gives for it.
fn described_key(i: usize) -> String {
    DESCRIPTION
        .split([',', ')'])
        .filter(|p| p.starts_with('['))
        .nth(i)
        .expect("a key")
        .to_owned()
}

/// The seed's fingerprint, the session's one key.
fn only_key(tv: &TestView) -> faraday_bip::keys::Fingerprint {
    tv.ctx()
        .view
        .session
        .keys()
        .all()
        .map(|k| k.fingerprint)
        .next()
        .expect("the key is loaded")
}

/// The value of the card's fact row `label`, if it draws one.
fn fact(flow: &State, tv: &TestView, label: &str) -> Option<String> {
    tv.showing(|view, show| {
        ShowFlow::card(flow.inner(), view, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Fact {
                    label: l, value, ..
                } if l.as_str() == label => Some(value.as_str().to_owned()),
                _ => None,
            })
    })
}

/// What stands in place of Make the wallet.
fn onward(flow: &State, tv: &TestView) -> Onward<Refusal> {
    StepFlow::onward(flow.inner(), &tv.ctx().view)
}

/// The card's typed field: its label, its text and the line under it.
fn field(flow: &State, tv: &TestView) -> Option<(String, String, Option<String>)> {
    tv.showing(|view, show| {
        ShowFlow::card(flow.inner(), view, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Field(f) => Some((
                    f.label.map(|l| l.as_str().to_owned()).unwrap_or_default(),
                    f.text.as_str().to_owned(),
                    f.error.map(|e| e.as_str().to_owned()),
                )),
                _ => None,
            })
    })
}

/// The on-screen keyboard the card's typed field raises.
fn keyboard(flow: &State, tv: &TestView) -> Option<faraday_organisms::KeyKind> {
    tv.showing(|view, show| {
        ShowFlow::card(flow.inner(), view, show)
            .0
            .into_iter()
            .find_map(|b| match b {
                Block::Field(f) => Some(f.keys.kind()),
                _ => None,
            })
    })
}

/// `text` typed into the open field over what it holds.
fn typed(flow: &mut State, tv: &TestView, text: &str) {
    let _ = say(
        flow,
        tv,
        Own::Field(faraday_text_field::Msg::Fill(SecretText::of(text))),
    );
}

/// The wallet Make the wallet asks the session for: its first three receive addresses.
fn made(flow: &mut State, tv: &TestView) -> Vec<String> {
    let mut asked = seen(route::<crate::Restore>(flow, FlowMsg::Forward, &tv.ctx()));
    let change = asked
        .changes
        .pop()
        .expect("Make the wallet asks the session");
    let faraday_kernel::shared::AnyChange::Session(session::Change::AddWallet(add)) =
        faraday_app_test::changed(change).0
    else {
        panic!("the ask is a wallet added");
    };
    (0..3)
        .map(|i| {
            let a = add
                .policy
                .address_at(
                    tv.ctx().compute,
                    faraday_bip::keys::Network::Mainnet,
                    false,
                    i,
                )
                .expect("an address");
            format!("{a}")
        })
        .collect()
}

const CUSTOM_PATH: &str = "Custom path";
const CHANGE: &str = "Change";

/// Invariant: Keys' Custom path row shows the path the seeds' keys are taken at; its Change opens the typed field filled with that path on the path keyboard, and a path taken replaces the kind's standard path and the account for the wallet made: from the test phrase at m/0'/7, Make the wallet gives the addresses Bitcoin Core gives; the Account row then reads the path's account step (its third) with no stepper to change it, and a path with no third step has no Account row.
/// Regression: The path typed is shown and ignored, so the wallet is made at the kind's standard path and its addresses are not the ones the person had, or the account stepper still moves a path it no longer makes, or a path with no account step reads as account 0, or the path raises the text keyboard.
/// Owner: app
#[test]
fn a_custom_path_makes_the_wallet_at_it() {
    let tv = TestView::device().with_key(faraday_testkit::TestSeed {
        name: "abandon",
        words: ABANDON,
    });
    let fp = only_key(&tv);
    let mut flow = at_seeds(&tv);
    let _ = say(&mut flow, &tv, Own::Account(None));
    let _ = say(&mut flow, &tv, Own::Account(Some(Count::More)));
    assert_eq!(
        fact(&flow, &tv, CUSTOM_PATH).as_deref(),
        Some("m/84'/0'/1'")
    );
    let _ = press(&mut flow, &tv, CHANGE, 0);
    assert_eq!(
        field(&flow, &tv),
        Some((CUSTOM_PATH.to_owned(), "m/84'/0'/1'".to_owned(), None)),
        "the field opens on the path the keys are at"
    );
    assert_eq!(
        keyboard(&flow, &tv),
        Some(faraday_organisms::KeyKind::Path),
        "a path is typed on the path keyboard"
    );
    typed(&mut flow, &tv, "m/84'/0'/5'");
    let _ = press(&mut flow, &tv, "Use this path", 0);
    assert_eq!(fact(&flow, &tv, "Account").as_deref(), Some("5"));
    assert_eq!(
        drawn(&flow, &tv)
            .iter()
            .filter(|(l, _)| l == CHANGE)
            .count(),
        1,
        "the Account row offers no Change while a custom path is set"
    );
    let _ = press(&mut flow, &tv, CHANGE, 0);
    typed(&mut flow, &tv, " 0h / 7 ");
    let _ = press(&mut flow, &tv, "Use this path", 0);
    assert!(field(&flow, &tv).is_none(), "the field closes");
    assert_eq!(fact(&flow, &tv, CUSTOM_PATH).as_deref(), Some("m/0'/7"));
    assert_eq!(
        fact(&flow, &tv, "Account"),
        None,
        "a path with no third step has no account"
    );
    let _ = say(&mut flow, &tv, Own::Account(Some(Count::More)));
    assert_eq!(fact(&flow, &tv, "Account"), None);
    let _ = say(&mut flow, &tv, Own::Took(fp));
    assert_eq!(made(&mut flow, &tv), AT_CUSTOM);
}

/// Invariant: A custom path that is not one Restore takes (not a path, `m` alone, a step past 2^31-1, more than 16 steps, the most a wallet's key origin takes) stands in the row as typed, and Make the wallet is refused with "Type a derivation path" in its place and asks the session for nothing; one at the edge (2^31-1, 16 steps) is taken and Make the wallet asks the session for the wallet at it; Clear on the row goes back to the kind's standard path, the account and its Change.
/// Regression: A path that is none is taken as `m` or a guessed one, so a wallet is made at a path the person did not type, or Clear leaves the custom path in force.
/// Owner: app
#[test]
fn a_path_that_is_none_is_refused_in_place_of_make() {
    let tv = TestView::device().with_key(faraday_testkit::TestSeed {
        name: "abandon",
        words: ABANDON,
    });
    let fp = only_key(&tv);
    let mut flow = at_seeds(&tv);
    let _ = say(&mut flow, &tv, Own::Took(fp));
    let many = |n: usize| format!("m{}", "/1".repeat(n));
    for bad in [
        "m".to_owned(),
        "m/84'/x".to_owned(),
        "m/+5".to_owned(),
        "m/2147483648".to_owned(),
        many(17),
    ] {
        let _ = press(&mut flow, &tv, CHANGE, 1);
        typed(&mut flow, &tv, &bad);
        let _ = say(
            &mut flow,
            &tv,
            Own::Field(faraday_text_field::Msg::Key(Key::Enter)),
        );
        assert!(matches!(onward(&flow, &tv), Onward::Hidden), "{bad}");
        assert_eq!(
            refusals(&flow, &tv),
            [faraday_strings::EN.seeds_type_a_derivation],
            "{bad}"
        );
        assert_eq!(fact(&flow, &tv, CUSTOM_PATH).as_deref(), Some(bad.trim()));
        let refused = seen(route::<crate::Restore>(
            &mut flow,
            FlowMsg::Forward,
            &tv.ctx(),
        ));
        assert!(refused.changes.is_empty(), "{bad} makes no wallet");
        let _ = press(&mut flow, &tv, "Clear", 0);
        assert!(matches!(onward(&flow, &tv), Onward::Ready), "{bad}: Clear");
        assert_eq!(
            fact(&flow, &tv, CUSTOM_PATH).as_deref(),
            Some("m/84'/0'/0'")
        );
    }
    for good in ["m/2147483647'".to_owned(), many(16)] {
        let _ = press(&mut flow, &tv, CHANGE, 1);
        typed(&mut flow, &tv, &good);
        let _ = press(&mut flow, &tv, "Use this path", 0);
        assert!(matches!(onward(&flow, &tv), Onward::Ready), "{good}");
        assert_eq!(
            fact(&flow, &tv, CUSTOM_PATH).as_deref(),
            Some(good.as_str())
        );
        if good == many(16) {
            assert_eq!(made(&mut flow, &tv).len(), 3, "a wallet is made at {good}");
        } else {
            let _ = press(&mut flow, &tv, "Clear", 0);
        }
    }
}

/// Invariant: On a multisig's open slot with no description, Its xpub, typed on the text keyboard, fills the slot as a scanned key does, by the button or by Enter: a key at the kind's path and account is taken; one at another path, a bare xpub and a SLIP-132 spelling of another script are refused under the field and fill nothing; with a custom path set the key must be at it; a path set or cleared empties the cosigners' keys taken at another path; and the wallet made over one seed and two typed keys gives Bitcoin Core's addresses.
/// Regression: A typed key skips the scanned key's checks, so a key at another path or of another script fills a slot, or a key taken at the old path stays after the path changed.
/// Owner: app
#[test]
fn its_xpub_typed_fills_the_slot_at_the_path() {
    use faraday_bip::slip132::{Script, encode};
    let tv = TestView::device().with_key(faraday_testkit::TestSeed {
        name: "ordinary",
        words: ORDINARY,
    });
    let fp = only_key(&tv);
    let mut flow = started(&tv);
    let _ = press(&mut flow, &tv, MULTI, 0);
    let _ = seen(route::<crate::Restore>(
        &mut flow,
        FlowMsg::Forward,
        &tv.ctx(),
    ));
    let _ = press(&mut flow, &tv, "I do not have it", 0);
    assert_eq!(flow.inner().at, Step::Seeds);
    let _ = say(&mut flow, &tv, Own::Took(fp));
    let en = &faraday_strings::EN;
    let _ = press(&mut flow, &tv, en.create_type_xpub, 0);
    assert_eq!(
        keyboard(&flow, &tv),
        Some(faraday_organisms::KeyKind::Text),
        "an xpub is typed on the text keyboard"
    );
    // At account 0 the description's keys, at account 1, are at another path.
    typed(&mut flow, &tv, &described_key(1));
    let _ = press(&mut flow, &tv, en.create_use_xpub, 0);
    let other = Text::fill(
        en.restore_xpub_other_path,
        &["m/48'/0'/1'/2'", "m/48'/0'/0'/2'"],
    );
    assert_eq!(
        field(&flow, &tv).and_then(|f| f.2).as_deref(),
        Some(other.as_str())
    );
    assert_eq!(flow.inner().filled().0, 1);
    // The custom path of the description's keys: the field closes and the account is its.
    let _ = say(&mut flow, &tv, Own::CustomPath);
    typed(&mut flow, &tv, "48h/0h/1h/2h");
    let _ = press(&mut flow, &tv, "Use this path", 0);
    let _ = press(&mut flow, &tv, en.create_type_xpub, 0);
    let bare = described_key(1)
        .split(']')
        .nth(1)
        .expect("its xpub")
        .to_owned();
    let (origin, key) = described_key(2)
        .split_once(']')
        .map(|(o, k)| (format!("{o}]"), k.split('/').next().unwrap_or(k).to_owned()))
        .expect("a key with its origin");
    let nested = format!(
        "{origin}{}",
        encode(&key, Script::NestedMultisig)
            .expect("a Ypub")
            .as_str()
    );
    for (text, said) in [
        (bare, en.restore_scan_no_origin.to_owned()),
        (
            nested,
            Text::fill(en.restore_scan_wrong_script, &["3596be95"])
                .as_str()
                .to_owned(),
        ),
    ] {
        typed(&mut flow, &tv, &text);
        let _ = press(&mut flow, &tv, en.create_use_xpub, 0);
        assert_eq!(field(&flow, &tv).and_then(|f| f.2), Some(said), "{text}");
        assert_eq!(flow.inner().filled().0, 1, "{text}");
        let key = faraday_text_field::Msg::Key(Key::Char('x'));
        let _ = say(&mut flow, &tv, Own::Field(key));
        assert_eq!(field(&flow, &tv).and_then(|f| f.2), None, "typed anew");
    }
    typed(&mut flow, &tv, &described_key(1));
    let _ = press(&mut flow, &tv, en.create_use_xpub, 0);
    assert_eq!(flow.inner().filled().0, 2);
    // The path they are at, taken again, keeps the keys; another empties them.
    for (path, filled) in [
        ("m/48'/0'/1'/2'", 2),
        ("m/48'/0'/2'/2'", 1),
        ("m/48'/0'/1'/2'", 1),
    ] {
        let _ = press(&mut flow, &tv, CHANGE, 0);
        typed(&mut flow, &tv, path);
        let _ = press(&mut flow, &tv, "Use this path", 0);
        assert_eq!(row_heads(&flow, &tv).len(), filled, "{path}");
    }
    for i in [1, 2] {
        let _ = press(&mut flow, &tv, en.create_type_xpub, 0);
        typed(&mut flow, &tv, &described_key(i));
        let _ = say(
            &mut flow,
            &tv,
            Own::Field(faraday_text_field::Msg::Key(Key::Enter)),
        );
    }
    assert_eq!(flow.inner().filled(), (3, 3));
    assert_eq!(made(&mut flow, &tv), crate::tests::DESCRIBED_FIRST);
}

/// Invariant: Make the wallet pressed with a path typed and not yet taken makes the wallet at the path on the screen, and makes none where the text is no path.
/// Regression: The path typed is dropped and the wallet made at the path before it, whose addresses are not the ones the person had.
/// Owner: app
#[test]
fn make_with_a_path_still_typed_is_at_that_path() {
    let tv = TestView::device().with_key(faraday_testkit::TestSeed {
        name: "abandon",
        words: ABANDON,
    });
    let mut flow = at_seeds(&tv);
    let _ = say(&mut flow, &tv, Own::Took(only_key(&tv)));
    let _ = press(&mut flow, &tv, CHANGE, 1);
    typed(&mut flow, &tv, "m/x");
    let none = seen(route::<crate::Restore>(
        &mut flow,
        FlowMsg::Forward,
        &tv.ctx(),
    ));
    assert!(none.changes.is_empty());
    assert_eq!(
        refusals(&flow, &tv),
        [faraday_strings::EN.seeds_type_a_derivation]
    );
    let _ = press(&mut flow, &tv, CHANGE, 0);
    typed(&mut flow, &tv, "m/0'/7");
    assert_eq!(made(&mut flow, &tv), AT_CUSTOM);
}

/// Invariant: The field for a cosigner's typed xpub stands only for the slot it was opened on: the slot filled by a key of the session closes it, and Use this xpub sent after it fills nothing.
/// Regression: The xpub typed is still taken once every slot is filled, so the wallet made has one key more than the person chose.
/// Owner: app
#[test]
fn a_typed_xpubs_field_closes_when_its_slot_is_filled() {
    let [a, b, c] = faraday_testkit::test_seeds();
    let tv = TestView::device().with_key(a).with_key(b).with_key(c);
    let cx = tv.ctx();
    let fps: Vec<_> = cx
        .view
        .session
        .keys()
        .all()
        .map(|k| k.fingerprint)
        .collect();
    let mut flow = started(&tv);
    let _ = press(&mut flow, &tv, MULTI, 0);
    let _ = seen(route::<crate::Restore>(&mut flow, FlowMsg::Forward, &cx));
    let _ = press(&mut flow, &tv, "I do not have it", 0);
    pick_key(&mut flow, &tv, fps[0]);
    pick_key(&mut flow, &tv, fps[1]);
    let _ = press(&mut flow, &tv, faraday_strings::EN.create_type_xpub, 0);
    typed(
        &mut flow,
        &tv,
        &described_key(1).replace("/1h/2h]", "/0h/2h]"),
    );
    pick_key(&mut flow, &tv, fps[2]);
    let _ = say(&mut flow, &tv, Own::UseTyped);
    assert_eq!(row_heads(&flow, &tv).len(), 3);
    assert!(!AtLock::holds(flow.inner()).typed, "what was typed is gone");
}

/// Invariant: Keys' typed field holds what is typed only while it is open: Back closes it and stays on Keys, Escape closes it, a step opened from Your choices closes it, and a lock wipes it; each leaves the field empty and the lock sheet told of no typed text.
/// Regression: A path or key typed and left stays in the flow's state after the field is gone, or Back with the field open leaves Keys.
/// Owner: app
#[test]
fn the_typed_field_is_wiped_when_it_closes() {
    let tv = TestView::device();
    let open = |flow: &mut State| {
        let _ = press(flow, &tv, CHANGE, 1);
        typed(flow, &tv, "m/1'");
        assert!(AtLock::holds(flow.inner()).typed);
    };
    let shut = |flow: &State| {
        assert!(field(flow, &tv).is_none());
        assert!(!AtLock::holds(flow.inner()).typed);
        assert!(flow.inner().custom.is_none(), "nothing was taken");
    };
    let mut flow = at_seeds(&tv);
    open(&mut flow);
    let _ = seen(route::<crate::Restore>(&mut flow, FlowMsg::Back, &tv.ctx()));
    assert_eq!(
        flow.inner().at,
        Step::Seeds,
        "Back closes the field and stays"
    );
    shut(&flow);
    open(&mut flow);
    let _ = say(
        &mut flow,
        &tv,
        Own::Field(faraday_text_field::Msg::Key(Key::Escape)),
    );
    shut(&flow);
    open(&mut flow);
    let _ = seen(route::<crate::Restore>(
        &mut flow,
        FlowMsg::Open(Step::Kind),
        &tv.ctx(),
    ));
    shut(&flow);
    let mut flow = at_seeds(&tv);
    open(&mut flow);
    flow.at_lock();
    shut(&flow);
    assert!(!StepFlow::begun(flow.inner()));
}
