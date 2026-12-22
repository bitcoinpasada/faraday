//! Check a multisig setup's Result as a person reads it: a setup scanned on the Setup card, the
//! rows the screen draws, and a seed checked against it through the presses the screen offers.

use faraday_app_test::{TestView, changed, seen};
use faraday_bip::keys::Network;
use faraday_kernel::effects::ChangeReply;
use faraday_kernel::session::{self, FileKind};
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::{Feature, FileId, ScanFor, route};
use faraday_organisms::Offered;
use faraday_pass_field as pass;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_strings::EN;
use faraday_text::secret::SecretText;

use crate::flow::step;
use crate::screen_tests::{SETUP, begun, drawn, fact, setup_scanned, tap};
use crate::tests::{Begun, press, send};
use crate::{Field, Msg, Out, Own, Press, SeedChecks, State};

const VECTORS: &str = include_str!("../../../../tools/vectors/multisig-check/vectors.json");
const COMPARE: &str = include_str!("../../../../tools/vectors/seed-check/compare.json");
const BIP129: &str = include_str!("../../../../tools/vectors/bip129/bip-0129.mediawiki");

const ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const ZOO: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";

/// Bitcoin Core's vectors: each kind's descriptor, with Core's checksum, and its first address.
fn vectors() -> Vec<(String, String, String)> {
    let v: serde_json::Value = serde_json::from_str(VECTORS).expect("the vectors");
    v.as_array()
        .expect("a list")
        .iter()
        .map(|x| {
            let s = |k: &str| x[k].as_str().expect("a string").to_owned();
            (s("name"), s("descriptor"), s("address"))
        })
        .collect()
}

/// The check on `view` with `setup` scanned on its Setup card.
fn checked(view: &TestView, setup: &str) -> State {
    let mut s = begun(view, true);
    setup_scanned(&mut s, view, setup);
    s
}

/// The extended keys of a descriptor, each with its origin and its `/0/*`.
fn keys_of(descriptor: &str) -> Vec<String> {
    let body = descriptor.split('#').next().unwrap_or(descriptor);
    body.split(',')
        .filter(|p| p.contains("tpub"))
        .map(|p| p.trim_end_matches(')').to_owned())
        .collect()
}

/// Invariant: For each of Bitcoin Core's multisig descriptors (sortedmulti and multi under wsh, sh-wsh and sh, Taproot's sortedmulti_a and multi_a, a wsh miniscript), the Result shows each key, the descriptor checksum Core gives with "holds", and the first receive address Core gives.
/// Regression: The Result was never drawn, or drew a checksum or address of Faraday's own that differed from what every other wallet shows.
/// Owner: app
#[test]
fn each_kind_shows_cores_checksum_holding_and_its_first_address() {
    let view = TestView::device_on(Network::Testnet).with_selftest_passed();
    for (name, descriptor, address) in vectors() {
        let s = checked(&view, &descriptor);
        let d = drawn(&s, &view);
        assert!(d.refused.is_empty(), "{name}: {:?}", d.refused);
        let checksum = descriptor.rsplit('#').next().expect("a checksum");
        assert_eq!(
            fact(&d, EN.mscheck_checksum),
            Some(format!("{checksum} · holds").as_str()),
            "{name}"
        );
        assert_eq!(
            fact(&d, EN.mscheck_first_receive),
            Some(address.as_str()),
            "{name}"
        );
        assert!(
            d.controls.iter().any(|(l, _)| l.starts_with("Key 3 · ")
                || (name.contains("miniscript") && l.starts_with("Key 2 · "))),
            "{name}: {:?}",
            d.controls.iter().map(|c| &c.0).collect::<Vec<_>>()
        );
    }
}

/// Invariant: A setup that gives no descriptor checksum shows the checksum worked out here, "worked out here, none given", the same eight characters Core gives.
/// Regression: A setup with no checksum read as if its checksum held.
/// Owner: app
#[test]
fn a_setup_with_no_checksum_reads_it_as_worked_out() {
    let view = TestView::device_on(Network::Testnet).with_selftest_passed();
    let (_, descriptor, _) = vectors().into_iter().next().expect("a vector");
    let (bare, checksum) = descriptor.split_once('#').expect("a checksum");
    let d = drawn(&checked(&view, bare), &view);
    assert_eq!(
        fact(&d, EN.mscheck_checksum),
        Some(format!("{checksum} · worked out here, none given").as_str())
    );
}

/// Invariant: A miniscript and a Taproot script tree, which state no plain quorum, show Quorum as the fewest seeds of any way to spend and each way with its keys and wait; a sortedmulti and a Taproot multisig show neither.
/// Regression: A wallet whose script states no quorum was read as every key, or as 1 of n, with no way to see which keys spend when.
/// Owner: app
#[test]
fn a_tree_and_a_miniscript_show_quorum_and_ways_and_a_sortedmulti_neither() {
    let view = TestView::device_on(Network::Testnet).with_selftest_passed();
    let all = vectors();
    let by = |n: &str| {
        all.iter()
            .find(|v| v.0 == n)
            .map(|v| v.1.clone())
            .expect("the vector")
    };
    let taproot = keys_of(&by("tr sortedmulti_a 2 of 3"));
    let tree = format!(
        "tr(50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0,{{pk({}),and_v(v:pk({}),older(144))}})",
        taproot[0], taproot[1]
    );
    for setup in [by("wsh miniscript"), tree] {
        let d = drawn(&checked(&view, &setup), &view);
        assert!(d.refused.is_empty(), "{setup}: {:?}", d.refused);
        assert_eq!(fact(&d, EN.mscheck_quorum), Some("1 of 2 seeds"), "{setup}");
        assert!(d.headings.iter().any(|h| h == EN.mscheck_ways), "{setup}");
        assert!(
            d.headings.iter().any(|h| h == "Key 1 · any time"),
            "{:?}",
            d.headings
        );
        assert!(
            d.headings
                .iter()
                .any(|h| h == "Key 2 · 144 blocks after each coin arrives · about 1 days"),
            "{:?}",
            d.headings
        );
    }
    for plain in [by("wsh sortedmulti 2 of 3"), by("tr sortedmulti_a 2 of 3")] {
        let d = drawn(&checked(&view, &plain), &view);
        assert_eq!(fact(&d, EN.mscheck_quorum), None);
        assert!(!d.headings.iter().any(|h| h == EN.mscheck_ways));
    }
}

/// Invariant: A BIP 129 descriptor record from the specification shows the record's first address with "as the record states".
/// Regression: A record's address was shown as if worked out alone, or not at all, so the person could not tell the record was checked against its wallet.
/// Owner: app
#[test]
fn a_bip129_records_address_reads_as_the_record_states() {
    let view = TestView::device().with_selftest_passed();
    let record = BIP129
        .split("<pre>")
        .skip(1)
        .filter_map(|b| b.split("</pre>").next())
        .find(|b| b.starts_with("BSMS 1.0") && b.lines().count() == 4 && b.contains("1cf0bf7e"))
        .expect("the 2 of 2 record");
    let address = record.lines().nth(3).expect("its address");
    let d = drawn(&checked(&view, record), &view);
    assert!(d.refused.is_empty(), "{:?}", d.refused);
    assert_eq!(
        fact(&d, EN.mscheck_first_receive),
        Some(format!("{address} · as the record states").as_str())
    );
}

/// Check a seed against it pressed, then Scan a SeedQR, and `words` with `passphrase` read by
/// the scanner, the passphrase typed on its card.
fn seed_given(s: &mut State, view: &TestView, words: &str, passphrase: &str) {
    assert!(tap(s, view, EN.mscheck_check_seed));
    let found = drawn(s, view)
        .controls
        .into_iter()
        .find(|(l, _)| l == EN.seed_check_scan)
        .map(|(_, o)| o);
    let Some(Offered::Yes(p)) = found else {
        panic!("no Scan on the Seed question");
    };
    let fx = seen(<SeedChecks as Feature>::update(
        s,
        Msg::from(p),
        &view.ctx(),
    ));
    assert!(matches!(fx.outs.as_slice(), [Out::Scan(ScanFor::Key)]));
    let _ = seen(<SeedChecks as Feature>::update(
        s,
        Msg::Own(Own::Scanned(SecretText::of(words))),
        &view.ctx(),
    ));
    if passphrase.is_empty() {
        assert!(tap(s, view, EN.seed_check_no_passphrase));
        return;
    }
    assert!(tap(s, view, EN.seed_check_add_passphrase));
    for which in [pass::Which::First, pass::Which::Again] {
        press(s, Press::Pass(pass::Press::Box(which)), view);
        for c in passphrase.chars() {
            let (key, by) = (Key::Char(c), KeyBy::Screen);
            send(s, Msg::Own(Own::Key(Field::Pass, Typed { key, by })), view);
        }
    }
    press(s, Press::UsePass, view);
}

/// Invariant: A seed checked against the setup reads as the cosigner it is ("This seed is key 2 of this wallet", that row marked "This seed"), as not a key, or as not a key that matches without the passphrase; the answer stands on the Result and the seed is no longer held once it is worked out; Back from the seed question goes back to the Result.
/// Regression: The seed was matched to no cosigner or the wrong one, or stayed held after its answer, or the check had no way back to its Result.
/// Owner: app
#[test]
fn a_seed_given_reads_as_its_cosigner_or_not_and_is_not_kept() {
    let view = TestView::device().with_selftest_passed();
    let c: serde_json::Value = serde_json::from_str(COMPARE).expect("the vectors");
    let wallet = c["wallet"].as_str().expect("the wallet");
    let lost = |s: &State| drawn(s, &view).lost;

    let mut s = checked(&view, wallet);
    seed_given(&mut s, &view, ABOUT, "");
    let d = drawn(&s, &view);
    assert_eq!(s.flow().map(|f| f.open_card()), Some(step::RESULT));
    assert!(
        d.good
            .iter()
            .any(|g| g == "This seed is key 2 of this wallet"),
        "{:?}",
        d.good
    );
    assert_eq!(
        d.good.iter().filter(|g| *g == EN.mscheck_this_seed).count(),
        1
    );
    assert!(
        !faraday_kernel::AtLock::holds(s.inner()).kept,
        "the seed is dropped"
    );

    let mut s = checked(&view, wallet);
    seed_given(&mut s, &view, ZOO, "");
    assert!(lost(&s).iter().any(|l| l == EN.app_not_wallet_key));
    assert!(
        !drawn(&s, &view)
            .headings
            .iter()
            .any(|h| h == EN.seed_check_without_pass)
    );
    assert!(!faraday_kernel::AtLock::holds(s.inner()).kept);

    let mut s = checked(&view, wallet);
    seed_given(&mut s, &view, ABOUT, "TREZOR");
    let d = drawn(&s, &view);
    assert!(d.lost.iter().any(|l| l == EN.app_not_wallet_key));
    assert!(
        d.headings.iter().any(|h| h == EN.seed_check_without_pass),
        "{:?}",
        d.headings
    );
    assert!(!faraday_kernel::AtLock::holds(s.inner()).kept);

    // Back from the seed question: the Result again, nothing of a seed shown.
    let mut s = checked(&view, wallet);
    assert!(tap(&mut s, &view, EN.mscheck_check_seed));
    assert_eq!(s.flow().map(|f| f.open_card()), Some(step::SEED));
    let _ = seen(<SeedChecks as Feature>::update(
        &mut s,
        Msg::Back,
        &view.ctx(),
    ));
    assert_eq!(s.flow().map(|f| f.open_card()), Some(step::RESULT));
    assert!(lost(&s).is_empty());
}

/// Invariant: Add this wallet sends the wallet to the session and adds nothing itself, and no second Add is offered while the first is out.
/// Regression: Add this wallet added the wallet itself, past the session and its confirmation sheet, or sent it twice.
/// Owner: app
#[test]
fn add_this_wallet_asks_the_session_and_adds_nothing_itself() {
    let view = TestView::device().with_selftest_passed();
    let c: serde_json::Value = serde_json::from_str(COMPARE).expect("the vectors");
    let mut s = checked(&view, c["wallet"].as_str().expect("the wallet"));
    let fx = {
        let found = drawn(&s, &view)
            .controls
            .into_iter()
            .find(|(l, _)| l == EN.mscheck_add)
            .map(|(_, o)| o);
        let Some(Offered::Yes(p)) = found else {
            panic!("no Add this wallet on the Result");
        };
        seen(<SeedChecks as Feature>::update(
            &mut s,
            Msg::from(p),
            &view.ctx(),
        ))
    };
    assert!(fx.outs.is_empty(), "nothing leaves the flow");
    assert!(
        view.ctx().view.session.wallets().is_empty(),
        "nothing added"
    );
    assert!(
        !drawn(&s, &view)
            .controls
            .iter()
            .any(|(l, _)| l == EN.mscheck_add),
        "no second add while the first is out"
    );
}

/// What a press of the page's own did, and the one change it sent with its reply.
fn sent(s: &mut State, view: &TestView, p: Press) -> (AnyChange, ChangeReply<Msg>) {
    let mut fx = seen(route::<SeedChecks>(s, Msg::Own(Own::Press(p)), &view.ctx()));
    assert_eq!(fx.changes.len(), 1, "one change went to the session");
    changed(fx.changes.remove(0))
}

/// The same flow begun again as Check a multisig setup.
fn begin_again(s: &mut State, view: &TestView) {
    let (for_check, on_keys) = (true, false);
    send(s, Msg::Own(Own::Begin { for_check, on_keys }), view);
}

/// Invariant: A setup file asked for before the check was cancelled and begun again is never read as the file asked for since.
/// Regression: The check begun again counted its asks from one, so the earlier file's wallet was shown under the later file's name.
/// Owner: app
#[test]
fn a_file_of_the_check_before_is_never_the_one_asked_for_since() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("first.txt", FileKind::Wallet)
        .with_inbox_file("second.txt", FileKind::Wallet);
    let read = |reply: ChangeReply<Msg>, text: &str| {
        let bytes = Bytes::new(text.as_bytes().to_vec());
        reply(Done::Session(session::Done::TakeFile(Ok(bytes)))).0
    };
    let mut s = begun(&view, true);
    let (_, stale) = sent(&mut s, &view, Press::SetupFile(FileId::minted(100)));
    send(&mut s, Msg::Cancel, &view);
    begin_again(&mut s, &view);
    let (_, fresh) = sent(&mut s, &view, Press::SetupFile(FileId::minted(101)));
    send(&mut s, read(stale, SETUP), &view);
    assert_eq!(s.flow().map(|f| f.open), Some(step::SETUP));

    let c: serde_json::Value = serde_json::from_str(COMPARE).expect("the vectors");
    let wallet = c["wallet"].as_str().expect("the wallet");
    send(&mut s, read(fresh, wallet), &view);
    let setup = s.flow().and_then(|f| f.setup.as_ref()).expect("the setup");
    assert_eq!(setup.source.as_str(), "second.txt");
    assert_eq!(setup.policy.keys().len(), 3, "the later file's wallet");
}

/// Invariant: The session's answer to Add this wallet of a check that a lock ended is not the answer to the Add of the check begun since.
/// Regression: The check begun again counted its asks from one, so an earlier wallet's refusal ended the wait for the wallet being added.
/// Owner: app
#[test]
fn an_add_of_the_check_before_never_answers_the_add_sent_since() {
    let view = TestView::device().with_selftest_passed();
    let mut s = checked(&view, SETUP);
    let (_, stale) = sent(&mut s, &view, Press::Add);
    faraday_kernel::AtLock::at_lock(&mut s);
    begin_again(&mut s, &view);
    setup_scanned(&mut s, &view, SETUP);
    let _ = sent(&mut s, &view, Press::Add);
    let no = session::AddRefusal::Refused(faraday_keys::Refusal::Moving);
    let late = stale(Done::Session(session::Done::AddWallet(Err(no)))).0;
    send(&mut s, late, &view);
    assert!(drawn(&s, &view).refused.is_empty());
    let add = Msg::Own(Own::Press(Press::Add));
    assert!(
        <SeedChecks as Feature>::refuses(&s, &add, &view.ctx().view).is_some(),
        "the Add sent since is still waited for"
    );
}
