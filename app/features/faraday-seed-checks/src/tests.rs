//! My seed makes my wallet: the Seed, Passphrase, Account and Result cards, the refusals a stick
//! makes, the cards a step back drops, and what a lock leaves. The published vectors are
//! `tools/vectors/addresses` and, for Bitcoin Core's BIP-44 account, `tools/vectors/seed-check`
//! (all of Core's rows are read in core/faraday-bip/tests/it/core_accounts.rs).

use faraday_app_test::{TestView, seen};
use faraday_bip::keys::Network;
use faraday_kernel::{
    AtLock, Carried, Ending, FactsChanged, Feature, FlowMsg, FlowRefusal, Notice, route,
};
use faraday_pass_field as pass;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_text::secret::SecretText;

use crate::account::Account;
use crate::screen_tests::{drawn, fact, tap};
use faraday_strings::EN;

type Done = Result<faraday_kernel::KeyId, faraday_kernel::session::NotKept>;
use crate::flow::Flow;
use crate::flow::{Problem, step};
use crate::path::PathError;
use crate::{Field, Msg, Out, Own, Press, Refusal, SeedChecks, State, Step};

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

pub(crate) fn send(state: &mut State, msg: Msg, v: &TestView) {
    let _ = seen(<SeedChecks as Feature>::update(state, msg, &v.ctx()));
}

pub(crate) fn press(state: &mut State, p: Press, v: &TestView) {
    send(state, Msg::Own(Own::Press(p)), v);
}

/// A key typed in the passphrase box the caret is in.
fn pass_key(state: &mut State, key: Key, by: KeyBy, v: &TestView) {
    send(state, Msg::Own(Own::Key(Field::Pass, Typed { key, by })), v);
}

fn type_in(state: &mut State, text: &str, v: &TestView) {
    for c in text.chars() {
        send(
            state,
            Msg::Own(Own::Key(
                Field::Path,
                Typed {
                    key: Key::Char(c),
                    by: KeyBy::Hardware,
                },
            )),
            v,
        );
    }
}

/// A flow opened on the words of a file (the Passphrase card is open).
pub(crate) fn opened(v: &TestView) -> State {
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
pub(crate) fn read_plain(v: &TestView) -> State {
    let mut s = opened(v);
    assert!(tap(&mut s, v, EN.seed_check_no_passphrase));
    s
}

/// A flow at the Result of `account`.
pub(crate) fn resulted(v: &TestView, account: Account) -> State {
    let mut s = read_plain(v);
    assert!(tap(&mut s, v, account.name()));
    s
}

fn open(s: &State) -> u8 {
    s.flow().map(|f| f.open).unwrap_or(u8::MAX)
}

/// Invariant: Each account of the published test seed shows what is published for it: BIP-84's, BIP-86's and, on a test network, BIP-49's key and first addresses as their standards give them, BIP-44's and BIP-48's as Bitcoin Core derives them; a cosigner's key shows no address.
/// Regression: An account is derived at the wrong purpose, coin type or script, or the change address is read from the receive chain, so the Result shows a key or an address that is not the wallet app's.
/// Owner: app
#[test]
fn each_account_shows_its_published_key_and_addresses() {
    let json = |t: &str| serde_json::from_str::<serde_json::Value>(t).expect("the vectors");
    let core = json(include_str!(
        "../../../../tools/vectors/seed-check/vectors.json"
    ));
    let bips = json(include_str!(
        "../../../../tools/vectors/addresses/vectors.json"
    ));
    let text = |v: &serde_json::Value| v.as_str().map(str::to_owned);
    // The key and the first receive and change addresses, each where it is published.
    let published = |account: Account| match account {
        Account::Legacy | Account::Multisig => {
            assert_eq!(core["phrase"].as_str(), Some(ABOUT));
            let row = &core[if account == Account::Legacy {
                "bip44"
            } else {
                "bip48"
            }];
            [
                text(&row["xpub"]),
                text(&row["receive"]),
                text(&row["change"]),
            ]
        }
        Account::NativeSegwit | Account::Taproot | Account::NestedSegwit => {
            let purpose = match account {
                Account::NestedSegwit => 49,
                Account::Taproot => 86,
                _ => 84,
            };
            let rows = bips["accounts"].as_array().expect("accounts");
            let row = rows
                .iter()
                .find(|r| r["purpose"] == purpose)
                .expect("a row");
            assert_eq!(row["mnemonic"].as_str(), Some(ABOUT));
            let first = |chain: u32| {
                let all = row["addresses"].as_array().expect("addresses");
                let at = |a: &&serde_json::Value| a["change"] == chain && a["index"] == 0;
                all.iter().find(at).and_then(|a| text(&a["address"]))
            };
            [text(&row["xpub"]), first(0), first(1)]
        }
    };
    for account in crate::account::ACCOUNTS {
        let network = match account {
            Account::NestedSegwit => Network::Testnet,
            _ => Network::Mainnet,
        };
        let v = TestView::device_on(network).with_selftest_passed();
        let mut s = resulted(&v, account);
        // Core writes a cosigner's key plain; the Result draws its SLIP-132 spelling first.
        if account == Account::Multisig {
            press(&mut s, Press::Spelling(true), &v);
        }
        let d = drawn(&s, &v);
        let name = account.name();
        let [xpub, receive, change] = published(account);
        assert!(xpub.is_some(), "{name}");
        assert_eq!(fact(&d, EN.seed_check_xpub), xpub.as_deref(), "{name}");
        assert_eq!(
            fact(&d, EN.seed_check_receive),
            receive.as_deref(),
            "{name}"
        );
        // BIP-49 publishes no change address.
        if account != Account::NestedSegwit {
            assert_eq!(
                fact(&d, EN.seed_check_change_address),
                change.as_deref(),
                "{name}"
            );
        }
    }
}

/// Invariant: With a stick in the way, Open from a file, adding a passphrase, a press on the passphrase fields and using a typed passphrase are refused, and a stick with the Seed card plain refuses nothing else.
/// Regression: A passphrase or a seed is taken while a stick that can read the device's memory is in, so a key is typed with a stick attached.
/// Owner: app
#[test]
fn a_stick_in_the_way_refuses_the_secret_entries() {
    let none = TestView::device().with_selftest_passed();
    let stick = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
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
    pass_key(&mut s, Key::Char('x'), KeyBy::Screen, &none);
    assert!(<SeedChecks as Feature>::refuses(&s, &use_pass, &none.ctx().view).is_none());
    assert!(matches!(
        <SeedChecks as Feature>::refuses(&s, &use_pass, &stick.ctx().view),
        Some(FlowRefusal::Own(Refusal::Stick(_)))
    ));
    assert!(
        <SeedChecks as Feature>::refuses(
            &s,
            &Msg::Own(Own::Press(Press::NoPass)),
            &stick.ctx().view
        )
        .is_none()
    );
}

/// Invariant: A passphrase typed on a hardware keyboard, in both boxes, is used only once the person has looked at it: until the eye is opened neither Continue nor Enter reads a key.
/// Regression: Enter went past the refusal the button has, so a passphrase mistyped the same way twice read another key than the wallet's.
/// Owner: app
#[test]
fn a_passphrase_typed_on_a_hardware_keyboard_is_used_only_once_looked_at() {
    let v = TestView::device().with_selftest_passed();
    let mut s = opened(&v);
    press(&mut s, Press::AddPass, &v);
    for which in [pass::Which::First, pass::Which::Again] {
        press(&mut s, Press::Pass(pass::Press::Box(which)), &v);
        pass_key(&mut s, Key::Char('x'), KeyBy::Hardware, &v);
    }
    let reads = |s: &mut State| {
        let _ = seen(route::<SeedChecks>(s, FlowMsg::Forward, &v.ctx()));
        pass_key(s, Key::Enter, KeyBy::Hardware, &v);
        s.flow().is_some_and(|f| f.facts.is_some())
    };
    assert!(!reads(&mut s));
    press(&mut s, Press::Pass(pass::Press::Eye), &v);
    assert!(reads(&mut s));
}

/// Invariant: Before the self-test has passed, the words read on No passphrase give no key: the check's store refuses them as a key load is refused, and the Account card does not open.
/// Regression: The check's own key store was told the stick alone, so a seed was read before the self-test passed.
/// Owner: app
#[test]
fn a_failed_self_test_reads_no_seed() {
    let failed = TestView::device();
    let mut s = opened(&failed);
    assert!(tap(&mut s, &failed, EN.seed_check_no_passphrase));
    let f = s.flow().unwrap();
    assert!(f.facts.is_none());
    assert_ne!(f.open, step::ACCOUNT);
    assert!(matches!(
        f.problem,
        Some(Problem::Keys(faraday_keys::Refusal::SelfTest))
    ));
    let ready = TestView::device().with_selftest_passed();
    let s = read_plain(&ready);
    assert!(s.flow().is_some_and(|f| f.facts.is_some()));
}

/// Invariant: A stick arriving while the Passphrase card waits clears the words and the passphrase typed and returns to the Seed card.
/// Regression: Words and a passphrase stay typed on the screen when a stick is plugged in, readable by what is on it.
/// Owner: app
#[test]
fn a_stick_arriving_clears_the_words_and_passphrase() {
    let none = TestView::device().with_selftest_passed();
    let stick = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let mut s = opened(&none);
    press(&mut s, Press::AddPass, &none);
    send(
        &mut s,
        Msg::Own(Own::Key(
            Field::Pass,
            Typed {
                key: Key::Char('x'),
                by: KeyBy::Hardware,
            },
        )),
        &none,
    );
    assert!(s.holds().typed);
    faraday_kernel::AtLock::stick_arrived(&mut s);
    let _ = seen(<SeedChecks as Feature>::notice(
        &mut s,
        &Notice::Facts(FactsChanged::Sticks),
        &stick.ctx(),
    ));
    assert!(!s.holds().typed);
    assert_eq!(open(&s), step::SEED);
}

/// Invariant: A stick arriving while the Passphrase card waits to read the key again leaves the flow holding no key: the card is gone, so nothing may keep the check.
/// Regression: The key stayed held after the card that reached it was left for the Seed card.
/// Owner: app
#[test]
fn a_stick_arriving_on_a_reread_card_drops_the_key() {
    let none = TestView::device().with_selftest_passed();
    let stick = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let mut s = resulted(&none, Account::NativeSegwit);
    send(&mut s, FlowMsg::Open(Step::Passphrase), &none);
    assert_eq!(open(&s), step::PASSPHRASE);
    assert!(s.holds().kept);
    let _ = seen(<SeedChecks as Feature>::notice(
        &mut s,
        &Notice::Facts(FactsChanged::Sticks),
        &stick.ctx(),
    ));
    assert_eq!(open(&s), step::SEED);
    assert!(!s.holds().kept);
}

/// Invariant: A lock leaves nothing: the words, the passphrase typed and the key the check holds are gone, and reading the Passphrase card again finds no key.
/// Regression: A lock leaves the seed of a check in the flow, so the next person at the device reads a key's account.
/// Owner: app
#[test]
fn a_lock_leaves_no_words_passphrase_or_key() {
    let v = TestView::device().with_selftest_passed();
    let mut s = opened(&v);
    press(&mut s, Press::AddPass, &v);
    send(
        &mut s,
        Msg::Own(Own::Key(
            Field::Pass,
            Typed {
                key: Key::Char('x'),
                by: KeyBy::Hardware,
            },
        )),
        &v,
    );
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
    let v = TestView::device().with_selftest_passed();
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

/// Invariant: A path typed that does not read makes no Result and leaves the Account card open with the reason.
/// Regression: A mistyped path derives a key at a guessed path, or starts the check again and drops the key read.
/// Owner: app
#[test]
fn a_path_that_does_not_read_makes_no_result() {
    let v = TestView::device().with_selftest_passed();
    let mut s = read_plain(&v);
    press(&mut s, Press::Other, &v);
    type_in(&mut s, "84h//0h", &v);
    press(&mut s, Press::UsePath, &v);
    let f = s.flow().unwrap();
    assert!(matches!(
        f.problem,
        Some(Problem::Path(PathError::EmptyLevel))
    ));
    assert!(f.made.is_none());
    assert_eq!(open(&s), step::ACCOUNT);
    assert!(s.holds().kept, "the key read stays");
}

/// Invariant: A path reads as a wallet app writes it (m/ or not, h or ', the master alone), to ten levels and indexes below 2^31, and any other text is refused with its own reason.
/// Regression: A hardened mark is dropped, so the path reads as another one, or an index past the last is taken as a hardened one's.
/// Owner: app
#[test]
fn a_typed_path_reads_in_each_form_and_refuses_what_is_no_path() {
    let read = |t: &str| crate::path::read(t).map(|p| p.to_string());
    let deep = |n: usize| vec!["1"; n].join("/");
    for (typed, path) in [
        ("m/84h/0'/3", "84'/0'/3"),
        ("84h/0h", "84'/0'"),
        ("m", ""),
        ("", ""),
        ("2147483647h/2147483647", "2147483647'/2147483647"),
        (deep(10).as_str(), deep(10).as_str()),
    ] {
        assert_eq!(read(typed).as_deref(), Ok(path), "{typed}");
    }
    for (typed, why) in [
        ("84h//0h", PathError::EmptyLevel),
        ("/84h", PathError::EmptyLevel),
        ("84h/", PathError::Unfinished),
        ("h/0", PathError::NotANumber),
        ("8x", PathError::NotANumber),
        ("2147483648", PathError::IndexTooLarge),
        ("2147483648h", PathError::IndexTooLarge),
        ("99999999999", PathError::IndexTooLarge),
        (deep(11).as_str(), PathError::TooDeep),
    ] {
        assert_eq!(read(typed), Err(why), "{typed}");
    }
}

/// Invariant: Cancel ends the flow at once and leaves nothing: the words typed, the passphrase and the key the check holds are gone and the page is left as cancelled.
/// Regression: Cancel leaves the flow without clearing it, so the key of a check stays for the next person at the device.
/// Owner: app
#[test]
fn cancel_leaves_no_words_passphrase_or_key() {
    let v = TestView::device().with_selftest_passed();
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
    let v = TestView::device().with_selftest_passed();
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

/// The change Keep this key sent, and the reply that turns the session's answer into the flow's message.
fn kept_change(
    s: &mut State,
    v: &TestView,
) -> (
    faraday_kernel::session::KeepCheck,
    faraday_kernel::effects::ChangeReply<Msg>,
) {
    let mut fx = seen(<SeedChecks as Feature>::update(
        s,
        Msg::Own(Own::Press(Press::Keep)),
        &v.ctx(),
    ));
    assert_eq!(fx.changes.len(), 1, "one change went to the session");
    let (any, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let faraday_kernel::shared::AnyChange::Session(faraday_kernel::session::Change::KeepCheck(
        keep,
    )) = any
    else {
        panic!("Keep this key sends the check");
    };
    (keep, reply)
}

fn answered(reply: faraday_kernel::effects::ChangeReply<Msg>, done: Done) -> Msg {
    reply(faraday_kernel::shared::Done::Session(
        faraday_kernel::session::Done::KeepCheck(done),
    ))
    .0
}

/// Invariant: Keep this key moves the check out of the flow in whole, and the session's answer that the key is kept ends the flow as Done does, with nothing held.
/// Regression: Keep leaves a copy of the seed in the flow after it went to the session, or the flow stays open on the Result after the key is kept.
/// Owner: app
#[test]
fn keep_moves_the_check_and_ends_the_flow_when_kept() {
    let v = TestView::device().with_selftest_passed();
    let mut s = resulted(&v, Account::NativeSegwit);
    let (_taken, reply) = kept_change(&mut s, &v);
    assert!(!s.holds().kept, "the check left the flow");
    assert!(s.flow().is_some(), "the Result stays until the answer");
    let msg = answered(reply, Ok(faraday_kernel::KeyId::minted(1)));
    let fx = seen(<SeedChecks as Feature>::update(&mut s, msg, &v.ctx()));
    assert!(matches!(fx.outs.as_slice(), [Out::Leave(Ending::Finished)]));
    assert!(s.flow().is_none());
}

/// Invariant: Keep this key refused by the session shows the refusal and gives the check back, so the Result stays and the key can be tried again.
/// Regression: A refused Keep loses the check, so the Result stays with no key behind it.
/// Owner: app
#[test]
fn a_refused_keep_shows_the_refusal_and_holds_the_check_again() {
    let v = TestView::device().with_selftest_passed();
    let mut s = resulted(&v, Account::NativeSegwit);
    let fp = s
        .flow()
        .and_then(|f| f.facts)
        .map(|f| f.fingerprint)
        .unwrap();
    let (taken, reply) = kept_change(&mut s, &v);
    let no = faraday_kernel::session::NotKept {
        why: faraday_keys::Refusal::Duplicate(fp),
        check: Some(taken.0),
    };
    let msg = answered(reply, Err(no));
    send(&mut s, msg, &v);
    assert!(s.holds().kept, "the check is held again");
    let f = s.flow().unwrap();
    assert_eq!(f.open, step::RESULT);
    assert!(matches!(
        f.problem,
        Some(Problem::Keys(faraday_keys::Refusal::Duplicate(_)))
    ));
    // Tried again, it goes once more.
    let _ = kept_change(&mut s, &v);
}

/// Invariant: An answer to a Keep of a flow that was cancelled is dropped, even where a new flow has sent its own Keep since, and the check it carries is wiped, not held by the new flow.
/// Regression: A late answer ends or refuses the flow a person has begun again, or puts the old seed in it.
/// Owner: app
#[test]
fn a_late_answer_to_keep_is_dropped() {
    let v = TestView::device().with_selftest_passed();
    let mut s = resulted(&v, Account::NativeSegwit);
    let fp = s
        .flow()
        .and_then(|f| f.facts)
        .map(|f| f.fingerprint)
        .unwrap();
    let (taken, stale) = kept_change(&mut s, &v);
    send(&mut s, FlowMsg::Cancel, &v);
    // The same runner opens the flow again on the words of a file.
    send(
        &mut s,
        Msg::Own(Own::OpenFile {
            words: Some(SecretText::of(ABOUT)),
            on_keys: false,
        }),
        &v,
    );
    press(&mut s, Press::NoPass, &v);
    press(&mut s, Press::Pick(Account::NativeSegwit), &v);
    let (_own, fresh) = kept_change(&mut s, &v);
    let no = faraday_kernel::session::NotKept {
        why: faraday_keys::Refusal::Duplicate(fp),
        check: Some(taken.0),
    };
    let msg = answered(stale, Err(no));
    let fx = seen(<SeedChecks as Feature>::update(&mut s, msg, &v.ctx()));
    assert!(fx.outs.is_empty());
    assert!(!s.holds().kept, "the old seed is not in the flow");
    assert!(s.flow().unwrap().problem.is_none());
    // The answer to the Keep it sent still ends it.
    let msg = answered(fresh, Ok(faraday_kernel::KeyId::minted(1)));
    let fx = seen(<SeedChecks as Feature>::update(&mut s, msg, &v.ctx()));
    assert!(matches!(fx.outs.as_slice(), [Out::Leave(Ending::Finished)]));
}

/// Invariant: A file Files hands to the check opens it on what the file holds: a file with notes on its numbered words, on those words; a share's file, on its form with the share in; any other, on the Seed card with nothing taken.
/// Regression: The file's text was read whole as words, so a backup file with a line of notes, or a share, was refused as no seed.
/// Owner: app
#[test]
fn a_file_opens_the_check_on_what_it_holds() {
    let v = TestView::device().with_selftest_passed();
    let from = |text: &str| {
        let mut s = blank(&v);
        let mut fx = seen(<SeedChecks as Feature>::update(
            &mut s,
            Msg::Own(Own::File(faraday_kernel::FileId::minted(1))),
            &v.ctx(),
        ));
        let (_, reply) = faraday_app_test::changed(fx.changes.remove(0));
        let bytes = faraday_port::bytes::Bytes::new(text.as_bytes().to_vec());
        let msg = reply(faraday_kernel::shared::Done::Session(
            faraday_kernel::session::Done::ReadFile(Ok(bytes)),
        ))
        .0;
        send(&mut s, msg, &v);
        s
    };
    let numbered: String = ABOUT
        .split(' ')
        .enumerate()
        .map(|(n, w)| format!("{}. {w}\n", n + 1))
        .collect();
    let s = from(&format!("# My wallet, written 2024\n{numbered}"));
    assert_eq!(open(&s), step::PASSPHRASE);
    assert_eq!(s.flow().map(|f| f.words.as_str()), Some(ABOUT));

    let s = from(&format!("{}\n", crate::parts_tests::SHARES[0]));
    assert_eq!(open(&s), step::SEED);
    assert_eq!(s.flow().map(|f| f.parts.count(f.ways.form())), Some(1));

    let s = from("a shopping list");
    assert_eq!(open(&s), step::SEED);
    assert!(!s.holds().any());
}

/// Invariant: Keep this key is refused before the self-test has passed and while a stick is in the way, and sends nothing.
/// Regression: A key is kept with a stick attached or before the self-test, which Add a key refuses.
/// Owner: app
#[test]
fn keep_is_refused_before_the_self_test_and_with_a_stick() {
    let early = TestView::device();
    let stick = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let ready = TestView::device().with_selftest_passed();
    let s = resulted(&ready, Account::NativeSegwit);
    let keep = Msg::Own(Own::Press(Press::Keep));
    assert!(matches!(
        <SeedChecks as Feature>::refuses(&s, &keep, &early.ctx().view),
        Some(FlowRefusal::Own(Refusal::SelfTest))
    ));
    assert!(matches!(
        <SeedChecks as Feature>::refuses(&s, &keep, &stick.ctx().view),
        Some(FlowRefusal::Own(Refusal::Stick(_)))
    ));
    assert!(<SeedChecks as Feature>::refuses(&s, &keep, &ready.ctx().view).is_none());
}

/// Invariant: Practice's sample seed is refused on the Seed card before the self-test has passed and while a stick is in the way, as a seed typed there is.
/// Regression: The sample's words were taken with a stick in, or before the self-test (main's `seed_sample_shown`).
/// Owner: app
#[test]
fn the_sample_seed_waits_for_the_self_test_and_the_stick() {
    let ready = TestView::demo().with_selftest_passed();
    let stick = TestView::demo()
        .with_selftest_passed()
        .with_stick_attached();
    let s = crate::screen_tests::begun(&ready, false);
    let sample = Msg::Own(Own::Press(Press::Sample));
    let refused = |v: &TestView| <SeedChecks as Feature>::refuses(&s, &sample, &v.ctx().view);
    assert!(matches!(
        refused(&TestView::demo()),
        Some(FlowRefusal::Own(Refusal::SelfTest))
    ));
    assert!(matches!(
        refused(&stick),
        Some(FlowRefusal::Own(Refusal::Stick(_)))
    ));
    assert!(refused(&ready).is_none());
}
