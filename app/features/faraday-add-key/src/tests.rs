//! Add a key's rules: the words typed must be on the list and make a mnemonic before a key is
//! sent, every way of adding meets the refusals, a share set is ready only at its threshold, a
//! key already loaded is refused with its text, and a lock leaves nothing typed.

use faraday_app_test::{TestView, answer, changed, done, seen};
use faraday_kernel::session::{self, KeyInput, VaultKeyRefusal};
use faraday_kernel::{AnyChange, AtLock, Done, Feature, Notice, route};
use faraday_port::event::Key;

use faraday_forms::Form;
use faraday_pass_field as pass;
use faraday_text::secret::SecretText;

use crate::{AddKey, Msg, Out, Press, Refusal, State};

fn type_text(state: &mut State, text: &str) {
    let view = TestView::device();
    for c in text.chars() {
        let _ = route::<AddKey>(state, Msg::Key(Key::Char(c)), &view.ctx());
    }
}

const SHARE_A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
const SHARE_C: &str = "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";
const OTHER_SEED: &str = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";
const SLIP_A: &str = "shadow pistol academic always adequate wildlife fancy gross oasis cylinder mustang wrist rescue view short owner flip making coding armed";
const SLIP_B: &str = "shadow pistol academic acid actress prayer class unknown daughter sweater depict flip twice unkind craft early superior advocate guest smoking";

fn choose(state: &mut State, form: Form, view: &TestView) {
    let press = Press::Ways(faraday_ways_in::Press::Form(form.code()));
    let _ = route::<AddKey>(state, Msg::Press(press), &view.ctx());
}

fn press(state: &mut State, press: Press, view: &TestView) -> usize {
    seen(route::<AddKey>(state, Msg::Press(press), &view.ctx()))
        .changes
        .len()
}

fn enter(state: &mut State, view: &TestView) -> usize {
    seen(route::<AddKey>(state, Msg::Key(Key::Enter), &view.ctx()))
        .changes
        .len()
}

/// The key a press sent the session, with its passphrase; `None` where it sent none.
fn sent(state: &mut State, by: Msg, view: &TestView) -> Option<(KeyInput, String)> {
    let mut fx = seen(route::<AddKey>(state, by, &view.ctx()));
    assert!(fx.changes.len() < 2);
    let (change, _) = changed(fx.changes.pop()?);
    let AnyChange::Session(session::Change::AddKey(add)) = change else {
        panic!("a key is added");
    };
    let pass = add.passphrase.map(|p| p.as_str().to_owned());
    Some((add.key, pass.unwrap_or_default()))
}

/// Two codex32 secrets of one identifier: two strings at one index, each a whole key.
#[allow(
    clippy::disallowed_methods,
    reason = "two made-up secrets of one identifier, for two strings at one index"
)]
fn two_secrets() -> [String; 2] {
    [[1; 16], [2; 16]].map(|seed| {
        let made = faraday_bip::codex32::Codex32::from_seed(2, *b"name", &seed);
        made.expect("a secret").encode().as_str().to_owned()
    })
}

/// Invariant: A lock leaves nothing typed: the words, the passphrase, the line, the parts and a string held in a clash are gone and the state holds nothing.
/// Regression: A lock leaves a typed passphrase, line, part or clash behind, so the next person reads a key's secret on Add a key.
/// Owner: app
#[test]
fn a_lock_leaves_nothing_typed() {
    let view = TestView::device();
    // The words and a passphrase.
    let mut s = State::new();
    type_text(&mut s, "abandon ability ");
    let _ = press(&mut s, Press::Passphrase, &view);
    type_text(&mut s, "p");
    assert!(s.holds().typed);
    s.at_lock();
    assert!(!s.holds().any());
    // The words alone: nothing else holds a secret, so the lock alone must forget them.
    let mut s = State::new();
    type_text(&mut s, "abandon ability ");
    assert!(s.holds().typed && s.holds_any());
    s.at_lock();
    assert!(!s.holds_any() && !s.holds().any());
    // A passphrase alone.
    let mut s = State::new();
    let _ = press(&mut s, Press::Passphrase, &view);
    type_text(&mut s, "p");
    assert!(s.holds().typed);
    s.at_lock();
    assert!(!s.holds().any());
    // A line half typed.
    let mut s = State::new();
    choose(&mut s, Form::Codex32, &view);
    type_text(&mut s, "ms12");
    assert!(s.holds().typed);
    s.at_lock();
    assert!(!s.holds().any());
    // Parts taken.
    let mut s = State::new();
    choose(&mut s, Form::Codex32, &view);
    type_text(&mut s, SHARE_A);
    let _ = press(&mut s, Press::Part, &view);
    assert!(s.holds().typed);
    s.at_lock();
    assert!(!s.holds().any());
    // A string held for its answer.
    let mut s = State::new();
    choose(&mut s, Form::Codex32, &view);
    for string in two_secrets() {
        type_text(&mut s, &string);
        let _ = press(&mut s, Press::Part, &view);
    }
    assert!(s.clash.is_some() && s.holds().typed);
    s.at_lock();
    assert!(!s.holds().any());
}

/// Invariant: A word that is not on the list is refused with its place, and no key is sent.
/// Regression: Words go to the session unchecked, so a typo is worded as a bad checksum.
/// Owner: app
#[test]
fn a_word_not_on_the_list_sends_no_key() {
    let view = TestView::device().with_selftest_passed();
    let mut s = State::new();
    type_text(&mut s, "abandon zzzz ");
    let fx = route::<AddKey>(&mut s, Msg::Press(Press::Add), &view.ctx());
    assert!(seen(fx).changes.is_empty(), "no change went to the session");
    assert!(matches!(
        s.problem,
        Some(crate::state::Problem::NotInList { at: 2, language: 0 })
    ));
}

const ABANDON: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about ";
const SEED: faraday_testkit::TestSeed = faraday_testkit::TestSeed {
    name: "abandon",
    words: "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
};

/// Invariant: Twelve words on the list whose checksum fails send no key, and the refusal is the mnemonic's; the same words with the right last word send one change to the session.
/// Regression: A mnemonic that fails its checksum is sent to the session, which words the refusal as an unreadable key.
/// Owner: app
#[test]
fn only_words_that_check_are_sent() {
    let view = TestView::device().with_selftest_passed();
    let mut s = State::new();
    type_text(&mut s, &ABANDON.replace("about ", "abandon "));
    let fx = route::<AddKey>(&mut s, Msg::Press(Press::Add), &view.ctx());
    assert!(seen(fx).changes.is_empty());
    assert!(matches!(
        s.problem,
        Some(crate::state::Problem::Mnemonic(_))
    ));
    let mut s = State::new();
    type_text(&mut s, ABANDON);
    let fx = route::<AddKey>(&mut s, Msg::Press(Press::Add), &view.ctx());
    assert_eq!(seen(fx).changes.len(), 1);
    assert!(s.adding());
}

/// Invariant: No press that loads a key or opens a code of one goes through before the self-test has passed: Add key on the words and on a set of parts, Load from vault and a Krux code's scan are refused with that reason.
/// Regression: Add key goes through before the self-test, so a key is loaded on a device that has not checked itself.
/// Owner: app
#[test]
fn add_key_is_refused_before_the_self_test() {
    let view = TestView::device();
    let mut s = State::new();
    type_text(&mut s, ABANDON);
    let fp = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    for by in [Press::Add, Press::Recover, Press::LoadFromVault(fp)] {
        assert!(matches!(
            AddKey::refuses(&s, &Msg::Press(by.clone()), &view.ctx().view),
            Some(Refusal::SelfTest)
        ));
        let fx = seen(route::<AddKey>(&mut s, Msg::Press(by), &view.ctx()));
        assert!(fx.changes.is_empty() && fx.refused.len() == 1);
    }
    choose(&mut s, Form::Krux, &view);
    let scan = Msg::Press(Press::KruxScan);
    let fx = seen(route::<AddKey>(&mut s, scan, &view.ctx()));
    assert!(fx.outs.is_empty() && fx.refused.len() == 1);
}

/// Invariant: With a stick in, no key loads, by the button, by Enter or as a seed scanned or read from a file, and the words typed before it stay to be added once it is out.
/// Regression: A key loads while a stick is attached, past the one rule that keeps a stick and a key apart.
/// Owner: app
#[test]
fn no_key_loads_with_a_stick_in() {
    let stick = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let mut s = State::new();
    type_text(&mut s, ABANDON);
    let words = || SecretText::of(ABANDON.trim());
    assert!(matches!(
        AddKey::refuses(&s, &Msg::Press(Press::Add), &stick.ctx().view),
        Some(Refusal::Stick(_))
    ));
    assert_eq!(press(&mut s, Press::Add, &stick), 0);
    assert_eq!(enter(&mut s, &stick), 0);
    let out = TestView::device().with_selftest_passed();
    assert_eq!(press(&mut s, Press::Add, &out), 1, "the words stayed");
    for scanned in [
        Msg::Entered {
            words: words(),
            passphrase: SecretText::new(),
        },
        Msg::Typed {
            words: words(),
            passphrase: SecretText::new(),
        },
    ] {
        assert!(sent(&mut State::new(), scanned, &stick).is_none());
    }
}

/// Invariant: The key sent is the one typed: the words in their order and the passphrase beside them, and Electrum's words as Electrum's with their extension.
/// Regression: The passphrase of the pair's repeat, of another form or none goes with the words, or Electrum's words are sent as BIP-39's, so another key loads than the one typed.
/// Owner: app
#[test]
fn the_key_sent_is_the_one_typed() {
    const SEGWIT: &str =
        "bitter grass shiver impose acquire brush forget axis eager alone wine silver";
    let view = TestView::device().with_selftest_passed();
    for (form, words) in [(Form::Words, ABANDON.trim()), (Form::Electrum, SEGWIT)] {
        let mut s = State::new();
        // A passphrase typed for the form left is not the next one's.
        let fill = |s: &mut State, text: &str| {
            let ctx = view.ctx();
            let first = pass::Msg::FillFirst(SecretText::of(text));
            let _ = pass::update(&mut s.pass, first, &ctx);
            let again = pass::Msg::FillAgain(SecretText::of(text));
            let _ = pass::update(&mut s.pass, again, &ctx);
        };
        fill(&mut s, "left");
        choose(&mut s, form, &view);
        type_text(&mut s, &format!("{words} "));
        let mut plain = State::new();
        choose(&mut plain, form, &view);
        type_text(&mut plain, &format!("{words} "));
        fill(&mut s, "one two");
        for (s, pass) in [(&mut s, "one two"), (&mut plain, "")] {
            let (key, with) = sent(s, Msg::Press(Press::Add), &view).expect("a key is sent");
            assert_eq!(with, pass);
            match (form, key) {
                (Form::Words, KeyInput::Words(w)) | (Form::Electrum, KeyInput::Electrum(w)) => {
                    assert_eq!(w.as_str(), words);
                }
                _ => panic!("{form:?} is sent as another"),
            }
        }
    }
}

/// Invariant: Every way of adding a key meets the refusals of the buttons: Enter on the grid before the self-test, on the xprv line, and on the string that completes a codex32 set send no key.
/// Regression: A hardware Enter skips the refusals, so a key is loaded on a device that has not checked itself.
/// Owner: app
#[test]
fn enter_before_the_self_test_sends_no_key() {
    let view = TestView::device();
    let mut s = State::new();
    type_text(&mut s, ABANDON);
    assert_eq!(enter(&mut s, &view), 0, "the grid");
    assert!(!s.adding());
    let mut s = State::new();
    choose(&mut s, Form::Xprv, &view);
    type_text(&mut s, "xprv9s21ZrQH143K");
    assert_eq!(enter(&mut s, &view), 0, "the xprv line");
    let mut s = State::new();
    choose(&mut s, Form::Codex32, &view);
    type_text(&mut s, OTHER_SEED);
    assert_eq!(enter(&mut s, &view), 0, "the string that completes the set");
    assert!(!s.adding());
    // Once the self-test has passed the same Enter sends the key.
    let view = TestView::device().with_selftest_passed();
    let mut s = State::new();
    type_text(&mut s, ABANDON);
    assert_eq!(enter(&mut s, &view), 1);
}

/// Invariant: Enter in the passphrase pair sends no key while the repeat is empty or differs, whatever the eye holds, and sends it once the two agree; and none while a hardware-typed passphrase's eye has not been opened.
/// Regression: Enter in the repeat adds the key past the pair, so a typo in the passphrase makes another key with no way to see it. The first two cases were typed on the hardware keyboard, so the unopened eye refused them and the differ check could be removed unseen.
/// Owner: app
#[test]
fn enter_in_the_pair_sends_no_key_until_it_agrees() {
    let view = TestView::device().with_selftest_passed();
    let ctx = view.ctx();
    let again = Press::Pass(pass::Press::Box(pass::Which::Again));
    // The pair is filled, so the eye never waits and only the pair decides Enter in the repeat.
    let filled = |first: &str, repeat: &str| {
        let mut s = State::new();
        type_text(&mut s, ABANDON);
        let _ = press(&mut s, Press::Passphrase, &view);
        let _ = pass::update(
            &mut s.pass,
            pass::Msg::FillFirst(SecretText::of(first)),
            &ctx,
        );
        let _ = pass::update(
            &mut s.pass,
            pass::Msg::FillAgain(SecretText::of(repeat)),
            &ctx,
        );
        let _ = press(&mut s, again.clone(), &view);
        s
    };
    let mut s = filled("one", "");
    assert_eq!(enter(&mut s, &view), 0, "the repeat is empty");
    let mut s = filled("one", "two");
    assert_eq!(enter(&mut s, &view), 0, "the repeat differs");
    let mut s = filled("one", "one");
    assert_eq!(enter(&mut s, &view), 1, "the pair agrees");
    // Agreeing, but typed on a hardware keyboard with the eye never opened.
    let mut s = State::new();
    type_text(&mut s, ABANDON);
    let _ = press(&mut s, Press::Passphrase, &view);
    type_text(&mut s, "one");
    let _ = enter(&mut s, &view);
    type_text(&mut s, "one");
    assert_eq!(enter(&mut s, &view), 0, "the eye is unopened");
}

/// Invariant: Add share that completes a codex32 set makes the key, and Replace that completes it does the same.
/// Regression: Add share at the threshold leaves the key unmade, so the next string meets the session's share-count refusal.
/// Owner: app
#[test]
fn add_share_at_the_threshold_makes_the_key() {
    let view = TestView::device().with_selftest_passed();
    let mut s = State::new();
    choose(&mut s, Form::Codex32, &view);
    type_text(&mut s, SHARE_A);
    assert_eq!(press(&mut s, Press::Part, &view), 0, "one string of two");
    type_text(&mut s, SHARE_C);
    assert_eq!(press(&mut s, Press::Part, &view), 1, "the second makes it");
    assert!(s.adding());
    // A whole secret the session refused, then another at its index: Keep sends nothing, and
    // Replace sends the other alone.
    let [one, two] = two_secrets();
    let mut s = State::new();
    choose(&mut s, Form::Codex32, &view);
    type_text(&mut s, &one);
    assert_eq!(press(&mut s, Press::Part, &view), 1);
    let refused = Msg::Added(Err(faraday_keys::Refusal::NotAllowed(
        faraday_text::Text::of("no"),
    )));
    let _ = route::<AddKey>(&mut s, refused, &view.ctx());
    for answer in [Press::Keep, Press::Replace] {
        type_text(&mut s, &two);
        assert!(s.typed(), "nothing waits for an answer");
        assert_eq!(press(&mut s, Press::Part, &view), 0, "it waits");
        let keep = answer == Press::Keep;
        let key = sent(&mut s, Msg::Press(answer), &view).map(|(key, _)| key);
        match key {
            None => assert!(keep),
            Some(KeyInput::Shares(strings)) => {
                assert!(!keep && strings.len() == 1 && strings[0].as_str() == two);
            }
            Some(_) => panic!("a codex32 set is sent as its strings"),
        }
    }
}

/// Invariant: A key already loaded that came by a form other than words is refused with its text, and the words path takes it as given.
/// Regression: Every form takes a loaded key as given, so the form resets without a word where a refusal is owed.
/// Owner: app
#[test]
fn a_key_loaded_already_is_refused_except_for_words() {
    let view = TestView::device().with_selftest_passed();
    let fp = faraday_bip::keys::Fingerprint([1, 2, 3, 4]);
    let dup = || Msg::Added(Err(faraday_keys::Refusal::Duplicate(fp)));
    let mut s = State::new();
    choose(&mut s, Form::Xprv, &view);
    type_text(&mut s, "xprv9s21ZrQH143K");
    assert_eq!(enter(&mut s, &view), 1);
    let fx = seen(route::<AddKey>(&mut s, dup(), &view.ctx()));
    assert!(fx.outs.is_empty());
    assert!(matches!(
        s.problem,
        Some(crate::state::Problem::Keys(
            faraday_keys::Refusal::Duplicate(_)
        ))
    ));
    let mut s = State::new();
    type_text(&mut s, ABANDON);
    assert_eq!(enter(&mut s, &view), 1);
    let fx = seen(route::<AddKey>(&mut s, dup(), &view.ctx()));
    assert_eq!(fx.outs.len(), 1);
}

mod slot {
    use core::str::FromStr;

    use faraday_bip::bip39::Language;
    use faraday_bip::bitcoin::bip32::DerivationPath;
    use faraday_bip::keys::Fingerprint;
    use faraday_keys::identity::{self, Material};
    use faraday_text::Text;
    use faraday_ways_in::{SlotKey, SlotRefusal, Wants};

    use super::*;
    use crate::state::{Back, Begin, Problem};

    const ZOO: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong ";
    const PATH: &str = "m/48'/0'/0'/2'";

    /// The slot the ABANDON words fill, as a described wallet names it: the fingerprint, the
    /// path and the whole extended key there.
    fn slot_of_abandon(view: &TestView) -> (Fingerprint, SlotKey) {
        let cx = view.ctx();
        let m = faraday_keys::words::parse(cx.compute, Language::English, ABANDON.trim()).unwrap();
        let network = cx.view.session.keys().network();
        let fp = identity::fingerprint(cx.compute, Material::Words(&m), "", network).unwrap();
        let path = DerivationPath::from_str(PATH).unwrap();
        let xpub = identity::xpub_at(cx.compute, Material::Words(&m), "", network, &path).unwrap();
        let key = Some((Text::of(PATH), Text::of(&xpub.to_string())));
        (
            fp,
            SlotKey {
                fingerprint: fp,
                key,
            },
        )
    }

    fn begun(wants: Wants, wanted: Option<Fingerprint>) -> Begin {
        Begin {
            back: Back::Restore,
            wants,
            wanted,
            ..Begin::add_a_key()
        }
    }

    fn started(view: &TestView, begun: Begin) -> State {
        let mut s = State::new();
        let _ = route::<AddKey>(&mut s, Msg::Begin(begun), &view.ctx());
        s
    }

    /// Invariant: Restore's open slot refuses a key that is none of the wallet's slots before anything is sent, keeps the words typed, and sends the key that fills a slot, asking the passphrase once.
    /// Regression: Add a key sends any seed typed for a Restore slot, so a wrong seed or a mistyped passphrase loads a key of another wallet before Restore can refuse it, or a refused key's words are cleared with no reason shown (main 8ee16fe78).
    /// Owner: app
    #[test]
    fn a_wrong_key_typed_for_a_slot_is_refused_and_the_right_one_sent() {
        let view = TestView::device().with_selftest_passed();
        let (_, slot) = slot_of_abandon(&view);
        let wants = Wants::Described(vec![slot]);
        let mut wrong = started(&view, begun(wants.clone(), None));
        assert!(!wrong.pair(), "a checked slot asks the passphrase once");
        type_text(&mut wrong, ZOO);
        assert_eq!(press(&mut wrong, Press::Add, &view), 0, "nothing is sent");
        assert!(matches!(
            wrong.problem,
            Some(Problem::Slot(SlotRefusal::NotAKey))
        ));
        assert!(wrong.typed(), "the words stay with the refusal");
        let mut right = started(&view, begun(wants, None));
        type_text(&mut right, ABANDON);
        assert_eq!(press(&mut right, Press::Add, &view), 1);
        assert!(right.adding());
    }

    /// Invariant: The seed sheet's choice for a seed Add a key's own Scan read is checked for Restore's slot as a typed one is: one that fills none is not sent and stands on the words form with the reason, one that does is sent; and Add a key still stands for the slot.
    /// Regression: A scanned seed was loaded whatever the slot wanted, or Add a key forgot the slot and the key never came back to it.
    /// Owner: app
    #[test]
    fn a_scanned_seed_is_checked_for_the_slot_and_the_slot_is_kept() {
        let view = TestView::device().with_selftest_passed();
        let (_, slot) = slot_of_abandon(&view);
        let wants = Wants::Described(vec![slot]);
        let entered = |words: &str| {
            let mut s = started(&view, begun(wants.clone(), None));
            choose(&mut s, Form::Codex32, &view);
            let msg = Msg::Entered {
                words: SecretText::of(words.trim()),
                passphrase: SecretText::new(),
            };
            let sent = seen(route::<AddKey>(&mut s, msg, &view.ctx()))
                .changes
                .len();
            assert!(s.for_restore(), "the slot is kept");
            (s, sent)
        };
        let (wrong, sent) = entered(ZOO);
        assert_eq!(sent, 0, "nothing is sent");
        assert!(matches!(
            wrong.problem,
            Some(Problem::Slot(SlotRefusal::NotAKey))
        ));
        assert!(
            wrong.form() == Form::Words && wrong.typed(),
            "the words stay"
        );
        assert_eq!(entered(ABANDON).1, 1);
        // Words of another list stand in that list, each as it was read.
        let spanish: Vec<&str> = (0..12)
            .map(|k| Language::Spanish.word(if k == 11 { 3 } else { 0 }))
            .collect();
        let (mut other, sent) = entered(&spanish.join(" "));
        assert_eq!(sent, 0);
        assert_eq!(other.ways.grid().language(), Language::Spanish);
        let took = other.ways.grid_mut().take_indices();
        assert_eq!(
            took.map(|i| i.as_slice().to_vec()),
            Ok([vec![0; 11], vec![3]].concat())
        );
    }

    /// Invariant: Add a key begun for a spend takes the words of a key of its wallet, the passphrase asked once, and refuses any other naming it, the words kept to be put right; left with the refusal, it drops the words and is for itself again, and takes any key.
    /// Regression: Add a key opened for a spend took any key, or stayed open for that wallet after the person left it, its refused words still typed.
    /// Owner: app
    #[test]
    fn a_spends_key_is_one_of_its_wallets_or_is_refused_and_dropped() {
        let view = TestView::device()
            .with_selftest_passed()
            .with_loaded_wallet(faraday_testkit::TestWallet {
                id: "spent",
                name: "Spent",
                descriptor: {
                    let plain = TestView::device();
                    let (fp, slot) = slot_of_abandon(&plain);
                    let xpub = slot.key.expect("the key").1;
                    format!(
                        "wpkh([{fp}/{}]{}/<0;1>/*)",
                        PATH.trim_start_matches("m/"),
                        xpub.as_str()
                    )
                },
                cosigner: None,
                fee: 1_000,
            });
        let for_spend = || {
            let cx = view.ctx();
            let wallet = &cx.view.session.wallets()[0];
            started(&view, Begin::for_spend(wallet.id, &wallet.policy))
        };
        let mut right = for_spend();
        assert!(!right.pair(), "the passphrase is asked once");
        type_text(&mut right, ABANDON);
        assert_eq!(press(&mut right, Press::Add, &view), 1);

        let mut wrong = for_spend();
        type_text(&mut wrong, ZOO);
        assert_eq!(press(&mut wrong, Press::Add, &view), 0, "nothing is sent");
        assert!(matches!(
            &wrong.problem,
            Some(Problem::NotOfWallet { wallet, .. }) if wallet.as_str() == "Spent"
        ));
        assert!(wrong.typed(), "the words stay with the refusal");
        let _ = AddKey::notice(&mut wrong, &Notice::Left, &view.ctx());
        assert!(!wrong.typed() && wrong.problem.is_none() && !wrong.for_spend());
        type_text(&mut wrong, ZOO);
        assert_eq!(press(&mut wrong, Press::Add, &view), 1, "any key is taken");
    }

    /// A 2 of 2 of the ABANDON and the ZOO words, loaded, with the keys of `here` in the session.
    fn two_of_two(here: &[&'static str]) -> TestView {
        let plain = TestView::device();
        let key_of = |words: &str| {
            let cx = plain.ctx();
            let m = faraday_keys::words::parse(cx.compute, Language::English, words.trim());
            let m = m.expect("the words");
            let network = cx.view.session.keys().network();
            let path = DerivationPath::from_str(PATH).unwrap();
            let fp = identity::fingerprint(cx.compute, Material::Words(&m), "", network).unwrap();
            let xpub = identity::xpub_at(cx.compute, Material::Words(&m), "", network, &path);
            let origin = PATH.trim_start_matches("m/");
            format!("[{fp}/{origin}]{}/<0;1>/*", xpub.expect("the key"))
        };
        let view = TestView::device()
            .with_selftest_passed()
            .with_loaded_wallet(faraday_testkit::TestWallet {
                id: "both",
                name: "Both",
                descriptor: format!("wsh(sortedmulti(2,{},{}))", key_of(ABANDON), key_of(ZOO)),
                cosigner: None,
                fee: 1_000,
            });
        here.iter().fold(view, |view, words| {
            view.with_key(faraday_testkit::TestSeed {
                name: "Here",
                words: words.trim(),
            })
        })
    }

    /// Add a key begun on the row of `view`'s wallet, for the slot of the ABANDON words.
    fn on_the_row(view: &TestView) -> State {
        let cx = view.ctx();
        let wallet = &cx.view.session.wallets()[0];
        let (fp, _) = slot_of_abandon(&TestView::device());
        let slot = session::one_empty_slot(&wallet.policy, |held| held != fp);
        started(
            view,
            Begin::for_empty_slot(wallet.id, slot.expect("one slot")),
        )
    }

    /// Invariant: Add a key begun for a wallet's one empty slot takes the words of that slot's key, and refuses a stranger's and the wallet's other key alike, saying which key they make and which is asked for.
    /// Regression: Any key taken, or any key of the wallet, so the person loads one that leaves the slot empty and is told nothing.
    /// Owner: app
    #[test]
    fn a_wallets_one_empty_slot_takes_its_own_key_alone() {
        const STRANGER: &str =
            "legal winner thank year wave sausage worth useful legal winner thank yellow ";
        let view = two_of_two(&[]);
        let (asked, _) = slot_of_abandon(&TestView::device());
        let mut right = on_the_row(&view);
        type_text(&mut right, ABANDON);
        assert_eq!(press(&mut right, Press::Add, &view), 1);
        for words in [STRANGER, ZOO] {
            let mut wrong = on_the_row(&view);
            type_text(&mut wrong, words);
            assert_eq!(press(&mut wrong, Press::Add, &view), 0, "nothing is sent");
            assert!(matches!(
                wrong.problem,
                Some(Problem::WrongKey { wanted, got }) if wanted == asked && got != asked
            ));
        }
    }

    /// Invariant: However a wallet's one empty slot stops being asked for (Add a key left, a lock that stopped, the wallet put away, its key come another way), Add a key then takes any key: a key refused for the slot is gone with its refusal, words not yet added stay, and a passphrase typed once goes with the words it was typed for.
    /// Regression: A later plain Add a key still refuses every key but the slot's; or words typed with a passphrase stay without it and load as another key.
    /// Owner: app
    #[test]
    fn a_slot_no_longer_asked_for_is_forgotten() {
        use faraday_kernel::shared::Changed;
        let view = two_of_two(&[]);
        let id = view.ctx().view.session.wallets()[0].id;
        let without = TestView::device().with_selftest_passed();
        let come = two_of_two(&[ABANDON]);
        let gone = Changed::Session(session::Changed::WalletGone(id));
        let came = Changed::Session(session::Changed::KeyCame(faraday_kernel::KeyId::minted(1)));
        type End<'a> = (&'a str, Box<dyn Fn(&mut State) + 'a>);
        let told = |notice: Notice<'_>, view: &TestView, s: &mut State| {
            let _ = AddKey::notice(s, &notice, &view.ctx());
        };
        let ends: [End<'_>; 4] = [
            ("left", Box::new(State::slot_gone)),
            (
                "lock stopped",
                Box::new(|s| told(Notice::LockStopped, &view, s)),
            ),
            (
                "wallet gone",
                Box::new(|s| told(Notice::Shared(&gone), &without, s)),
            ),
            (
                "key come",
                Box::new(|s| told(Notice::Shared(&came), &come, s)),
            ),
        ];
        for (how, end) in ends {
            let mut refused = on_the_row(&view);
            type_text(&mut refused, ZOO);
            assert_eq!(press(&mut refused, Press::Add, &view), 0);
            end(&mut refused);
            assert!(!refused.typed() && refused.problem.is_none(), "{how}");
            type_text(&mut refused, ZOO);
            assert_eq!(press(&mut refused, Press::Add, &view), 1, "{how}: any key");

            let mut waiting = on_the_row(&view);
            type_text(&mut waiting, ZOO);
            end(&mut waiting);
            assert!(waiting.pair(), "{how}: a passphrase is asked twice");
            assert_eq!(
                press(&mut waiting, Press::Add, &view),
                1,
                "{how}: words kept"
            );

            let mut under = on_the_row(&view);
            type_text(&mut under, ZOO);
            let typed = pass::Msg::FillFirst(SecretText::of("one"));
            let _ = pass::update(&mut under.pass, typed, &view.ctx());
            end(&mut under);
            assert!(!under.typed() && !under.holds_any(), "{how}: passphrase");
        }
    }

    /// Invariant: A slot that names a fingerprint refuses a seed of another before it is sent, and takes the seed of that fingerprint.
    /// Regression: A wanted fingerprint is ignored and a key of another fingerprint is added for the slot.
    /// Owner: app
    #[test]
    fn a_key_of_another_fingerprint_than_the_slots_is_refused() {
        let view = TestView::device().with_selftest_passed();
        let (fp, _) = slot_of_abandon(&view);
        let other = Fingerprint([0xde, 0xad, 0xbe, 0xef]);
        let mut s = started(&view, begun(Wants::Any, Some(other)));
        type_text(&mut s, ABANDON);
        assert_eq!(press(&mut s, Press::Add, &view), 0);
        assert!(matches!(
            s.problem,
            Some(Problem::WrongKey { wanted, got }) if wanted == other && got == fp
        ));
        let mut s = started(&view, begun(Wants::Any, Some(fp)));
        type_text(&mut s, ABANDON);
        assert_eq!(press(&mut s, Press::Add, &view), 1);
        // Restore's own begin for a fingerprint is taken: the check stands behind it.
        assert!(
            AddKey::refuses(
                &State::new(),
                &Msg::Begin(begun(Wants::Any, Some(fp))),
                &view.ctx().view
            )
            .is_none()
        );
    }

    /// Invariant: A wallet made from the seeds refuses a seed that fills no empty slot and takes one it holds already.
    /// Regression: Restore takes a fourth seed for a wallet of three keys.
    /// Owner: app
    #[test]
    fn a_seed_past_the_last_slot_is_refused() {
        let view = TestView::device().with_selftest_passed();
        let (fp, _) = slot_of_abandon(&view);
        let full = |taken| Wants::Seeds { taken, room: false };
        let mut s = started(&view, begun(full(vec![]), None));
        type_text(&mut s, ABANDON);
        assert_eq!(press(&mut s, Press::Add, &view), 0);
        assert!(matches!(
            s.problem,
            Some(Problem::Slot(SlotRefusal::EverySlot))
        ));
        let mut s = started(&view, begun(full(vec![fp]), None));
        type_text(&mut s, ABANDON);
        assert_eq!(press(&mut s, Press::Add, &view), 1);
    }

    /// Invariant: Restore's open slot asks the passphrase twice where a typo makes a key it would take (no check, or a seed taken while a slot has room) and once where the typo is refused (a described slot, a full wallet, a wanted fingerprint); Check a signer's seed step, which names the fingerprint, asks once and is taken; a begin for a wanted fingerprint anywhere else is refused.
    /// Regression: The passphrase is asked once for every Restore check, so a typo while a slot is empty loads a key of another fingerprint, or Check a signer and Spend from a backup ask once with nothing behind it.
    /// Owner: app
    #[test]
    fn the_passphrase_is_asked_once_only_where_a_typo_is_refused() {
        let view = TestView::device();
        let seeds = |room| Wants::Seeds {
            taken: vec![],
            room,
        };
        let spend = Begin {
            back: Back::SpendBackup,
            wants: seeds(false),
            ..Begin::add_a_key()
        };
        assert!(started(&view, spend).pair(), "only Restore's slot checks");
        assert!(started(&view, begun(Wants::Any, None)).pair());
        assert!(started(&view, begun(seeds(true), None)).pair());
        assert!(!started(&view, begun(seeds(false), None)).pair());
        assert!(!started(&view, begun(Wants::Described(vec![]), None)).pair());
        let fp = Fingerprint([1, 2, 3, 4]);
        assert!(!started(&view, begun(Wants::Any, Some(fp))).pair());
        let signer = || Begin::for_signer_check(fp.0, true);
        assert!(!started(&view, signer()).pair(), "the seed step asks once");
        assert!(
            AddKey::refuses(&State::new(), &Msg::Begin(signer()), &view.ctx().view).is_none(),
            "the seed step's begin is taken"
        );
        assert!(
            started(&view, Begin::for_signer_check(fp.0, false)).pair(),
            "Load {{fp}} takes any form of the key: twice"
        );
        let wallets = Begin {
            back: Back::Wallets,
            wanted: Some(fp),
            ..Begin::add_a_key()
        };
        assert!(matches!(
            AddKey::refuses(&State::new(), &Msg::Begin(wallets), &view.ctx().view),
            Some(Refusal::Unchecked)
        ));
    }

    /// Invariant: A passphrase mistyped for a Restore slot with room is caught by the second ask: the key waits until the two agree.
    /// Regression: Restore from seeds alone asks the passphrase once while a slot is empty, so a typo fills the slot with a key of another fingerprint.
    /// Owner: app
    #[test]
    fn a_passphrase_typo_for_an_empty_slot_waits_for_the_second_ask() {
        let view = TestView::device().with_selftest_passed();
        let wants = Wants::Seeds {
            taken: vec![],
            room: true,
        };
        let mut s = started(&view, begun(wants, None));
        type_text(&mut s, ABANDON);
        let ctx = view.ctx();
        let _ = pass::update(
            &mut s.pass,
            pass::Msg::FillFirst(SecretText::of("one")),
            &ctx,
        );
        let _ = pass::update(
            &mut s.pass,
            pass::Msg::FillAgain(SecretText::of("onf")),
            &ctx,
        );
        assert!(s.differs());
        assert_eq!(press(&mut s, Press::Add, &view), 0, "the typo sends no key");
        let _ = pass::update(
            &mut s.pass,
            pass::Msg::FillAgain(SecretText::of("one")),
            &ctx,
        );
        assert_eq!(press(&mut s, Press::Add, &view), 1);
    }

    const XPRV: &str = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
    const HEX_SEED: &str = "000102030405060708090a0b0c0d0e0f";

    /// Types a form's inputs and presses what sends it: Part for each of a set's parts (then Recover
    /// for SLIP-39 and Seed XOR), Enter for a line. The number of keys sent by the last press.
    fn type_form(s: &mut State, form: Form, view: &TestView, inputs: &[&str]) -> usize {
        choose(s, form, view);
        type_parts(s, form, view, inputs)
    }

    /// `type_form` on a form already chosen.
    fn type_parts(s: &mut State, form: Form, view: &TestView, inputs: &[&str]) -> usize {
        let mut sent = 0;
        for input in inputs {
            type_text(s, input);
            sent = match form {
                Form::Xprv | Form::HexSeed => enter(s, view),
                _ => press(s, Press::Part, view),
            };
        }
        if matches!(form, Form::Slip39 | Form::Xor) {
            sent = press(s, Press::Recover, view);
        }
        sent
    }

    /// Invariant: A Restore slot refuses a SLIP-39 set, a codex32 set, a Seed XOR, an xprv and a hex seed that make a key it does not want, before anything is sent, and the same input is sent where nothing is checked.
    /// Regression: The slot check is applied to the words form alone, so a share set, an xprv or a hex seed of another wallet loads for a Restore slot.
    /// Owner: app
    #[test]
    fn every_form_is_checked_for_a_slot() {
        let view = TestView::device().with_selftest_passed();
        let elsewhere = Wants::Described(vec![SlotKey {
            fingerprint: Fingerprint([0xde, 0xad, 0xbe, 0xef]),
            key: None,
        }]);
        let zoo = ZOO.trim();
        let forms: [(Form, Vec<&str>); 5] = [
            (Form::Slip39, vec![SLIP_A, SLIP_B]),
            (Form::Codex32, vec![SHARE_A, SHARE_C]),
            (Form::Xor, vec![ABANDON.trim(), zoo]),
            (Form::Xprv, vec![XPRV]),
            (Form::HexSeed, vec![HEX_SEED]),
        ];
        for (form, inputs) in forms {
            let mut refused = started(&view, begun(elsewhere.clone(), None));
            assert_eq!(
                type_form(&mut refused, form, &view, &inputs),
                0,
                "{form:?} is refused for the slot"
            );
            assert!(
                matches!(refused.problem, Some(Problem::Slot(SlotRefusal::NotAKey))),
                "{form:?} says why"
            );
            let mut free = started(&view, begun(Wants::Any, None));
            assert_eq!(
                type_form(&mut free, form, &view, &inputs),
                1,
                "{form:?} is sent where nothing is checked"
            );
        }
    }

    /// Invariant: A SLIP-39 set with a passphrase fills the slot of the key the set and passphrase make, and a slot of the key without the passphrase refuses it.
    /// Regression: The passphrase is applied again in the slot check, so the key checked is not the key sent and a right set is refused (or a wrong one taken).
    /// Owner: app
    #[test]
    fn a_share_sets_passphrase_is_applied_once_in_the_slot_check() {
        let view = TestView::device().with_selftest_passed();
        let cx = view.ctx();
        let network = cx.view.session.keys().network();
        let slot_with = |pass: &str| {
            let mut parts = faraday_ways_in::Parts::default();
            assert!(parts.take(Form::Slip39, SLIP_A, &cx).is_ok());
            assert!(parts.take(Form::Slip39, SLIP_B, &cx).is_ok());
            let seed =
                faraday_keys::operations::slip39_seed(cx.compute, parts.slip39(), pass.as_bytes())
                    .unwrap();
            let fingerprint =
                identity::fingerprint(cx.compute, Material::Seed(&seed), "", network).unwrap();
            Wants::Described(vec![SlotKey {
                fingerprint,
                key: None,
            }])
        };
        let typed = |wants| {
            let mut s = started(&view, begun(wants, None));
            choose(&mut s, Form::Slip39, &view);
            let _ = pass::update(&mut s.pass, pass::Msg::FillFirst(SecretText::of("p")), &cx);
            type_parts(&mut s, Form::Slip39, &view, &[SLIP_A, SLIP_B])
        };
        assert_eq!(typed(slot_with("p")), 1);
        assert_eq!(typed(slot_with("")), 0);
    }
}

/// The presses Add a key draws for `state` on a wide panel.
fn drawn(view: &TestView, state: &State) -> Vec<Press> {
    view.showing(|v, s| {
        let model = <AddKey as faraday_present::Present>::present(state, v, s);
        faraday_app_test::hits_of((480, 4000), |ui| {
            <AddKey as faraday_present::Page>::draw(&model, ui)
        })
        .into_iter()
        .map(|h| h.press)
        .collect()
    })
}

/// Invariant: Add a key draws its ways in through the shared ways-in organism: the forms its opener shows first, then Other forms, which opens in place on the rest of the registry's forms, each by its form's code, Krux code among them; its form has Scan a Krux code, whose press asks for a code to be scanned, and no field and no Add key.
/// Regression: Add a key keeps a hand list of its ways, so a form the registry gains is missing from it, Other forms opens as nowhere else, or the Krux code form offers typing it cannot take.
/// Owner: app
#[test]
fn add_a_key_draws_the_registrys_forms_through_the_ways_in_organism() {
    let view = TestView::device().with_selftest_passed();
    let mut s = State::new();
    let form = |f: Form| Press::Ways(faraday_ways_in::Press::Form(f.code()));
    let opener = faraday_ways_in::Opening::AddAKey.opener();
    let first: Vec<Form> = opener.up_front_forms().collect();
    let others: Vec<Form> = opener.other_forms().into_iter().collect();
    assert!(others.contains(&Form::Krux));
    let shut = drawn(&view, &s);
    for f in &first {
        assert!(shut.contains(&form(*f)), "{f:?} is drawn first");
    }
    for f in &others {
        assert!(!shut.contains(&form(*f)), "{f:?} waits under Other forms");
    }
    let other = Press::Ways(faraday_ways_in::Press::OtherForms);
    assert!(shut.contains(&other));
    let _ = press(&mut s, other.clone(), &view);
    let open = drawn(&view, &s);
    for f in first.iter().chain(&others) {
        assert!(
            open.contains(&form(*f)),
            "{f:?} is drawn once Other forms is open"
        );
    }
    assert!(!open.contains(&other));
    let _ = press(&mut s, form(Form::Krux), &view);
    let krux = drawn(&view, &s);
    assert!(krux.contains(&Press::KruxScan) && !krux.contains(&Press::Add));
    let asked = seen(route::<AddKey>(
        &mut s,
        Msg::Press(Press::KruxScan),
        &view.ctx(),
    ));
    assert!(matches!(
        asked.outs.as_slice(),
        [Out::Krux(faraday_kernel::KruxFrom::Scan)]
    ));
}

/// The lines of text Add a key draws for `state` on a wide panel.
fn texts(view: &TestView, state: &State) -> Vec<String> {
    view.showing(|v, s| {
        let model = <AddKey as faraday_present::Present>::present(state, v, s);
        faraday_app_test::texts_of((480, 4000), |ui| {
            <AddKey as faraday_present::Page>::draw(&model, ui)
        })
    })
}

/// Invariant: An extended private key typed or scanned on its form shows what it says of itself before anything loads: BIP 32's vector 1 master key its depth 0, parent 00000000, child 0 and fingerprint 3442193e; its m/0H depth 1, parent 3442193e, child 0' and that it is not a master key; nothing is sent until Add key.
/// Regression: The xprv form loads a key with no way to see where it sits, so a key below the master is only named once it is refused, or the facts shown are not the key's.
/// Owner: app
#[test]
fn an_xprv_shows_where_it_sits_before_it_loads() {
    const MASTER: &str = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
    const CHILD: &str = "xprv9uHRZZhk6KAJC1avXpDAp4MDc3sQKNxDiPvvkX8Br5ngLNv1TxvUxt4cV1rGL5hj6KCesnDYUhd7oWgT11eZG7XnxHrnYeSvkzY7d2bhkJ7";
    let view = TestView::device().with_selftest_passed();
    let after = |texts: &[String], label: &str| -> String {
        let at = texts
            .iter()
            .position(|t| t == label)
            .unwrap_or_else(|| panic!("{label} is drawn: {texts:?}"));
        texts[at + 1].clone()
    };
    let mut s = State::new();
    choose(&mut s, Form::Xprv, &view);
    assert!(!texts(&view, &s).iter().any(|t| t == "Depth"));
    type_text(&mut s, MASTER);
    let shown = texts(&view, &s);
    assert_eq!(after(&shown, "Depth"), "0");
    assert_eq!(after(&shown, "Parent fingerprint"), "00000000");
    assert_eq!(after(&shown, "Child number"), "0");
    assert_eq!(after(&shown, "Fingerprint"), "3442193e");
    assert!(!shown.iter().any(|t| t == "Not a master key"));
    assert!(!s.adding());
    // Scanned in, the key below the master says where it sits and that it does not load.
    let mut s = State::new();
    choose(&mut s, Form::Xprv, &view);
    let _ = route::<AddKey>(&mut s, Msg::Scanned(SecretText::of(CHILD)), &view.ctx());
    let shown = texts(&view, &s);
    assert_eq!(after(&shown, "Depth"), "1");
    assert_eq!(after(&shown, "Parent fingerprint"), "3442193e");
    assert_eq!(after(&shown, "Child number"), "0'");
    assert!(shown.iter().any(|t| t == "Not a master key"));
    assert!(!shown.iter().any(|t| t == "Fingerprint"));
    // Clear takes the facts with the line.
    let _ = press(&mut s, Press::Clear, &view);
    assert!(!texts(&view, &s).iter().any(|t| t == "Depth"));
}

/// Invariant: Electrum's words with an empty box among them are refused by that box, and nothing is sent.
/// Regression: The form read the words left as a seed of its own, or said that a word was on no list.
/// Owner: app
#[test]
fn electrums_words_with_an_empty_box_are_refused() {
    const SEGWIT: &str =
        "bitter grass shiver impose acquire brush forget axis eager alone wine silver";
    let view = TestView::device().with_selftest_passed();
    let mut s = State::new();
    choose(&mut s, Form::Electrum, &view);
    type_text(&mut s, SEGWIT);
    type_text(&mut s, " ");
    let mut words = SEGWIT.split(' ');
    let (first, second) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let end = first.len() + 1 + second.len();
    let _ = press(&mut s, Press::WordsAt(end), &view);
    for _ in 0..second.len() {
        let _ = route::<AddKey>(&mut s, Msg::Key(Key::Backspace), &view.ctx());
    }
    assert!(sent(&mut s, Msg::Press(Press::Add), &view).is_none());
    assert!(matches!(
        s.problem,
        Some(crate::state::Problem::EmptyBox(2))
    ));
}

/// Invariant: Add a key's Scan asks for its own scan, and Electrum's seed words read by it open the Electrum seed words form with the words in it, from whatever form stood; BIP-39 words scanned do not open it.
/// Regression: Scanned Electrum words go to the words form, which refuses their BIP-39 checksum, or are dropped, so the person cannot add the key they scanned; or BIP-39 words open the Electrum form.
/// Owner: app
#[test]
fn a_scan_of_electrums_words_opens_their_form_with_them_in() {
    const SEGWIT: &str =
        "bitter grass shiver impose acquire brush forget axis eager alone wine silver";
    let view = TestView::device().with_selftest_passed();
    let mut s = State::new();
    choose(&mut s, Form::Xprv, &view);
    // Add a key's Scan asks for its own scan, the one that takes Electrum's words; every other
    // key scan names them.
    let scan = seen(route::<AddKey>(
        &mut s,
        Msg::Press(Press::Scan),
        &view.ctx(),
    ));
    assert!(matches!(
        scan.outs.as_slice(),
        [crate::Out::Scan(faraday_kernel::ScanFor::AddKey)]
    ));
    let _ = route::<AddKey>(&mut s, Msg::Scanned(SecretText::of(SEGWIT)), &view.ctx());
    assert_eq!(s.form(), Form::Electrum);
    let shown = texts(&view, &s);
    for word in ["bitter", "silver"] {
        assert!(shown.iter().any(|t| t == word), "{word}: {shown:?}");
    }
    // Words that pass BIP-39's checksum are BIP-39's, even where they are an Electrum seed too
    // (these are a standard one by Electrum 4.5.8's `calc_seed_type`, and BIP-39 words by its
    // `bip39_is_checksum_valid`): the form that stood stays.
    let mut s = State::new();
    choose(&mut s, Form::Xprv, &view);
    let bip39 = "pear fury already drive snake deposit account sweet punch coast swim enhance";
    let _ = route::<AddKey>(&mut s, Msg::Scanned(SecretText::of(bip39)), &view.ctx());
    assert_eq!(s.form(), Form::Xprv);
}

/// Invariant: A share of a key read by Add a key's own Scan opens its form from whatever form stood, and the share that completes the set sends the key; the form that stands keeps the shares already in it.
/// Regression: A share read while the words form stood did nothing, and nothing was said.
/// Owner: app
#[test]
fn a_share_scanned_opens_its_form_and_the_set_makes_the_key() {
    let view = TestView::device().with_selftest_passed();
    let mut s = State::new();
    let part = |s: &mut State, form: Form, text: &str| {
        let msg = Msg::PartOf(form.code(), SecretText::of(text));
        seen(route::<AddKey>(s, msg, &view.ctx())).changes.len()
    };
    assert_eq!(s.form(), Form::Words);
    assert_eq!(part(&mut s, Form::Codex32, SHARE_A), 0);
    assert_eq!(s.form(), Form::Codex32);
    assert_eq!(part(&mut s, Form::Codex32, SHARE_C), 1, "the key is sent");
    let mut s = State::new();
    let _ = part(&mut s, Form::Slip39, &SLIP_A.to_uppercase());
    assert_eq!(s.form(), Form::Slip39);
    assert_eq!(s.parts.count(Form::Slip39), 1, "in, in either case");
}

/// Invariant: A whole seed read by Add a key's own Scan goes up for the seed sheet from every form but Seed XOR's, where a SeedQR's digits and typed words alike go in as a part.
/// Regression: A SeedQR on Add a key's Scan did nothing; or a Seed XOR part scanned as a SeedQR was loaded as a seed of its own.
/// Owner: app
#[test]
fn a_seed_scanned_goes_to_the_sheet_or_is_a_seed_xor_part() {
    // BIP-39's "abandon" eleven times and "about", and "zoo" eleven times and "wrong".
    let digits = format!("{}0003", "0000".repeat(11));
    let words = format!("{}wrong", "zoo ".repeat(11));
    let view = TestView::device().with_selftest_passed();
    let mut s = State::new();
    let scanned = |s: &mut State, code: &str| {
        let msg = Msg::SeedCode(faraday_port::bytes::Bytes::new(code.as_bytes().to_vec()));
        seen(route::<AddKey>(s, msg, &view.ctx()))
    };
    for form in [Form::Words, Form::Codex32] {
        choose(&mut s, form, &view);
        let fx = scanned(&mut s, &digits);
        assert!(
            matches!(fx.outs.as_slice(), [crate::Out::Seed(code)] if code.expose() == digits.as_bytes()),
            "{form:?}"
        );
    }
    choose(&mut s, Form::Xor, &view);
    assert!(scanned(&mut s, &digits).outs.is_empty());
    assert!(scanned(&mut s, &words).outs.is_empty());
    assert_eq!(s.parts.count(Form::Xor), 2);
}

/// Invariant: Check a signer's seed step offers, under its ways in, Open {vault} for a locked vault file held, whose press asks that vault unlocked and come back, and Open a vault, which opens the vaults' list, only where no vault file is held; Add a key begun for itself offers neither.
/// Regression: The seed step had no way to a seed kept in a vault, so the words had to be typed again (main's seed sheet's Open a vault).
/// Owner: app
#[test]
fn the_seed_step_offers_the_vaults_ways_to_its_seed() {
    use crate::{Begin, Out};
    let begun = |view: &TestView, begin: Begin| {
        let mut s = State::new();
        let _ = route::<AddKey>(&mut s, Msg::Begin(begin), &view.ctx());
        s
    };
    let signer = || Begin::for_signer_check([0x73, 0xc5, 0xda, 0x0a], true);
    let none = TestView::device().with_selftest_passed();
    let mut state = begun(&none, signer());
    assert!(drawn(&none, &state).contains(&Press::OpenVaults));
    let fx = seen(route::<AddKey>(
        &mut state,
        Msg::Press(Press::OpenVaults),
        &none.ctx(),
    ));
    assert!(matches!(fx.outs.as_slice(), [Out::Vaults]));
    let held = TestView::device()
        .with_selftest_passed()
        .with_outbox_vault("savings.kdbx");
    let mut state = begun(&held, signer());
    let presses = drawn(&held, &state);
    assert!(
        !presses.contains(&Press::OpenVaults),
        "a vault file is held"
    );
    let Some(unlock) = presses.into_iter().find(|p| matches!(p, Press::Unlock(_))) else {
        panic!("Open savings.kdbx is offered")
    };
    let fx = seen(route::<AddKey>(&mut state, Msg::Press(unlock), &held.ctx()));
    assert!(
        matches!(fx.outs.as_slice(), [Out::Unlock(_, name)] if name.as_str() == "savings.kdbx")
    );
    let own = begun(&held, Begin::add_a_key());
    assert!(!drawn(&held, &own).iter().any(|p| matches!(
        p,
        Press::OpenVaults | Press::Unlock(_) | Press::LoadFromVault(_)
    )));
}

/// An open vault that keeps the seed of one key, as the vaults' owner reads it.
pub(crate) struct Shelf(
    faraday_keys::vault::OpenVaults,
    [faraday_kernel::vaults::VaultKeys; 1],
);

impl Shelf {
    fn keeping(fingerprint: faraday_bip::keys::Fingerprint) -> Shelf {
        let (store, vault) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
        let read = faraday_kernel::vaults::VaultKeys {
            vault,
            version: store.version(vault),
            name: faraday_text::Text::of("Vault A"),
            keys: vec![faraday_kernel::vaults::VaultKey {
                record: 0,
                fingerprint,
                no_passphrase: false,
            }],
            wallet_keys: Vec::new(),
        };
        Shelf(store, [read])
    }

    /// An open vault that keeps the codex32 string `text`.
    pub(crate) fn of_codex32(text: &str) -> Shelf {
        use faraday_vault::records::{field, kind};
        let fp = faraday_bip::keys::Fingerprint([0x73, 0xc5, 0xda, 0x0a]);
        let mut shelf = Shelf::keeping(fp);
        let record = faraday_vault::Record::new(kind::CODEX32_SHARE)
            .with(field::CODEX32_STRING, text.as_bytes())
            .with(field::CODEX32_KEY, &fp.0);
        let vault = shelf.1[0].vault;
        shelf.0.insert(vault, record).expect("kept");
        shelf
    }
}

impl faraday_kernel::vaults::Read for Shelf {
    fn open(&self) -> &faraday_keys::vault::OpenVaults {
        &self.0
    }
    fn vault_keys(&self) -> &[faraday_kernel::vaults::VaultKeys] {
        &self.1
    }
    fn current(&self) -> Option<faraday_keys::vault::VaultId> {
        None
    }
    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
}

/// Invariant: A seed loaded from a vault for Check a signer ends Add a key for it while the page waits, and says why where it did not load; an answer that comes once the page was left, or Add a key was begun for something else, changes nothing and goes to nobody.
/// Regression: The vault's answer came after the person had left for Restore or begun to type another key: the words typed were wiped and the key was handed to the slot Add a key then stood for.
/// Owner: app
#[test]
fn a_vaults_late_answer_is_no_one_elses() {
    use crate::Begin;
    let fp = faraday_bip::keys::Fingerprint([0x73, 0xc5, 0xda, 0x0a]);
    let view = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(Shelf::keeping(fp)));
    let cx = view.ctx();
    let asked = || {
        let mut s = State::new();
        let begin = Msg::Begin(Begin::for_signer_check(fp.0, true));
        let _ = route::<AddKey>(&mut s, begin, &cx);
        let load = Press::LoadFromVault(fp);
        assert!(drawn(&view, &s).contains(&load));
        let mut fx = seen(route::<AddKey>(&mut s, Msg::Press(load), &cx));
        (s, fx.changes.remove(0))
    };
    let loaded = |r| Done::Session(session::Done::LoadVaultKey(r));
    let (mut s, change) = asked();
    let fx = seen(route::<AddKey>(&mut s, done(change, loaded(Ok(fp))), &cx));
    assert!(matches!(fx.outs.as_slice(), [Out::Added(a)] if a.fingerprint == fp));
    let (mut s, change) = asked();
    let gone = done(change, loaded(Err(VaultKeyRefusal::Gone)));
    let fx = seen(route::<AddKey>(&mut s, gone, &cx));
    assert!(fx.outs.is_empty() && fx.notes.len() == 1);

    let (mut s, change) = asked();
    let _ = AddKey::notice(&mut s, &Notice::Left, &cx);
    let fx = seen(route::<AddKey>(&mut s, done(change, loaded(Ok(fp))), &cx));
    assert!(fx.outs.is_empty() && fx.notes.is_empty());
    // Another form chosen for the same check: that way in was given up, and its answer with it.
    let (mut s, change) = asked();
    choose(&mut s, Form::Codex32, &view);
    type_text(&mut s, "ms12");
    let fx = seen(route::<AddKey>(&mut s, done(change, loaded(Ok(fp))), &cx));
    assert!(fx.outs.is_empty() && fx.notes.is_empty());
    assert!(s.typed() && s.form() == Form::Codex32);
    // Begun again, for the same check and for itself, with another ask's answer still to come.
    let (mut s, change) = asked();
    let _ = route::<AddKey>(&mut s, Msg::Begin(Begin::for_signer_check(fp.0, true)), &cx);
    let _ = route::<AddKey>(&mut s, Msg::Press(Press::LoadFromVault(fp)), &cx);
    type_text(&mut s, "zoo zoo ");
    let fx = seen(route::<AddKey>(&mut s, done(change, loaded(Ok(fp))), &cx));
    assert!(fx.outs.is_empty() && fx.notes.is_empty());
    assert!(s.typed(), "the words typed stay");
}

/// The clipboard asked for by a press of Paste words, and its answer.
fn clip(state: &mut State, view: &TestView, text: &str) -> Msg {
    let mut fx = seen(route::<AddKey>(
        state,
        Msg::Press(Press::Paste),
        &view.ctx(),
    ));
    let clip = faraday_port::Answer::Clipboard(Ok(SecretText::of(text)));
    answer(fx.asks.remove(0), clip)
}

/// Invariant: A whole key's words pasted in Practice stand in the grid and are added as typed ones; a word on no list is named by its place, counted from 1, and another count of words by how many they are, and neither puts anything in; nothing is asked of the clipboard on Mainnet.
/// Regression: The wrong word was named one place too early, so the person looked for the mistake in a right word.
/// Owner: app
#[test]
fn pasted_words_go_in_whole_or_not_at_all() {
    use crate::state::Problem;
    let view = TestView::demo().with_selftest_passed();
    let mut s = State::new();
    let msg = clip(&mut s, &view, &ABANDON.to_uppercase());
    let _ = route::<AddKey>(&mut s, msg, &view.ctx());
    let key = sent(&mut s, Msg::Press(Press::Add), &view).map(|(key, _)| key);
    assert!(matches!(key, Some(KeyInput::Words(w)) if w.as_str() == ABANDON.trim()));
    let mut s = State::new();
    let msg = clip(&mut s, &view, "zoo zoo zooo zoo");
    let _ = route::<AddKey>(&mut s, msg, &view.ctx());
    assert!(matches!(s.problem, Some(Problem::NotInList { at: 3, .. })));
    let said = texts(&view, &s).iter().any(|t| t.contains(" 3 "));
    assert!(said, "{:?}", texts(&view, &s));
    let msg = clip(&mut s, &view, "zoo zoo zoo");
    let _ = route::<AddKey>(&mut s, msg, &view.ctx());
    assert!(matches!(s.problem, Some(Problem::PastedCount(3))));
    assert!(!s.typed());
    let real = TestView::device().with_selftest_passed();
    let fx = seen(route::<AddKey>(
        &mut s,
        Msg::Press(Press::Paste),
        &real.ctx(),
    ));
    assert!(fx.asks.is_empty());
}

/// Invariant: What was asked of the clipboard goes to the form that asked, and to none once another was chosen or the page left; what was asked of a file, to none once Add a key was begun again.
/// Regression: Each form chosen counted its asks from one again, so the text asked for one form went into the next one's field, or a file for one slot loaded a key for another.
/// Owner: app
#[test]
fn an_answer_for_a_form_left_goes_nowhere() {
    let view = TestView::demo().with_selftest_passed();
    let mut s = State::new();
    choose(&mut s, Form::Codex32, &view);
    let late = clip(&mut s, &view, SHARE_A);
    choose(&mut s, Form::HexSeed, &view);
    let live = clip(&mut s, &view, "00ff");
    let _ = route::<AddKey>(&mut s, late, &view.ctx());
    assert!(!s.typed(), "the first form's text");
    let _ = route::<AddKey>(&mut s, live, &view.ctx());
    assert_eq!(s.line().as_str(), "00ff");
    choose(&mut s, Form::Words, &view);
    let late = clip(&mut s, &view, ABANDON);
    let _ = AddKey::notice(&mut s, &Notice::Left, &view.ctx());
    let _ = route::<AddKey>(&mut s, late, &view.ctx());
    assert!(!s.typed(), "the page was left");

    // A file asked for one slot, and another for the next.
    let file = |s: &mut State| {
        let id = faraday_kernel::FileId::minted(1);
        let mut fx = seen(route::<AddKey>(s, Msg::File(id), &view.ctx()));
        fx.changes.remove(0)
    };
    let read = |text: &str| {
        let bytes = faraday_port::bytes::Bytes::new(text.as_bytes().to_vec());
        Done::Session(session::Done::ReadFile(Ok(bytes)))
    };
    let first = file(&mut s);
    let _ = route::<AddKey>(&mut s, Msg::Begin(crate::Begin::add_a_key()), &view.ctx());
    let second = file(&mut s);
    assert!(sent(&mut s, done(first, read(ABANDON)), &view).is_none());
    let _ = route::<AddKey>(&mut s, done(second, read(SHARE_A)), &view.ctx());
    assert_eq!((s.form(), s.parts.count(Form::Codex32)), (Form::Codex32, 1));
    // Words in a file go in without its notes and its numbering.
    let words: Vec<&str> = ABANDON.split_whitespace().collect();
    let numbered = format!(
        "# my seed\n1. {}\n12) {}\n",
        words[..11].join(" "),
        words[11]
    );
    let third = file(&mut s);
    let key = sent(&mut s, done(third, read(&numbered)), &view).map(|(key, _)| key);
    assert!(matches!(key, Some(KeyInput::Words(w)) if w.as_str() == ABANDON.trim()));
}

/// Invariant: A key added empties the form and tells its parent whose key it is, for the slot of Make a new wallet Add a key was begun for where it was; one refused leaves what was typed.
/// Regression: The words of a key added stay typed on the page, or the key goes up without its slot and fills none.
/// Owner: app
#[test]
fn a_key_added_empties_the_form_and_goes_to_its_slot() {
    use crate::state::Back;
    let view = TestView::device().with_selftest_passed().with_key(SEED);
    let cx = view.ctx();
    let id = cx.view.session.key_ids()[0];
    let slot = crate::Begin {
        back: Back::CreateSlot(2),
        ..crate::Begin::add_a_key()
    };
    for (begin, to) in [(crate::Begin::add_a_key(), None), (slot, Some(2))] {
        let mut s = State::new();
        let _ = route::<AddKey>(&mut s, Msg::Begin(begin), &cx);
        type_text(&mut s, ABANDON);
        assert_eq!(press(&mut s, Press::Add, &view), 1);
        let refused = Msg::Added(Err(faraday_keys::Refusal::NotAllowed(
            faraday_text::Text::of("no"),
        )));
        let fx = seen(route::<AddKey>(&mut s, refused, &cx));
        assert!(fx.outs.is_empty() && s.typed());
        assert_eq!(press(&mut s, Press::Add, &view), 1);
        let fx = seen(route::<AddKey>(&mut s, Msg::Added(Ok(id)), &cx));
        assert!(!s.holds_any());
        match (fx.outs.as_slice(), to) {
            ([Out::Added(a)], None) => assert!(a.key == Some(id)),
            ([Out::AddedFor(slot, a)], Some(to)) => assert!(*slot == to && a.key == Some(id)),
            _ => panic!("the key goes to {to:?}"),
        }
    }
}

/// Why the last string was not kept.
#[derive(Debug, PartialEq)]
enum NotKept {
    OtherSet,
    OtherShare,
    Together,
    Said(faraday_kernel::session::StringTaken),
}

fn not_kept(s: &State) -> Option<NotKept> {
    use crate::wanted::Unwanted;
    let Some(crate::state::Problem::Unwanted(why)) = &s.problem else {
        return None;
    };
    Some(match why {
        Unwanted::OtherSet(_) => NotKept::OtherSet,
        Unwanted::OtherShare(_) => NotKept::OtherShare,
        Unwanted::Session(taken) => NotKept::Said(*taken),
        Unwanted::Together => NotKept::Together,
    })
}

/// Add a key opened for string C of set "name".
pub(crate) fn for_string_c(view: &TestView) -> State {
    use faraday_kernel::session::WantedString;
    let mut s = State::new();
    let begun = crate::Begin::for_string(WantedString {
        key: faraday_bip::keys::Fingerprint([1, 2, 3, 4]),
        threshold: 2,
        identifier: faraday_text::Text::of("name"),
        length: 48,
        unknown: 0,
        indices: b"ac".to_vec(),
        index: b'c',
    });
    for msg in [Msg::Begin(begun), Msg::FormKept(Form::Codex32.code())] {
        let _ = route::<AddKey>(&mut s, msg, &view.ctx());
    }
    s
}

/// The same with C typed and not proved.
fn with_string_c(view: &TestView) -> State {
    use faraday_kernel::session::StringTaken;
    let mut s = for_string_c(view);
    let given = seen(route::<AddKey>(
        &mut s,
        Msg::Press(Press::Recover),
        &view.ctx(),
    ));
    assert!(given.changes.is_empty(), "nothing is in to be given");
    type_text(&mut s, SHARE_C);
    let _ = route::<AddKey>(&mut s, Msg::Press(Press::Part), &view.ctx());
    answered(&mut s, StringTaken::Unproved, view);
    s
}

/// The session's answer to the strings given last.
fn answered(s: &mut State, taken: faraday_kernel::session::StringTaken, view: &TestView) {
    let _ = route::<AddKey>(s, Msg::StringTaken(taken), &view.ctx());
}

/// Invariant: A string that waits in the form to be proved is given again by Add key, which a vault unlocked since may prove.
/// Regression: Add key was refused as not enough parts and typing the string again only said it was in, so nothing sent it once it could be proved.
/// Owner: app
#[test]
fn a_string_that_waits_is_given_again() {
    let view = TestView::device().with_selftest_passed();
    let mut s = with_string_c(&view);
    let msg = Msg::Press(Press::Recover);
    let mut fx = seen(route::<AddKey>(&mut s, msg, &view.ctx()));
    let (change, _) = changed(fx.changes.pop().expect("it is given again"));
    assert!(matches!(
        change,
        AnyChange::Session(session::Change::TakeString(take)) if take.strings.len() == 1
    ));
}

/// Invariant: Where the string asked for and one typed after it make another seed, the form says the two do not go together, not that the first is of another seed: the second may be the wrong one.
/// Regression: The right string was said to be of another seed because an old one was typed beside it.
/// Owner: app
#[test]
fn strings_that_do_not_go_together_are_said_together() {
    use faraday_kernel::session::StringTaken;
    let view = TestView::device().with_selftest_passed();
    let mut s = with_string_c(&view);
    type_text(&mut s, SHARE_A);
    let _ = route::<AddKey>(&mut s, Msg::Press(Press::Part), &view.ctx());
    answered(&mut s, StringTaken::OtherSeed, &view);
    assert_eq!(not_kept(&s), Some(NotKept::Together));
    assert!(!s.holds_any());
}

/// Invariant: Opened for one codex32 string of a key loaded, the form sends that string as it comes in, typed or scanned, and no other: one of another set and another share of the set are named and not kept. Where the session cannot prove it, it stays and another share of the set typed after it goes with it; kept, Add a key ends.
/// Regression: The form waited for the whole set, and the set was then refused as a key loaded already, so a backup's vault that takes the string could never have it.
/// Owner: app
#[test]
fn the_one_string_a_backup_asks_for_is_sent_alone() {
    use faraday_kernel::session::{StringTaken, WantedString};
    let view = TestView::device().with_selftest_passed();
    for scanned in [false, true] {
        let way = |s: &mut State, text: &str| {
            if scanned {
                return Msg::PartOf(Form::Codex32.code(), SecretText::of(text));
            }
            type_text(s, text);
            Msg::Press(Press::Part)
        };
        let mut s = State::new();
        let begun = crate::Begin::for_string(WantedString {
            key: faraday_bip::keys::Fingerprint([1, 2, 3, 4]),
            threshold: 2,
            identifier: faraday_text::Text::of("name"),
            length: 48,
            unknown: 0,
            indices: b"ac".to_vec(),
            index: b'c',
        });
        for msg in [Msg::Begin(begun), Msg::FormKept(Form::Codex32.code())] {
            let _ = route::<AddKey>(&mut s, msg, &view.ctx());
        }
        // The strings sent, and the session's answer to them given.
        let put = |s: &mut State, text: &str, taken: StringTaken| {
            let msg = way(s, text);
            let mut fx = seen(route::<AddKey>(s, msg, &view.ctx()));
            let Some(change) = fx.changes.pop() else {
                return (Vec::new(), false);
            };
            let (AnyChange::Session(session::Change::TakeString(take)), reply) = changed(change)
            else {
                panic!("the string is given to the session");
            };
            let sent = take.strings.iter().map(|t| t.as_str().to_owned()).collect();
            let msg = reply(Done::Session(session::Done::TakeString(taken))).0;
            let outs = seen(route::<AddKey>(s, msg, &view.ctx())).outs;
            (sent, matches!(outs.as_slice(), [Out::StringKept]))
        };
        let nothing = (Vec::new(), false);
        assert_eq!(put(&mut s, OTHER_SEED, StringTaken::Kept), nothing);
        assert_eq!(not_kept(&s), Some(NotKept::OtherSet));
        assert_eq!(put(&mut s, SHARE_A, StringTaken::Kept), nothing);
        assert_eq!(not_kept(&s), Some(NotKept::OtherShare));
        let (c, a) = (SHARE_C.to_owned(), SHARE_A.to_owned());
        let alone = put(&mut s, SHARE_C, StringTaken::Unproved);
        assert_eq!(alone, (vec![c.clone()], false));
        assert_eq!(not_kept(&s), Some(NotKept::Said(StringTaken::Unproved)));
        let both = put(&mut s, SHARE_A, StringTaken::Kept);
        assert_eq!(both, (vec![c, a], true));
        assert!(!s.holds_any());
    }
}

/// Invariant: A code read on another page comes in only where nothing typed is lost: a share beside the parts of its own form, never over a line half typed, and a seed or another form's share only where nothing is held.
/// Regression: Parts typed or read were given up without a word for a code a scan brought.
/// Owner: app
#[test]
fn a_code_from_elsewhere_comes_in_only_beside_what_is_held() {
    let view = TestView::device().with_selftest_passed();
    let mut s = State::new();
    assert_eq!(s.room_for(None), Ok(()));
    choose(&mut s, Form::Codex32, &view);
    type_text(&mut s, SHARE_A);
    assert_eq!(s.room_for(Some(Form::Codex32)), Err(crate::NoRoom::Typed));
    let _ = press(&mut s, Press::Part, &view);
    assert_eq!(s.room_for(Some(Form::Codex32)), Ok(()));
    assert_eq!(s.room_for(Some(Form::Slip39)), Err(crate::NoRoom::Typed));
    assert_eq!(s.room_for(None), Err(crate::NoRoom::Typed));
}
