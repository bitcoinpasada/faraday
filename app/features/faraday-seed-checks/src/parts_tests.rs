//! The Seed card's forms typed one part at a time: codex32 strings, SLIP-39 shares and Seed XOR
//! parts. The strings are BIP 93's vector 2 and the shares SLIP-39's 2-of-3 vector with the
//! passphrase TREZOR; each key is compared with the published seed's.

use faraday_app_test::TestView;
use faraday_bip::keys::Fingerprint;
use faraday_forms::Form;
use faraday_kernel::{AtLock, FlowMsg};
use faraday_pass_field as pass;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_strings::EN;
use faraday_text::secret::SecretText;

use crate::flow::step;
use crate::screen_tests::tap;
use crate::tests::{Begun, blank, press, send};
use crate::{Field, Msg, Own, Press, State};

/// BIP 93's vector 2: two strings of a set of 2, and the seed they make.
const STRINGS: [&str; 2] = [
    "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm",
    "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn",
];
const STRINGS_SEED: &str = "d1808e096b35b209ca12132b264662a5";
/// A codex32 string of another set: BIP 93's vector 1, a secret.
const OTHER_SET: &str = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";
/// SLIP-39's vector 4: two shares of three, and the secret they make with TREZOR.
pub(crate) const SHARES: [&str; 2] = [
    "shadow pistol academic always adequate wildlife fancy gross oasis cylinder mustang wrist rescue view short owner flip making coding armed",
    "shadow pistol academic acid actress prayer class unknown daughter sweater depict flip twice unkind craft early superior advocate guest smoking",
];
const SHARES_SECRET: &str = "b43ceb7e57a0ea8766221624d01b0864";

fn fingerprint(seed: &str) -> Fingerprint {
    let bytes: Vec<u8> = (0..seed.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&seed[i..i + 2], 16).unwrap())
        .collect();
    faraday_keys::identity::fingerprint_of_seed(faraday_app_test::test_compute(), &bytes).unwrap()
}

fn view() -> TestView {
    TestView::device().with_selftest_passed()
}

/// The fingerprint `words` make with no passphrase.
fn words_fingerprint(words: &str) -> Fingerprint {
    let c = faraday_app_test::test_compute();
    let m = faraday_keys::words::parse(c, faraday_bip::bip39::Language::English, words).unwrap();
    faraday_keys::identity::fingerprint(
        c,
        faraday_keys::identity::Material::Words(&m),
        "",
        faraday_bip::keys::Network::Mainnet,
    )
    .unwrap()
}

fn begun(v: &TestView) -> State {
    let mut s = blank(v);
    send(&mut s, Msg::Own(Own::Begin { for_check: false }), v);
    s
}

/// The Seed card on `form`, from its row under Other forms.
fn on_form(v: &TestView, form: Form) -> State {
    let mut s = begun(v);
    press(&mut s, Press::Ways(faraday_ways_in::Press::OtherForms), v);
    assert!(tap(&mut s, v, form.name()));
    s
}

fn key(s: &mut State, field: Field, key: Key, v: &TestView) {
    let by = KeyBy::Screen;
    send(s, Msg::Own(Own::Key(field, Typed { key, by })), v);
}

fn line(s: &mut State, text: &str, v: &TestView) {
    for c in text.chars() {
        key(s, Field::Line, Key::Char(c), v);
    }
    key(s, Field::Line, Key::Enter, v);
}

fn open(s: &State) -> u8 {
    s.flow().map_or(u8::MAX, |f| f.open)
}

fn read_key(s: &State) -> Option<Fingerprint> {
    s.flow().and_then(|f| f.facts).map(|f| f.fingerprint)
}

/// How many parts are in.
fn parts(s: &State) -> usize {
    s.flow().map_or(0, |f| f.parts.count(f.ways.form()))
}

/// Invariant: The codex32 strings of a set typed on the Seed card make the key of the published seed as the last one needed goes in, the Account card opens with no passphrase asked, and no string stays.
/// Regression: The Seed card took only words and a scan, so a codex32 backup could not be checked against its wallet.
/// Owner: app
#[test]
fn codex32_strings_typed_make_the_key() {
    let v = view();
    let mut s = on_form(&v, Form::Codex32);
    line(&mut s, STRINGS[0], &v);
    assert_eq!((open(&s), parts(&s)), (step::SEED, 1));
    line(&mut s, STRINGS[1], &v);
    assert_eq!(read_key(&s), Some(fingerprint(STRINGS_SEED)));
    assert_eq!(open(&s), step::ACCOUNT);
    assert!(!AtLock::holds(&s).typed, "no string stays");
}

/// Invariant: SLIP-39 shares typed on the Seed card wait for their passphrase, stay in over Back and Continue, and make the key of the published secret with it; a lock drops them.
/// Regression: The shares waiting were dropped by Back, or the passphrase was never asked, so the check read another key than the shares' (main 7c45ea8d2)
/// Owner: app
#[test]
fn slip39_shares_wait_for_their_passphrase_over_back() {
    let v = view();
    let mut s = on_form(&v, Form::Slip39);
    for share in SHARES {
        line(&mut s, share, &v);
    }
    press(&mut s, Press::Parts, &v);
    assert_eq!((open(&s), read_key(&s)), (step::PASSPHRASE, None));
    send(&mut s, FlowMsg::Back, &v);
    assert_eq!((open(&s), parts(&s)), (step::SEED, 2));
    send(&mut s, FlowMsg::Forward, &v);
    assert_eq!(open(&s), step::PASSPHRASE);
    press(&mut s, Press::AddPass, &v);
    for which in [pass::Which::First, pass::Which::Again] {
        press(&mut s, Press::Pass(pass::Press::Box(which)), &v);
        for c in "TREZOR".chars() {
            key(&mut s, Field::Pass, Key::Char(c), &v);
        }
    }
    let mut locked = on_form(&v, Form::Slip39);
    line(&mut locked, SHARES[0], &v);
    AtLock::at_lock(&mut locked);
    assert!(!AtLock::holds(&locked).any(), "a lock drops the share");
    press(&mut s, Press::UsePass, &v);
    assert_eq!(read_key(&s), Some(fingerprint(SHARES_SECRET)));
    assert!(!AtLock::holds(&s).typed, "no share stays");
}

/// Invariant: Every way into the Seed card but the parts' own drops the shares and parts waiting: another form, the words, another seed's row and a seed scanned.
/// Regression: Shares typed for one seed stayed under the next way in, so the Passphrase card read them in place of the seed just given (main 48689014d)
/// Owner: app
#[test]
fn every_way_into_the_seed_card_drops_what_waits() {
    let v = view();
    let waiting = || {
        let mut s = on_form(&v, Form::Slip39);
        for share in SHARES {
            line(&mut s, share, &v);
        }
        s
    };
    let ways = |p| Press::Ways(faraday_ways_in::Press::Form(p));
    for form in [Form::Xor, Form::Codex32, Form::Words] {
        let mut s = waiting();
        assert!(AtLock::holds(&s).typed);
        press(&mut s, ways(form.code()), &v);
        // Looked at before the shares' own form is picked again, which drops them too.
        assert!(!AtLock::holds(&s).typed, "{}", form.name());
    }
    let mut s = waiting();
    press(&mut s, Press::Ways(faraday_ways_in::Press::Scan), &v);
    send(
        &mut s,
        Msg::Own(Own::Scanned(SecretText::of(&faraday_testkit::test_words(
            "bacon",
        )))),
        &v,
    );
    assert_eq!((open(&s), parts(&s)), (step::PASSPHRASE, 0));
    press(&mut s, Press::NoPass, &v);
    assert_eq!(
        read_key(&s),
        Some(words_fingerprint(&faraday_testkit::test_words("bacon"))),
        "the seed scanned"
    );
}

/// Invariant: A SLIP-39 share and codex32 strings read by the Seed card's scanner go in as if typed, beside those in already; a share of another set is refused with its line and leaves nothing on it.
/// Regression: A share scanned was read as seed words and refused, so a split backup could be checked only by typing it.
/// Owner: app
#[test]
fn shares_read_by_the_scanner_go_in_as_typed() {
    let v = view();
    let scan = |s: &mut State, text: &str| {
        press(s, Press::Ways(faraday_ways_in::Press::Scan), &v);
        send(s, Msg::Own(Own::Scanned(SecretText::of(text))), &v);
    };
    let mut s = on_form(&v, Form::Slip39);
    line(&mut s, SHARES[0], &v);
    scan(&mut s, SHARES[1]);
    assert_eq!((open(&s), parts(&s)), (step::SEED, 2));
    // From the ways in, a string opens its own form with it in.
    let mut s = begun(&v);
    scan(&mut s, STRINGS[0]);
    assert_eq!((open(&s), parts(&s)), (step::SEED, 1));
    scan(&mut s, OTHER_SET);
    let f = s.flow().unwrap();
    assert!(f.problem.is_some() && f.ways.field().is_empty());
    assert_eq!(parts(&s), 1);
    scan(&mut s, STRINGS[1]);
    assert_eq!(read_key(&s), Some(fingerprint(STRINGS_SEED)));
}

/// Invariant: A key loaded here is taken as it is loaded: the Passphrase card is skipped, its account is the one the session's key makes, Keep this key is not offered, and nothing of it is copied into the check.
/// Regression: A loaded key could not be checked against its wallet, or its passphrase was asked again and another key read.
/// Owner: app
#[test]
fn a_loaded_key_is_the_seed_as_loaded() {
    let seed = faraday_app_test::test_seeds()[0];
    let v = view().with_key(seed);
    let mut s = begun(&v);
    let id = v.ctx().view.session.key_ids()[0];
    press(&mut s, Press::Loaded(id), &v);
    assert_eq!(
        (open(&s), read_key(&s)),
        (step::ACCOUNT, Some(words_fingerprint(seed.words)))
    );
    press(&mut s, Press::Pick(crate::account::ACCOUNTS[0]), &v);
    assert_eq!(open(&s), step::RESULT);
    let labels: Vec<String> = crate::screen_tests::drawn(&s, &v)
        .controls
        .into_iter()
        .map(|(l, _)| l)
        .collect();
    assert!(
        labels.iter().any(|l| l == EN.seed_check_compare),
        "{labels:?}"
    );
    assert!(
        !labels.iter().any(|l| l == EN.seed_check_keep),
        "{labels:?}"
    );
    assert!(!AtLock::holds(&s).any(), "the key stays the session's");
}

/// Invariant: The parts of Coldcard's published Seed XOR example typed on the Seed card go on as the seed they make, to the Passphrase card.
/// Regression: A part was taken as words of its own or left out, so the check read another key than the seed's.
/// Owner: app
#[test]
fn seed_xor_parts_go_on_as_their_seed() {
    let v = view();
    let vectors: serde_json::Value =
        serde_json::from_str(include_str!("../../../../tools/vectors/xor/coldcard.json"))
            .expect("the vectors");
    let example = &vectors["examples"][0];
    let mut s = on_form(&v, Form::Xor);
    for part in example["parts"].as_array().expect("parts") {
        line(&mut s, part.as_str().expect("words"), &v);
    }
    send(&mut s, FlowMsg::Forward, &v);
    assert_eq!(s.flow().map(|f| f.words.as_str()), example["seed"].as_str());
    assert_eq!((open(&s), parts(&s)), (step::PASSPHRASE, 0));
}

/// Invariant: A set the store refuses (Practice takes only its samples) is no key of the check; the Seed card says why and its strings stay, for the person to see what was typed.
/// Regression: A refused set was read as a key, or went without a word.
/// Owner: app
#[test]
fn a_refused_set_says_why_and_stays_on_the_card() {
    let v = TestView::demo().with_selftest_passed();
    let mut s = on_form(&v, Form::Codex32);
    for string in STRINGS {
        line(&mut s, string, &v);
    }
    assert_eq!((open(&s), read_key(&s)), (step::SEED, None));
    assert!(s.flow().is_some_and(|f| f.problem.is_some()));
    assert_eq!(parts(&s), 2);
    assert!(!AtLock::holds(&s).kept, "no key is held");
}

/// Invariant: A SeedQR's digits and a CompactSeedQR's bytes read by the Seed card's scanner are its seed: the Passphrase card opens on its words, and with no passphrase they make its key.
/// Regression: The card read its scanner's answer as words alone, so Scan a SeedQR refused a SeedQR as no seed and dropped a CompactSeedQR without a word.
/// Owner: app
#[test]
fn a_seedqr_of_either_form_is_its_seed() {
    // "leader kingdom ... crucial": each word's index as four digits, and its 128 bits.
    const DIGITS: &str = "101209810791018202801228107708041164059800370419";
    const BYTES: [u8; 16] = [
        0x7e, 0x8f, 0x55, 0x8b, 0x8b, 0x62, 0x31, 0x33, 0x21, 0xab, 0x24, 0x91, 0x89, 0x58, 0x12,
        0x9a,
    ];
    let v = view();
    for read in [
        Own::Scanned(SecretText::of(DIGITS)),
        Own::ScannedCode(faraday_port::bytes::Bytes::new(BYTES.to_vec())),
    ] {
        let mut s = begun(&v);
        press(&mut s, Press::Ways(faraday_ways_in::Press::Scan), &v);
        send(&mut s, Msg::Own(read), &v);
        assert_eq!(open(&s), step::PASSPHRASE);
        press(&mut s, Press::NoPass, &v);
        assert_eq!(read_key(&s), Some(Fingerprint([0xbf, 0x45, 0x9b, 0x98])));
    }
}

/// Invariant: A stick put in drops the shares that wait for their passphrase and goes back to the Seed card; the strings of a set still being typed stay, no key is made while the stick is in, and the set is finished once it is out.
/// Regression: The shares waiting stayed beside a stick, or a set half typed was lost to one put in (main 7c45ea8d2)
/// Owner: app
#[test]
fn a_stick_drops_the_shares_waiting_and_not_the_strings_typed() {
    let v = view();
    let stick = view().with_stick_attached();
    let mut s = on_form(&v, Form::Slip39);
    for share in SHARES {
        line(&mut s, share, &v);
    }
    press(&mut s, Press::Parts, &v);
    crate::compare_tests::stick_arrives(&mut s, &stick);
    assert_eq!((open(&s), parts(&s)), (step::SEED, 0));

    let mut s = on_form(&v, Form::Codex32);
    line(&mut s, STRINGS[0], &v);
    crate::compare_tests::stick_arrives(&mut s, &stick);
    assert_eq!(parts(&s), 1);
    line(&mut s, STRINGS[1], &stick);
    assert_eq!((open(&s), read_key(&s)), (step::SEED, None));
    // The stick out again, the string typed finishes the set.
    line(&mut s, STRINGS[1], &v);
    assert_eq!(read_key(&s), Some(fingerprint(STRINGS_SEED)));
}

/// Invariant: A scan asked on the Seed card and answered once the parts typed there made its key, or wait for their passphrase, is dropped: the key read stays the one checked, and the card opened again takes no answer of that scan.
/// Regression: The scan's answer was taken whatever card was open, so a code read late put its seed in place of the key a person was checking.
/// Owner: app
#[test]
fn a_scan_answered_after_the_seed_card_is_left_is_dropped() {
    let v = view();
    let scan = Press::Ways(faraday_ways_in::Press::Scan);
    let late = |s: &mut State| {
        for text in [&faraday_testkit::test_words("bacon"), SHARES[0]] {
            send(s, Msg::Own(Own::Scanned(SecretText::of(text))), &v);
        }
        let code = faraday_port::bytes::Bytes::new(vec![7; 16]);
        send(s, Msg::Own(Own::ScannedCode(code)), &v);
    };
    let mut s = on_form(&v, Form::Codex32);
    line(&mut s, STRINGS[0], &v);
    press(&mut s, scan.clone(), &v);
    line(&mut s, STRINGS[1], &v);
    late(&mut s);
    let key = Some(fingerprint(STRINGS_SEED));
    assert_eq!((open(&s), read_key(&s)), (step::ACCOUNT, key));

    let mut s = on_form(&v, Form::Slip39);
    line(&mut s, SHARES[0], &v);
    press(&mut s, scan, &v);
    line(&mut s, SHARES[1], &v);
    press(&mut s, Press::Parts, &v);
    late(&mut s);
    assert_eq!((open(&s), parts(&s)), (step::PASSPHRASE, 2));
    send(&mut s, FlowMsg::Back, &v);
    late(&mut s);
    assert_eq!((open(&s), parts(&s)), (step::SEED, 2));
}

/// Invariant: On the Seed card a codex32 string with a wrong box, typed with Suggest corrections on, goes in once the box is typed again from the paper, Continue only stepping the correction on; Back gives the string back as typed and stays on the card.
/// Regression: The card refused the string with no correction, as only Add a key had one, or Back left the check.
/// Owner: app
#[test]
fn a_string_with_a_wrong_box_is_corrected_on_the_seed_card() {
    use faraday_ways_in::correct::{Press as Fix, Step as At};
    let v = view();
    let mut s = on_form(&v, Form::Codex32);
    press(&mut s, Press::Correct(Fix::Tick), &v);
    let paper = char::from(STRINGS[0].as_bytes()[19]);
    let mut wrong = STRINGS[0].to_owned();
    wrong.replace_range(19..=19, if paper == 'q' { "p" } else { "q" });
    line(&mut s, &wrong, &v);
    let at = |s: &State| s.flow().and_then(|f| f.correction.step());
    let typed = |s: &State| {
        s.flow()
            .map(|f| f.ways.field().secret().as_str().to_owned())
    };
    assert_eq!((at(&s), parts(&s)), (Some(At::Pairs), 0));
    send(&mut s, FlowMsg::Forward, &v);
    assert_eq!((open(&s), parts(&s)), (step::SEED, 0));
    send(&mut s, FlowMsg::Back, &v);
    assert_eq!((open(&s), at(&s)), (step::SEED, None));
    assert_eq!(typed(&s).as_deref(), Some(wrong.as_str()));
    key(&mut s, Field::Line, Key::Enter, &v);
    press(&mut s, Press::Correct(Fix::Mistyped), &v);
    key(&mut s, Field::Line, Key::Char(paper), &v);
    assert_eq!((at(&s), parts(&s)), (None, 1));
    line(&mut s, STRINGS[1], &v);
    assert_eq!(read_key(&s), Some(fingerprint(STRINGS_SEED)));
}

/// Invariant: Check a string on the Seed card tells of the string and puts nothing in, and going back to adding drops it.
/// Regression: The string checked went in, and the check read the key of a string the person only meant to look at.
/// Owner: app
#[test]
fn a_string_checked_on_the_seed_card_does_not_go_in() {
    use faraday_ways_in::check::Press as Check;
    let v = view();
    let mut s = on_form(&v, Form::Codex32);
    line(&mut s, STRINGS[0], &v);
    press(&mut s, Press::Check(Check::Toggle), &v);
    line(&mut s, STRINGS[1], &v);
    let found = |s: &State| {
        s.flow()
            .and_then(|f| f.string_check.found())
            .and_then(|f| f.of_the_set)
    };
    assert_eq!(
        (found(&s), parts(&s), open(&s)),
        (Some(true), 1, step::SEED)
    );
    press(&mut s, Press::Check(Check::Toggle), &v);
    assert_eq!((found(&s), read_key(&s)), (None, None));
    line(&mut s, STRINGS[1], &v);
    assert_eq!(read_key(&s), Some(fingerprint(STRINGS_SEED)));
}

/// `text` with box 20 mistyped, and what the paper has there.
fn mistyped(text: &str) -> (String, char) {
    let paper = char::from(text.as_bytes()[19]);
    let mut wrong = text.to_owned();
    wrong.replace_range(19..=19, if paper == 'q' { "p" } else { "q" });
    (wrong, paper)
}

/// A string typed with a wrong box and corrected from the paper.
fn corrected(s: &mut State, text: &str, v: &TestView) {
    let (wrong, paper) = mistyped(text);
    line(s, &wrong, v);
    press(
        s,
        Press::Correct(faraday_ways_in::correct::Press::Mistyped),
        v,
    );
    key(s, Field::Line, Key::Char(paper), v);
}

/// Invariant: A seed checked from a corrected string says so beside its fingerprint on the Result, and Keep this key sends the mark with the key, where the string was typed and where it took the place of another at its index.
/// Regression: The card dropped the mark with the strings, so the key kept looked like one whose strings were typed right.
/// Owner: app
#[test]
fn a_corrected_strings_mark_goes_with_the_key_kept() {
    use crate::account::Account;
    use faraday_kernel::session::Mark;
    let v = view();
    for replaced in [false, true] {
        let mut s = on_form(&v, Form::Codex32);
        press(
            &mut s,
            Press::Correct(faraday_ways_in::correct::Press::Tick),
            &v,
        );
        if replaced {
            line(&mut s, &other_a(), &v);
        }
        corrected(&mut s, STRINGS[0], &v);
        if replaced {
            press(&mut s, Press::ReplaceString, &v);
        }
        line(&mut s, STRINGS[1], &v);
        assert_eq!(read_key(&s), Some(fingerprint(STRINGS_SEED)));
        press(&mut s, Press::Pick(Account::NativeSegwit), &v);
        assert_eq!(open(&s), step::RESULT);
        let said = crate::screen_tests::drawn(&s, &v).cautions;
        assert!(
            said.iter().any(|t| t == EN.codex32_correct_entry_corrected),
            "{said:?}"
        );
        let (keep, _) = crate::tests::kept_change(&mut s, &v);
        assert_eq!(keep.mark, Some(Mark::Corrected));
    }
}

/// Invariant: Check a seed against a setup, answered for a seed made from a corrected string, says beside the answer that a string was corrected, whether the seed is a key of the setup or not.
/// Regression: The mark was drawn only where the seed was the wallet's key, so a seed a wrong repair gave read as a good backup of another wallet.
/// Owner: app
#[test]
fn a_setup_checks_answer_says_a_string_was_corrected() {
    use faraday_bip::keys::Network;
    let path = "48h/0h/0h/2h";
    let seed = u128::from_str_radix(STRINGS_SEED, 16)
        .unwrap()
        .to_be_bytes();
    let c = faraday_app_test::test_compute();
    let mut keys = faraday_keys::Keys::on(Network::Mainnet, true);
    let facts = keys.check_read_seed(c, &seed).unwrap();
    let xpub = keys
        .check_xpub_at(c, &format!("m/{path}").parse().unwrap())
        .unwrap();
    // The other setup's second key is this seed's.
    let not = crate::screen_tests::SETUP;
    let (first, _) = not.split_once(",[4fc1dd4a").unwrap();
    let ours = format!("{first},[{}/{path}]{xpub}/0/*))", facts.fingerprint);

    let v = view();
    for (setup, is_key) in [(not, false), (ours.as_str(), true)] {
        let mut s = crate::screen_tests::begun(&v, true);
        crate::screen_tests::setup_scanned(&mut s, &v, setup);
        press(&mut s, Press::CheckSeed, &v);
        press(&mut s, Press::Ways(faraday_ways_in::Press::OtherForms), &v);
        assert!(tap(&mut s, &v, Form::Codex32.name()));
        press(
            &mut s,
            Press::Correct(faraday_ways_in::correct::Press::Tick),
            &v,
        );
        corrected(&mut s, STRINGS[0], &v);
        line(&mut s, STRINGS[1], &v);
        assert_eq!(open(&s), step::RESULT);
        let said = crate::screen_tests::drawn(&s, &v);
        assert_eq!(
            !said.lost.iter().any(|t| t == EN.app_not_wallet_key),
            is_key,
            "{:?}",
            said.lost
        );
        let marks = said.cautions.iter();
        assert_eq!(
            marks
                .filter(|t| *t == EN.codex32_correct_entry_corrected)
                .count(),
            1,
            "{:?}",
            said.cautions
        );
    }
}

/// A string with the header of share A of the set of [`STRINGS`], of another secret.
#[expect(
    clippy::disallowed_methods,
    reason = "a test makes its own string; nothing here is a person's key"
)]
fn other_a() -> String {
    use faraday_bip::codex32::Codex32;
    let secret = Codex32::from_seed(2, *b"name", &[0x5a; 16]).expect("a secret");
    let share = Codex32::parse(STRINGS[1]).expect("share C");
    let made = Codex32::derive_share(&[secret, share], b'a').expect("a share");
    made.encode().as_str().to_owned()
}

/// Invariant: A stick put in takes a correction proposed and a string checked off the Seed card with the line they came from, and so does a lock.
/// Regression: The line went and the proposal, which holds the whole string, stayed up beside the stick and could still be taken.
/// Owner: app
#[test]
fn a_stick_and_a_lock_take_the_proposal_and_the_string_checked() {
    use faraday_ways_in::check::Press as Check;
    use faraday_ways_in::correct::Press as Fix;
    let v = view();
    let stick = view().with_stick_attached();
    for lock in [false, true] {
        for check in [false, true] {
            let mut s = on_form(&v, Form::Codex32);
            if check {
                press(&mut s, Press::Check(Check::Toggle), &v);
                line(&mut s, STRINGS[0], &v);
            } else {
                press(&mut s, Press::Correct(Fix::Tick), &v);
                line(&mut s, &mistyped(STRINGS[0]).0, &v);
            }
            let up = |s: &State| {
                s.flow()
                    .is_some_and(|f| f.correction.is_open() || f.string_check.sheet().is_some())
            };
            assert!(up(&s) && s.holds().typed);
            if lock {
                AtLock::at_lock(&mut s);
            } else {
                crate::compare_tests::stick_arrives(&mut s, &stick);
            }
            assert!(!up(&s) && !s.holds().typed);
        }
    }
}
