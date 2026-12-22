//! My seed makes my wallet's Result as a person works it: Compare with the wallet app's (the
//! field, its refusals before anything is sent, a compare out, From Files as the step's pick and
//! the answer's lines), Without the passphrase, and Another account or path. Each press is a
//! control the screen draws; the session's answer is canned where its comparing is not what is
//! tested (the device product's `seed_compare` runs the real session).

use faraday_app_test::{Seen, TestView, changed, seen};
use faraday_kernel::effects::ChangeReply;
use faraday_kernel::session::{self, Compare, CompareSeed, Compared, Comparison, FileKind};
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::{AtLock, FactsChanged, Feature, FileId, FlowMsg, Notice, route};
use faraday_organisms::Offered;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_present::FlowPress;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::account::Account;
use crate::flow::step;
use crate::screen_tests::{drawn, fact, tap};
use crate::tests::{Begun, blank, resulted, send};
use crate::{Field, Msg, Out, Own, Press, SeedChecks, State};

const ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
/// BIP-84's published account 0 of the test seed (`tools/vectors/addresses`).
const BIP84_ZPUB: &str = "zpub6rFR7y4Q2AijBEqTUquhVz398htDFrtymD9xYYfG1m4wAcvPhXNfE3EfH1r1ADqtfSdVCToUG868RvUUkgDKf31mGDtKsAYz2oz2AGutZYs";
const BIP84_RECEIVE: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";
/// BIP-39's English vectors (Trezor's, every one with the passphrase `TREZOR`).
const BIP39: &str = include_str!("../../../../tools/vectors/bip39/vectors.json");

/// Keys typed in a field of the page, as the computer's keys type them.
fn keys(s: &mut State, v: &TestView, field: Field, text: &str, by: KeyBy) {
    for c in text.chars() {
        key(s, v, field, Key::Char(c), by);
    }
}

fn key(s: &mut State, v: &TestView, field: Field, key: Key, by: KeyBy) -> Seen<Msg, Out> {
    seen(<SeedChecks as Feature>::update(
        s,
        Msg::Own(Own::Key(field, Typed { key, by })),
        &v.ctx(),
    ))
}

/// Presses what the screen labels `label`, as `tap` does, and gives what the press did.
fn tap_fx(s: &mut State, v: &TestView, label: &str) -> Seen<Msg, Out> {
    let found = drawn(s, v).controls.into_iter().find(|(l, _)| l == label);
    match found {
        Some((_, Offered::Yes(p))) => seen(route::<SeedChecks>(s, Msg::from(p), &v.ctx())),
        Some(_) => panic!("{label} is drawn but not offered"),
        None => panic!("no control {label} on the screen"),
    }
}

/// Presses what the screen labels `label` where it is offered; how many changes went.
fn sent_by(s: &mut State, v: &TestView, label: &str) -> usize {
    let found = drawn(s, v).controls.into_iter().find(|(l, _)| l == label);
    match found {
        Some((_, Offered::Yes(p))) => seen(route::<SeedChecks>(s, Msg::from(p), &v.ctx()))
            .changes
            .len(),
        Some(_) => 0,
        None => panic!("no control {label} on the screen"),
    }
}

/// Presses the drawn hit of the page's own whose press `is`, on the small panel (the step's pick,
/// which the template draws).
fn press_drawn(s: &mut State, v: &TestView, is: impl Fn(&Press) -> bool) -> Seen<Msg, Out> {
    let found = v.showing(|view, show| {
        let model = <SeedChecks as faraday_present::Present>::present(s, view, show);
        faraday_app_test::hits_of((480, 640), |ui| {
            <SeedChecks as faraday_present::Page>::draw(&model, ui);
        })
        .into_iter()
        .map(|h| h.press)
        .find(|p| matches!(p, FlowPress::Own(own) if is(own)))
    });
    let Some(p) = found else {
        panic!("the press is not drawn");
    };
    seen(route::<SeedChecks>(s, Msg::from(p), &v.ctx()))
}

/// The Result of BIP-84's account with the compare open, `text` typed in its field.
fn comparing(v: &TestView, text: &str) -> State {
    let mut s = resulted(v, Account::NativeSegwit);
    assert!(tap(&mut s, v, EN.seed_check_compare));
    keys(&mut s, v, Field::Compare, text, KeyBy::Hardware);
    s
}

/// The text in the compare's field, `None` where no field is drawn.
fn field(s: &State, v: &TestView) -> Option<String> {
    drawn(s, v)
        .fields
        .into_iter()
        .find(|(label, _)| label == EN.seed_check_compare_field)
        .map(|(_, text)| text)
}

/// The one `Compare` a press sent, and its reply.
fn compare_sent(mut fx: Seen<Msg, Out>) -> (Compare, ChangeReply<Msg>) {
    assert_eq!(fx.changes.len(), 1, "one change went to the session");
    let (any, reply) = changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::Compare(c)) = any else {
        panic!("Compare sends a compare");
    };
    (c, reply)
}

/// The session's answer: `result`, with the check given back where `back`.
fn answer(
    s: &mut State,
    v: &TestView,
    sent: (Compare, ChangeReply<Msg>),
    result: Compared,
    back: bool,
) {
    let (c, reply) = sent;
    let CompareSeed::Check(check) = c.seed else {
        panic!("the check moved in whole");
    };
    let done = Comparison {
        result: Ok(result),
        check: back.then_some(check),
    };
    let msg = reply(Done::Session(session::Done::Compare(done))).0;
    send(s, msg, v);
}

/// Invariant: Compare with the wallet app's opens its field under My seed makes my wallet's Result and a second press closes it with what was typed; Done after a value was typed leaves no text, no answer and no key.
/// Regression: The compare cannot be opened or closed from the Result, or a value typed stays held after the flow is done.
/// Owner: app
#[test]
fn compare_opens_and_closes_and_done_leaves_nothing() {
    let v = TestView::device().with_selftest_passed();
    let mut s = resulted(&v, Account::NativeSegwit);
    assert_eq!(field(&s, &v), None);
    assert!(tap(&mut s, &v, EN.seed_check_compare));
    assert_eq!(field(&s, &v).as_deref(), Some(""));
    keys(&mut s, &v, Field::Compare, "bc1q", KeyBy::Hardware);
    assert_eq!(field(&s, &v).as_deref(), Some("bc1q"));
    assert!(s.holds().typed, "a value typed counts as typed");
    assert!(tap(&mut s, &v, EN.seed_check_compare));
    assert_eq!(field(&s, &v), None);
    assert!(!s.holds().typed);
    assert!(tap(&mut s, &v, EN.seed_check_compare));
    assert_eq!(field(&s, &v).as_deref(), Some(""), "closed, the text went");
    keys(&mut s, &v, Field::Compare, "bc1q", KeyBy::Hardware);
    let fx = tap_fx(&mut s, &v, EN.seed_check_done);
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Leave(faraday_kernel::Ending::Finished)]
    ));
    let held = s.holds();
    assert!(!held.typed && !held.kept, "nothing is held after Done");
    assert!(s.flow().is_none());
}

/// Invariant: A typed extended private key (compared by Enter, as by the button), and a scanned value over 16 384 bytes, are refused with their lines before anything goes to the session: the field is emptied and the check stays in the flow.
/// Regression: A private key or an oversized value is sent to the session with the seed, or stays typed on the screen after it is refused (main 895ff886b).
/// Owner: app
#[test]
fn a_private_key_or_too_long_a_value_is_refused_before_anything_is_sent() {
    let v = TestView::device().with_selftest_passed();
    let vectors: serde_json::Value = serde_json::from_str(BIP39).unwrap();
    let xprv = vectors["english"][0][3].as_str().unwrap();
    let mut s = comparing(&v, xprv);
    let fx = key(&mut s, &v, Field::Compare, Key::Enter, KeyBy::Hardware);
    assert!(fx.changes.is_empty(), "nothing is sent");
    let d = drawn(&s, &v);
    assert_eq!(d.refused, vec![EN.seed_check_compare_private.to_owned()]);
    assert_eq!(field(&s, &v).as_deref(), Some(""));
    assert!(s.holds().kept, "the check stays in the flow");

    let fx = tap_fx(&mut s, &v, EN.seed_check_compare_scan);
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Scan(faraday_kernel::ScanFor::SeedCompare)]
    ));
    let long = "a".repeat(16 * 1024 + 1);
    let fx = seen(<SeedChecks as Feature>::update(
        &mut s,
        Msg::Own(Own::Scanned(SecretText::of(&long))),
        &v.ctx(),
    ));
    assert!(fx.changes.is_empty(), "nothing is sent");
    let refused = drawn(&s, &v).refused;
    assert_eq!(refused.len(), 1);
    assert_ne!(refused[0], EN.seed_check_compare_private);
    assert_eq!(field(&s, &v).as_deref(), Some(""));
    assert!(s.holds().kept, "the check stays in the flow");
}

/// Invariant: While a compare is out the check is in the session: Keep this key and Another account do nothing and Back is refused; its answer gives the check back and draws "Matches", and Keep works again.
/// Regression: The Result is dropped or kept while its key is away, so the answer's check lands in a flow that moved on, or the key is lost.
/// Owner: app
#[test]
fn a_compare_out_holds_the_result_until_its_answer() {
    let v = TestView::device().with_selftest_passed();
    let mut s = comparing(&v, BIP84_RECEIVE);
    let sent = compare_sent(tap_fx(&mut s, &v, EN.seed_check_compare_go));
    assert_eq!(sent.0.text.as_str(), BIP84_RECEIVE);
    assert!(!s.holds().kept, "the check left the flow");
    assert_eq!(
        sent_by(&mut s, &v, EN.seed_check_keep),
        0,
        "Keep sends nothing while the check is away"
    );
    let _ = tap(&mut s, &v, EN.seed_check_another_account);
    assert_eq!(s.flow().map(|f| f.open), Some(step::RESULT));
    assert!(
        <SeedChecks as Feature>::refuses(&s, &FlowMsg::Back, &v.ctx().view).is_some(),
        "Back is refused while a compare is out"
    );
    answer(
        &mut s,
        &v,
        sent,
        Compared::Matches(Some(Text::of("Receive address 0 · m/84h/0h/0h/0/0"))),
        true,
    );
    assert!(s.holds().kept, "the check is held again");
    let d = drawn(&s, &v);
    assert_eq!(d.good, vec![EN.seed_check_matches.to_owned()]);
    assert!(
        d.headings
            .iter()
            .any(|h| h == "Receive address 0 · m/84h/0h/0h/0/0")
    );
    let keep = tap_fx(&mut s, &v, EN.seed_check_keep);
    assert_eq!(keep.changes.len(), 1, "Keep works again");
}

/// Invariant: An answer that brings no check back starts the flow again on its Seed card, with no Result left.
/// Regression: The Result stays drawn with no key behind it, so Keep and Compare press nothing.
/// Owner: app
#[test]
fn an_answer_with_no_check_starts_the_flow_again() {
    let v = TestView::device().with_selftest_passed();
    let mut s = comparing(&v, BIP84_RECEIVE);
    let sent = compare_sent(tap_fx(&mut s, &v, EN.seed_check_compare_go));
    answer(&mut s, &v, sent, Compared::Matches(None), false);
    let f = s.flow().unwrap();
    assert_eq!(f.open, step::SEED);
    assert!(f.made.is_none() && f.compare.is_none());
}

/// Invariant: An answer to a compare of a flow a lock ended is dropped, even where the flow was begun again and has sent a compare of its own: the old check is not taken in, and the new compare's answer still is.
/// Regression: A late answer puts the old seed's check into the flow begun since, or is taken as the answer to the new compare.
/// Owner: app
#[test]
fn a_stale_compare_answer_is_dropped() {
    let v = TestView::device().with_selftest_passed();
    let mut s = comparing(&v, BIP84_RECEIVE);
    let stale = compare_sent(tap_fx(&mut s, &v, EN.seed_check_compare_go));
    AtLock::at_lock(&mut s);
    send(
        &mut s,
        Msg::Own(Own::OpenFile {
            words: Some(SecretText::of(ABOUT)),
            on_keys: false,
        }),
        &v,
    );
    assert!(tap(&mut s, &v, EN.seed_check_no_passphrase));
    assert!(tap(&mut s, &v, EN.explore_taproot));
    assert!(tap(&mut s, &v, EN.seed_check_compare));
    keys(&mut s, &v, Field::Compare, BIP84_RECEIVE, KeyBy::Hardware);
    let fresh = compare_sent(tap_fx(&mut s, &v, EN.seed_check_compare_go));
    answer(&mut s, &v, stale, Compared::Matches(None), true);
    assert!(!s.holds().kept, "the old check is not taken in");
    assert!(drawn(&s, &v).good.is_empty());
    assert_eq!(s.flow().map(|f| f.open), Some(step::RESULT));
    answer(&mut s, &v, fresh, Compared::Differs(None, false), true);
    assert!(s.holds().kept);
    assert_eq!(drawn(&s, &v).lost, vec![EN.seed_check_differs.to_owned()]);
}

/// Invariant: A secret answered by the session empties the field and draws its line; a warning line under "Does not match" is drawn as a caution; a newer compare's Replaced changes nothing drawn; typing after an answer drops it.
/// Regression: A value the session refused as a secret stays typed on the screen, or an answer is drawn for a value that has since changed.
/// Owner: app
#[test]
fn the_answers_lines_are_drawn_and_a_secret_empties_the_field() {
    let v = TestView::device().with_selftest_passed();
    let mut s = comparing(&v, "bc1qnotmine");
    let sent = compare_sent(tap_fx(&mut s, &v, EN.seed_check_compare_go));
    answer(
        &mut s,
        &v,
        sent,
        Compared::Secret(Text::of(EN.seed_check_compare_private)),
        true,
    );
    assert_eq!(field(&s, &v).as_deref(), Some(""));
    assert_eq!(
        drawn(&s, &v).refused,
        vec![EN.seed_check_compare_private.to_owned()]
    );

    keys(&mut s, &v, Field::Compare, "xpub", KeyBy::Hardware);
    assert!(drawn(&s, &v).refused.is_empty(), "typing drops the answer");
    let sent = compare_sent(tap_fx(&mut s, &v, EN.seed_check_compare_go));
    let warn = Text::fill(EN.seed_check_finger_only, &["m/84h/0h/0h"]);
    answer(
        &mut s,
        &v,
        sent,
        Compared::Differs(Some(warn.clone()), true),
        true,
    );
    let d = drawn(&s, &v);
    assert_eq!(d.lost, vec![EN.seed_check_differs.to_owned()]);
    assert_eq!(d.cautions, vec![warn.as_str().to_owned()]);

    let sent = compare_sent(tap_fx(&mut s, &v, EN.seed_check_compare_go));
    answer(&mut s, &v, sent, Compared::Replaced, true);
    assert_eq!(field(&s, &v).as_deref(), Some("xpub"));
    assert!(s.holds().kept);
    let d = drawn(&s, &v);
    assert!(d.lost.is_empty() && d.good.is_empty() && d.refused.is_empty());
}

/// The compare's file presses the whole flow draws.
fn file_presses(s: &State, v: &TestView) -> Vec<FileId> {
    v.showing(|view, show| {
        let model = <SeedChecks as faraday_present::Present>::present(s, view, show);
        faraday_app_test::hits_of((480, 640), |ui| {
            <SeedChecks as faraday_present::Page>::draw(&model, ui);
        })
        .into_iter()
        .filter_map(|h| match h.press {
            FlowPress::Own(Press::CompareFile(id)) => Some(id),
            _ => None,
        })
        .collect()
    })
}

/// Invariant: From Files lists, as the Result step's pick, only the held files a compare takes (a wallet file, not a secret one and not a PSBT); a press on one asks for it and its text is compared; with no such file From Files is not offered.
/// Regression: A secret or a PSBT is offered to be sent with the seed, or the file pressed is not the one compared.
/// Owner: app
#[test]
fn from_files_offers_the_files_that_fit_and_compares_the_one_pressed() {
    let v = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("wallet.txt", FileKind::Wallet)
        .with_inbox_file("seed.txt", FileKind::Wallet)
        .with_secret_file("seed.txt")
        .with_inbox_file("spend.psbt", FileKind::Psbt);
    let mut s = comparing(&v, "");
    assert!(file_presses(&s, &v).is_empty(), "closed, none listed");
    assert!(tap(&mut s, &v, EN.seed_check_compare_files));
    let wallet = FileId::minted(100);
    assert_eq!(file_presses(&s, &v), vec![wallet]);
    let mut fx = seen(route::<SeedChecks>(
        &mut s,
        Msg::from(FlowPress::Own(Press::CompareFile(wallet))),
        &v.ctx(),
    ));
    assert_eq!(fx.changes.len(), 1);
    let (any, reply) = changed(fx.changes.remove(0));
    assert!(matches!(
        any,
        AnyChange::Session(session::Change::TakeFile(session::TakeFile(id))) if id == wallet
    ));
    let text = format!("[73c5da0a/84h/0h/0h]{BIP84_ZPUB}");
    let msg = reply(Done::Session(session::Done::TakeFile(Ok(Bytes::new(
        format!("{text}\n").into_bytes(),
    )))))
    .0;
    let fx = seen(<SeedChecks as Feature>::update(&mut s, msg, &v.ctx()));
    let (c, _) = compare_sent(fx);
    assert_eq!(c.text.as_str(), text);

    let none = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("spend.psbt", FileKind::Psbt);
    let s = comparing(&none, "");
    let files = drawn(&s, &none)
        .controls
        .into_iter()
        .find(|(l, _)| l == EN.seed_check_compare_files);
    assert!(matches!(files, Some((_, Offered::No))));
}

/// Invariant: BIP-39's English vector "abandon ... about" with the passphrase TREZOR gives a Result whose fingerprint is that of the vector's published master key (worked out by rust-bitcoin) and whose Without the passphrase reads 73c5da0a, typed here or loaded as a key; with No passphrase the row is not drawn.
/// Regression: The fingerprint without the passphrase is not shown, or shows the passphrase's own, so a person cannot tell which seed their wallet app holds.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_types,
    clippy::disallowed_methods,
    reason = "BIP-39's published test master key, read by rust-bitcoin to check the fingerprint shown"
)]
fn without_the_passphrase_names_the_plain_seeds_fingerprint() {
    use faraday_bip::bitcoin::bip32::Xpriv;
    use faraday_bip::bitcoin::secp256k1::Secp256k1;
    let vectors: serde_json::Value = serde_json::from_str(BIP39).unwrap();
    let row = &vectors["english"][0];
    assert_eq!(row[1].as_str(), Some(ABOUT));
    let master: Xpriv = row[3].as_str().unwrap().parse().unwrap();
    let published = master.fingerprint(&Secp256k1::new()).to_string();

    let v = TestView::device().with_selftest_passed();
    let mut s = blank(&v);
    send(
        &mut s,
        Msg::Own(Own::OpenFile {
            words: Some(SecretText::of(ABOUT)),
            on_keys: false,
        }),
        &v,
    );
    assert!(tap(&mut s, &v, EN.seed_check_add_passphrase));
    keys(&mut s, &v, Field::Pass, "TREZOR", KeyBy::Screen);
    // The second box of the pair, pressed as the card draws it.
    let again = v.showing(|view, show| {
        faraday_present::ShowFlow::card(s.inner(), view, show)
            .0
            .iter()
            .filter_map(|b| match b {
                faraday_organisms::content::Block::Pass(m) => Some(m.press.clone()),
                _ => None,
            })
            .nth(1)
    });
    let Some(Offered::Yes(again)) = again else {
        panic!("the second passphrase box is drawn and offered");
    };
    let _ = seen(route::<SeedChecks>(&mut s, Msg::from(again), &v.ctx()));
    keys(&mut s, &v, Field::Pass, "TREZOR", KeyBy::Screen);
    assert!(tap(&mut s, &v, EN.seed_check_use_passphrase));
    assert!(tap(&mut s, &v, EN.explore_native_segwit));
    let d = drawn(&s, &v);
    assert_eq!(
        fact(&d, EN.seed_check_fingerprint),
        Some(published.as_str())
    );
    assert_eq!(fact(&d, EN.seed_check_without), Some("73c5da0a"));

    // The same key loaded here, its passphrase the session's.
    let loaded = TestView::device()
        .with_selftest_passed()
        .with_key(faraday_testkit::TestSeed {
            name: "published",
            words: ABOUT,
        })
        .with_passphrase_key(0, "TREZOR");
    let id = loaded.ctx().view.session.key_ids()[1];
    let mut s = crate::screen_tests::begun(&loaded, false);
    crate::tests::press(&mut s, Press::Loaded(id), &loaded);
    assert!(tap(&mut s, &loaded, EN.explore_native_segwit));
    let d = drawn(&s, &loaded);
    assert_eq!(
        fact(&d, EN.seed_check_fingerprint),
        Some(published.as_str())
    );
    assert_eq!(fact(&d, EN.seed_check_without), Some("73c5da0a"));

    let plain = resulted(&v, Account::NativeSegwit);
    let d = drawn(&plain, &v);
    assert_eq!(fact(&d, EN.seed_check_fingerprint), Some("73c5da0a"));
    assert_eq!(fact(&d, EN.seed_check_without), None);
}

/// Invariant: A path typed as a wallet app writes it is the Result's own: under a purpose it is that purpose's account whatever script is picked (BIP-84's published key and address at m/84h/0h/0h with Taproot picked), and under none its addresses are of the script picked.
/// Regression: The script picked wins over the path's purpose, or is never read, so a person compares a wallet against addresses of another kind.
/// Owner: app
#[test]
fn a_typed_path_gives_its_purposes_account_or_the_script_picked() {
    let v = TestView::device().with_selftest_passed();
    let mut s = resulted(&v, Account::Taproot);
    let mut at = |path: &str| {
        assert!(tap(&mut s, &v, EN.seed_check_another_account));
        assert!(tap(&mut s, &v, EN.seed_check_other_account));
        for _ in 0..12 {
            key(&mut s, &v, Field::Path, Key::Backspace, KeyBy::Hardware);
        }
        keys(&mut s, &v, Field::Path, path, KeyBy::Hardware);
        // The script buttons stand after the account rows, one of which has the same name.
        let script = drawn(&s, &v).controls.into_iter().find(|(l, o)| {
            l == EN.explore_taproot && matches!(o, Offered::Yes(FlowPress::Own(Press::Script(_))))
        });
        let Some((_, Offered::Yes(p))) = script else {
            panic!("the script buttons are drawn");
        };
        let _ = seen(route::<SeedChecks>(&mut s, Msg::from(p), &v.ctx()));
        assert!(tap(&mut s, &v, EN.seed_check_use_path));
        drawn(&s, &v)
    };
    let d = at("m/84h/0h/0h");
    assert_eq!(fact(&d, EN.seed_check_path), Some("m/84h/0h/0h"));
    assert_eq!(fact(&d, EN.seed_check_xpub), Some(BIP84_ZPUB));
    assert_eq!(fact(&d, EN.seed_check_receive), Some(BIP84_RECEIVE));
    let d = at("m/7h/1");
    assert_eq!(fact(&d, EN.seed_check_path), Some("m/7h/1"));
    let receive = fact(&d, EN.seed_check_receive).expect("an address");
    assert!(receive.starts_with("bc1p"), "{receive}");
}

/// A stick arriving, as the kernel tells the flow of it.
pub(crate) fn stick_arrives(s: &mut State, stick: &TestView) {
    AtLock::stick_arrived(s);
    let _ = seen(<SeedChecks as Feature>::notice(
        s,
        &Notice::Facts(FactsChanged::Sticks),
        &stick.ctx(),
    ));
}

/// Invariant: A stick arriving takes the value typed in the compare's field with the rest of what was typed: no field is drawn and nothing typed is held; a compare out when it arrives still gives the check back on its answer, and the Result goes on.
/// Regression: A value typed or pasted in the field stays on the screen after a stick arrives, or the check of a compare out is lost with the field.
/// Owner: app
#[test]
fn a_stick_arriving_takes_the_compares_value() {
    let v = TestView::device().with_selftest_passed();
    let stick = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let mut s = comparing(&v, BIP84_RECEIVE);
    assert!(s.holds().typed);
    stick_arrives(&mut s, &stick);
    assert_eq!(field(&s, &stick), None);
    assert!(!s.holds().typed);

    let mut s = comparing(&v, BIP84_RECEIVE);
    let sent = compare_sent(tap_fx(&mut s, &v, EN.seed_check_compare_go));
    stick_arrives(&mut s, &stick);
    assert_eq!(field(&s, &stick), None);
    answer(&mut s, &stick, sent, Compared::Matches(None), true);
    assert!(s.holds().kept, "the check is held again");
    assert_eq!(s.flow().map(|f| f.open), Some(step::RESULT));
    assert!(tap(&mut s, &stick, EN.seed_check_compare));
    assert_eq!(
        field(&s, &stick).as_deref(),
        Some(""),
        "the compare opens again"
    );
}

/// Invariant: After an answer is drawn, Another account then a new account, or Back then the same account, opens a Result with no compare field and no answer line.
/// Regression: The new Result opens with the old value and "Matches" drawn under it, for an account that was never compared.
/// Owner: app
#[test]
fn a_new_result_has_no_compare_or_answer() {
    let v = TestView::device().with_selftest_passed();
    let answered = |v: &TestView| {
        let mut s = comparing(v, BIP84_RECEIVE);
        let sent = compare_sent(tap_fx(&mut s, v, EN.seed_check_compare_go));
        answer(&mut s, v, sent, Compared::Matches(None), true);
        assert_eq!(drawn(&s, v).good, vec![EN.seed_check_matches.to_owned()]);
        s
    };

    let mut s = answered(&v);
    assert!(tap(&mut s, &v, EN.seed_check_another_account));
    assert!(tap(&mut s, &v, Account::Taproot.name()));
    assert_eq!(s.flow().map(|f| f.open), Some(step::RESULT));
    assert_eq!(field(&s, &v), None);
    assert!(drawn(&s, &v).good.is_empty());

    let mut s = answered(&v);
    assert!(<SeedChecks as Feature>::refuses(&s, &FlowMsg::Back, &v.ctx().view).is_none());
    send(&mut s, FlowMsg::Back, &v);
    assert_eq!(s.flow().map(|f| f.open), Some(step::ACCOUNT));
    assert!(tap(&mut s, &v, Account::NativeSegwit.name()));
    assert_eq!(s.flow().map(|f| f.open), Some(step::RESULT));
    assert_eq!(field(&s, &v), None);
    assert!(drawn(&s, &v).good.is_empty());
}

/// Invariant: A file pressed in From Files and answered after Enter sent the value typed does not replace it: the field keeps the value compared, and the answer drawn under it is that value's.
/// Regression: The file's late text replaces the field while the typed value's answer is drawn under it, a verdict for a value that was never compared.
/// Owner: app
#[test]
fn a_file_answered_after_a_compare_was_sent_does_not_replace_it() {
    let v = TestView::device()
        .with_selftest_passed()
        .with_inbox_file("wallet.txt", FileKind::Wallet);
    let mut s = comparing(&v, BIP84_RECEIVE);
    assert!(tap(&mut s, &v, EN.seed_check_compare_files));
    let mut fx = press_drawn(&mut s, &v, |p| matches!(p, Press::CompareFile(_)));
    assert_eq!(fx.changes.len(), 1);
    let (_, file_reply) = changed(fx.changes.remove(0));
    let sent = compare_sent(key(&mut s, &v, Field::Compare, Key::Enter, KeyBy::Hardware));
    assert_eq!(sent.0.text.as_str(), BIP84_RECEIVE);
    let msg = file_reply(Done::Session(session::Done::TakeFile(Ok(Bytes::new(
        format!("[73c5da0a/84h/0h/0h]{BIP84_ZPUB}\n").into_bytes(),
    )))))
    .0;
    send(&mut s, msg, &v);
    assert_eq!(field(&s, &v).as_deref(), Some(BIP84_RECEIVE));
    answer(
        &mut s,
        &v,
        sent,
        Compared::Matches(Some(Text::of("Receive address 0 · m/84h/0h/0h/0/0"))),
        true,
    );
    assert_eq!(field(&s, &v).as_deref(), Some(BIP84_RECEIVE));
    assert_eq!(drawn(&s, &v).good, vec![EN.seed_check_matches.to_owned()]);
}

/// Invariant: The compare's Scan, pressed where it is drawn, asks the scanner for anything, and what the scanner reads (a camera's code or a paste, both handed on as the same scan answer) goes into the compare's field and is compared at once, not read as the Seed card's words.
/// Regression: A value scanned or pasted after the compare's Scan is taken as a seed scan, or dropped, so it is never compared.
/// Owner: app
#[test]
fn what_the_compares_scan_reads_is_compared() {
    let v = TestView::device().with_selftest_passed();
    let mut s = comparing(&v, "");
    let fx = tap_fx(&mut s, &v, EN.seed_check_compare_scan);
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Scan(faraday_kernel::ScanFor::SeedCompare)]
    ));
    let fx = seen(<SeedChecks as Feature>::update(
        &mut s,
        Msg::Own(Own::Scanned(SecretText::of(BIP84_RECEIVE))),
        &v.ctx(),
    ));
    let (c, _) = compare_sent(fx);
    assert_eq!(c.text.as_str(), BIP84_RECEIVE);
    assert_eq!(field(&s, &v).as_deref(), Some(BIP84_RECEIVE));
}

/// Invariant: A loaded key compared goes to the session by its name and not its seed, and the answer, which brings no check back, is drawn on the Result that stays.
/// Regression: An answer with no check started the flow again for a loaded key too, so every compare of one lost its Result and its answer.
/// Owner: app
#[test]
fn a_loaded_keys_compare_keeps_its_result() {
    let v = TestView::device()
        .with_selftest_passed()
        .with_key(faraday_app_test::test_seeds()[0]);
    let id = v.ctx().view.session.key_ids()[0];
    let mut s = crate::screen_tests::begun(&v, false);
    crate::tests::press(&mut s, Press::Loaded(id), &v);
    assert!(tap(&mut s, &v, Account::NativeSegwit.name()));
    assert!(tap(&mut s, &v, EN.seed_check_compare));
    keys(&mut s, &v, Field::Compare, BIP84_RECEIVE, KeyBy::Hardware);
    let (c, reply) = compare_sent(tap_fx(&mut s, &v, EN.seed_check_compare_go));
    assert!(matches!(c.seed, CompareSeed::Loaded(key) if key == id));
    let done = Comparison {
        result: Ok(Compared::Differs(None, false)),
        check: None,
    };
    send(
        &mut s,
        reply(Done::Session(session::Done::Compare(done))).0,
        &v,
    );
    assert_eq!(s.flow().map(|f| f.open), Some(step::RESULT));
    assert_eq!(drawn(&s, &v).lost, vec![EN.seed_check_differs.to_owned()]);
}
