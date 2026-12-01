//! My seed makes my wallet: the Seed, Passphrase, Account and Result cards, the refusals a stick
//! makes, the cards a step back drops, and what a lock leaves. The published vectors are
//! `tools/vectors/addresses`.

use faraday_app_test::{TestView, seen};
use faraday_bip::keys::Network;
use faraday_kernel::{
    AtLock, Carried, Ending, FactsChanged, Feature, FlowMsg, FlowRefusal, Notice,
};
use faraday_pass_field as pass;
use faraday_port::event::Key;
use faraday_text::secret::SecretText;

use crate::account::Account;
use crate::flow::Flow;
use crate::flow::{Problem, step};
use crate::path::PathError;
use crate::{Msg, Out, Own, Press, Refusal, SeedChecks, State, Step};

/// BIP-84's published account 0 of the test seed: its zpub and the first receive and change
/// addresses (`tools/vectors/addresses`).
const BIP84_ZPUB: &str = "zpub6rFR7y4Q2AijBEqTUquhVz398htDFrtymD9xYYfG1m4wAcvPhXNfE3EfH1r1ADqtfSdVCToUG868RvUUkgDKf31mGDtKsAYz2oz2AGutZYs";
const BIP84_RECEIVE: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";
const BIP84_CHANGE: &str = "bc1q8c6fshw2dlwun7ekn9qwf37cu2rn755upcp6el";
const ABOUT: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// No flow yet: the feature as it starts.
pub(crate) fn blank(v: &TestView) -> State {
    <SeedChecks as Feature>::start(&mut Carried::empty(), &v.ctx()).0
}

/// The flow while one is begun.
pub(crate) trait Begun {
    fn flow(&self) -> Option<&Flow>;
}

impl Begun for State {
    fn flow(&self) -> Option<&Flow> {
        Some(self.inner()).filter(|f| f.begun)
    }
}

fn send(state: &mut State, msg: Msg, v: &TestView) {
    let _ = seen(<SeedChecks as Feature>::update(state, msg, &v.ctx()));
}

fn press(state: &mut State, p: Press, v: &TestView) {
    send(state, Msg::Own(Own::Press(p)), v);
}

fn type_in(state: &mut State, text: &str, v: &TestView) {
    for c in text.chars() {
        send(state, Msg::Own(Own::Key(Key::Char(c))), v);
    }
}

/// A flow opened on the words of a file (the Passphrase card is open).
fn opened(v: &TestView) -> State {
    let mut s = blank(v);
    send(
        &mut s,
        Msg::Own(Own::OpenFile {
            words: Some(SecretText::of(ABOUT)),
            on_keys: false,
        }),
        v,
    );
    s
}

/// A flow read with no passphrase (the Account card is open).
fn read_plain(v: &TestView) -> State {
    let mut s = opened(v);
    press(&mut s, Press::NoPass, v);
    s
}

/// A flow at the Result of `account`.
fn resulted(v: &TestView, account: Account) -> State {
    let mut s = read_plain(v);
    press(&mut s, Press::Pick(account), v);
    s
}

fn open(s: &State) -> u8 {
    s.flow().map(|f| f.open).unwrap_or(u8::MAX)
}

/// Invariant: The words of the published test seed, read at the BIP-84 account, give the xpub in its SLIP-132 spelling and the first receive and change addresses the published vector lists.
/// Regression: The Result is worked out at the wrong path or script, so a person compares a wallet's account against a key that is not the wallet's.
/// Owner: app
#[test]
fn the_published_bip84_account_gives_its_xpub_and_addresses() {
    let v = TestView::device();
    let s = resulted(&v, Account::NativeSegwit);
    let made = s.flow().and_then(|f| f.made.as_ref()).unwrap();
    let shown = made.spelled.as_ref().unwrap_or(&made.plain);
    assert_eq!(shown.as_str(), BIP84_ZPUB);
    assert_eq!(
        made.receive.as_ref().map(|t| t.as_str()),
        Some(BIP84_RECEIVE)
    );
    assert_eq!(made.change.as_ref().map(|t| t.as_str()), Some(BIP84_CHANGE));
    assert_eq!(open(&s), step::RESULT);
}

/// Invariant: Each other account of the published test seed gives the xpub and first receive address its standard publishes: BIP-44's (what Bitcoin Core makes of the phrase), BIP-49's on a test network (its upub) and BIP-86's.
/// Regression: An account is derived at the wrong purpose, coin type or script, so the Result shows a key that is not the wallet app's for that account.
/// Owner: app
#[test]
fn each_published_account_gives_its_standard_xpub_and_first_receive_address() {
    let cases = [
        (
            Network::Mainnet,
            Account::Legacy,
            "xpub6BosfCnifzxcFwrSzQiqu2DBVTshkCXacvNsWGYJVVhhawA7d4R5WSWGFNbi8Aw6ZRc1brxMyWMzG3DSSSSoekkudhUd9yLb6qx39T9nMdj",
            "1LqBGSKuX5yYUonjxT5qGfpUsXKYYWeabA",
        ),
        (
            Network::Testnet,
            Account::NestedSegwit,
            "upub5EFU65HtV5TeiSHmZZm7FUffBGy8UKeqp7vw43jYbvZPpoVsgU93oac7Wk3u6moKegAEWtGNF8DehrnHtv21XXEMYRUocHqguyjknFHYfgY",
            "2Mww8dCYPUpKHofjgcXcBCEGmniw9CoaiD2",
        ),
        (
            Network::Mainnet,
            Account::Taproot,
            "xpub6BgBgsespWvERF3LHQu6CnqdvfEvtMcQjYrcRzx53QJjSxarj2afYWcLteoGVky7D3UKDP9QyrLprQ3VCECoY49yfdDEHGCtMMj92pReUsQ",
            "bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr",
        ),
    ];
    for (network, account, xpub, receive) in cases {
        let v = TestView::device_on(network);
        let s = resulted(&v, account);
        let made = s.flow().and_then(|f| f.made.as_ref()).unwrap();
        let shown = made.spelled.as_ref().unwrap_or(&made.plain);
        assert_eq!(shown.as_str(), xpub, "{}", account.name());
        assert_eq!(
            made.receive.as_ref().map(|t| t.as_str()),
            Some(receive),
            "{}",
            account.name()
        );
    }
}

/// Invariant: With a stick in the way, Open from a file, adding a passphrase, a press on the passphrase fields and using a typed passphrase are refused, and a stick with the Seed card plain refuses nothing else.
/// Regression: A passphrase or a seed is taken while a stick that can read the device's memory is in, so a key is typed with a stick attached.
/// Owner: app
#[test]
fn a_stick_in_the_way_refuses_the_secret_entries() {
    let none = TestView::device();
    let stick = TestView::device().with_stick_attached();
    let mut s = opened(&none);
    let file = Msg::Own(Own::OpenFile {
        words: None,
        on_keys: false,
    });
    assert!(<SeedChecks as Feature>::refuses(&s, &file, &none.ctx().view).is_none());
    assert!(matches!(
        <SeedChecks as Feature>::refuses(&s, &file, &stick.ctx().view),
        Some(FlowRefusal::Own(Refusal::Stick(_)))
    ));
    let add = Msg::Own(Own::Press(Press::AddPass));
    assert!(<SeedChecks as Feature>::refuses(&s, &add, &none.ctx().view).is_none());
    assert!(matches!(
        <SeedChecks as Feature>::refuses(&s, &add, &stick.ctx().view),
        Some(FlowRefusal::Own(Refusal::Stick(_)))
    ));
    let field = Msg::Own(Own::Press(Press::Pass(pass::Press::Box(
        pass::Which::First,
    ))));
    assert!(matches!(
        <SeedChecks as Feature>::refuses(&s, &field, &stick.ctx().view),
        Some(FlowRefusal::Own(Refusal::Stick(_)))
    ));
    // A passphrase typed before the stick came is not used; none typed is no passphrase.
    let use_pass = Msg::Own(Own::Press(Press::UsePass));
    assert!(<SeedChecks as Feature>::refuses(&s, &use_pass, &stick.ctx().view).is_none());
    press(&mut s, Press::AddPass, &none);
    send(&mut s, Msg::Own(Own::Key(Key::Char('x'))), &none);
    assert!(matches!(
        <SeedChecks as Feature>::refuses(&s, &use_pass, &stick.ctx().view),
        Some(FlowRefusal::Own(Refusal::Stick(_)))
    ));
    assert!(<SeedChecks as Feature>::refuses(&s, &use_pass, &none.ctx().view).is_none());
    assert!(
        <SeedChecks as Feature>::refuses(
            &s,
            &Msg::Own(Own::Press(Press::NoPass)),
            &stick.ctx().view
        )
        .is_none()
    );
}

/// Invariant: A stick arriving while the Passphrase card waits clears the words and the passphrase typed and returns to the Seed card.
/// Regression: Words and a passphrase stay typed on the screen when a stick is plugged in, readable by what is on it.
/// Owner: app
#[test]
fn a_stick_arriving_clears_the_words_and_passphrase() {
    let none = TestView::device();
    let stick = TestView::device().with_stick_attached();
    let mut s = opened(&none);
    press(&mut s, Press::AddPass, &none);
    send(&mut s, Msg::Own(Own::Key(Key::Char('x'))), &none);
    assert!(s.holds().typed);
    let _ = seen(<SeedChecks as Feature>::notice(
        &mut s,
        &Notice::Facts(FactsChanged::Sticks),
        &stick.ctx(),
    ));
    assert!(!s.holds().typed);
    assert_eq!(open(&s), step::SEED);
}

/// Invariant: A lock leaves nothing: the words, the passphrase typed and the key the check holds are gone, and reading the Passphrase card again finds no key.
/// Regression: A lock leaves the seed of a check in the flow, so the next person at the device reads a key's account.
/// Owner: app
#[test]
fn a_lock_leaves_no_words_passphrase_or_key() {
    let v = TestView::device();
    let mut s = opened(&v);
    press(&mut s, Press::AddPass, &v);
    send(&mut s, Msg::Own(Own::Key(Key::Char('x'))), &v);
    assert!(s.holds().typed);
    s.at_lock();
    assert!(!s.holds().typed);
    let mut s = resulted(&v, Account::NativeSegwit);
    assert!(s.holds().kept);
    s.at_lock();
    assert!(!s.holds().kept && !s.holds().typed);
    // The flow is gone with its key: a press that would read it again does nothing.
    press(&mut s, Press::NoPass, &v);
    assert!(s.flow().is_none());
    assert!(!s.holds().kept);
}

/// Invariant: A step back to the Account card drops the Result, a card later than the open one cannot be reached, and the Passphrase card reads the key again without the words.
/// Regression: A card is opened before the one before it is filled, or a step back keeps the old Result and the seed has to be typed again.
/// Owner: app
#[test]
fn a_step_back_drops_the_later_cards_and_rereads_the_key() {
    let v = TestView::device();
    let mut s = resulted(&v, Account::NativeSegwit);
    send(&mut s, FlowMsg::Open(Step::Account), &v);
    assert_eq!(open(&s), step::ACCOUNT);
    assert!(s.flow().unwrap().made.is_none());
    send(&mut s, FlowMsg::Open(Step::Result), &v);
    assert_eq!(open(&s), step::ACCOUNT, "the Result is not reached");

    send(&mut s, FlowMsg::Open(Step::Passphrase), &v);
    assert_eq!(open(&s), step::PASSPHRASE);
    assert!(s.flow().unwrap().facts.is_none());
    assert!(s.holds().kept, "the key stays, to be read again");
    press(&mut s, Press::NoPass, &v);
    assert_eq!(open(&s), step::ACCOUNT);
    assert!(s.flow().unwrap().facts.is_some());

    let mut fresh = blank(&v);
    send(
        &mut fresh,
        Msg::Own(Own::Begin {
            for_check: false,
            on_keys: false,
        }),
        &v,
    );
    send(&mut fresh, FlowMsg::Open(Step::Account), &v);
    assert_eq!(
        open(&fresh),
        step::SEED,
        "the Account card is not reached with no key"
    );
}

/// Invariant: A path that does not read keeps the flow on the Account card with the line that says why, and the path field takes only digits, h, ', / and at most 60 characters.
/// Regression: A mistyped path derives a key at a guessed path, or the field takes letters and the line under it is empty.
/// Owner: app
#[test]
fn a_path_that_does_not_read_is_refused_with_its_line() {
    let v = TestView::device();
    let mut s = read_plain(&v);
    press(&mut s, Press::Other, &v);
    type_in(&mut s, "84h//0hz", &v);
    assert_eq!(s.flow().unwrap().path.as_str(), "84h//0h");
    press(&mut s, Press::UsePath, &v);
    let f = s.flow().unwrap();
    assert!(matches!(
        f.problem,
        Some(Problem::Path(PathError::EmptyLevel))
    ));
    assert!(f.made.is_none());
    assert_eq!(open(&s), step::ACCOUNT);

    let mut s = read_plain(&v);
    press(&mut s, Press::Other, &v);
    type_in(&mut s, &"1".repeat(80), &v);
    assert_eq!(s.flow().unwrap().path.len(), 60);
}

/// Invariant: A path of eleven levels is refused as too deep with its line, and ten levels make a Result.
/// Regression: A path deeper than the field allows is derived anyway, or one at the limit is refused.
/// Owner: app
#[test]
fn eleven_levels_are_too_deep_and_ten_are_not() {
    let v = TestView::device();
    let mut s = read_plain(&v);
    press(&mut s, Press::Other, &v);
    type_in(&mut s, "1/2/3/4/5/6/7/8/9/10", &v);
    press(&mut s, Press::UsePath, &v);
    assert!(s.flow().unwrap().made.is_some());
    let mut s = read_plain(&v);
    press(&mut s, Press::Other, &v);
    type_in(&mut s, "1/2/3/4/5/6/7/8/9/10/11", &v);
    press(&mut s, Press::UsePath, &v);
    assert!(matches!(
        s.flow().unwrap().problem,
        Some(Problem::Path(PathError::TooDeep))
    ));
}

/// Invariant: Leaving the page drops the words typed on the grid, the passphrase and the key the check holds, and the flow with them.
/// Regression: A page left by Back or a tab change keeps the seed of a check in the feature for the next person to find.
/// Owner: app
#[test]
fn leaving_the_page_drops_words_passphrase_and_key() {
    let v = TestView::device();
    let mut s = opened(&v);
    press(&mut s, Press::Type, &v);
    send(&mut s, Msg::Own(Own::Key(Key::Char('a'))), &v);
    assert!(s.holds().typed);
    let _ = seen(<SeedChecks as Feature>::notice(
        &mut s,
        &Notice::Left,
        &v.ctx(),
    ));
    assert!(s.flow().is_none() && !s.holds().typed);
    let mut s = resulted(&v, Account::NativeSegwit);
    assert!(s.holds().kept);
    let _ = seen(<SeedChecks as Feature>::notice(
        &mut s,
        &Notice::Left,
        &v.ctx(),
    ));
    assert!(s.flow().is_none() && !s.holds().kept);
}

/// Invariant: Cancel ends the flow at once and leaves nothing: the words typed, the passphrase and the key the check holds are gone and the page is left as cancelled.
/// Regression: Cancel leaves the flow without clearing it, so the key of a check stays for the next person at the device.
/// Owner: app
#[test]
fn cancel_leaves_no_words_passphrase_or_key() {
    let v = TestView::device();
    let mut s = resulted(&v, Account::NativeSegwit);
    assert!(s.holds().kept);
    let fx = seen(<SeedChecks as Feature>::update(
        &mut s,
        FlowMsg::Cancel,
        &v.ctx(),
    ));
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Leave(Ending::Cancelled)]
    ));
    assert!(!s.holds().kept && !s.holds().typed);
    assert!(s.flow().is_none());
}

/// Invariant: Back goes to the card before and drops the cards after it, and from the Seed card it leaves the flow.
/// Regression: Back from the Result keeps the old Result, or from the Seed card does nothing, so a person is stuck on the first card.
/// Owner: app
#[test]
fn back_goes_to_the_card_before_and_leaves_from_the_first() {
    let v = TestView::device();
    let mut s = resulted(&v, Account::NativeSegwit);
    send(&mut s, FlowMsg::Back, &v);
    assert_eq!(open(&s), step::ACCOUNT);
    assert!(s.flow().unwrap().made.is_none());
    send(&mut s, FlowMsg::Back, &v);
    assert_eq!(open(&s), step::PASSPHRASE);
    assert!(s.holds().kept, "the key stays, to be read again");
    send(&mut s, FlowMsg::Back, &v);
    assert_eq!(open(&s), step::SEED);
    let fx = seen(<SeedChecks as Feature>::update(
        &mut s,
        FlowMsg::Back,
        &v.ctx(),
    ));
    assert!(matches!(fx.outs.as_slice(), [Out::Leave(Ending::Left)]));
}
