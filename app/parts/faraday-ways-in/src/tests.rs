//! The ways in's rules: which ways each opener shows first and which are under Other forms, the
//! form pick, the line and a paste into it, the parts of a key put together, and what a lock leaves
//! of what was typed.

use faraday_app_test::{TestView, seen};
use faraday_forms::Form;
use faraday_kernel::AtLock;
use faraday_port::event::Key;
use faraday_text::secret::SecretText;
use faraday_word_grid as grid;

use crate::{LineKey, Msg, Opening, Press, State, Way, line_key, paste, tab_ready, update};

fn forms(ways: &[Way]) -> Vec<Form> {
    ways.iter()
        .filter_map(|w| match w {
            Way::Form(f) => Some(*f),
            _ => None,
        })
        .collect()
}

const OPENINGS: [Opening; 10] = [
    Opening::AddAKey,
    Opening::SeedMakesWallet,
    Opening::SeedAgainst,
    Opening::MultisigSetup,
    Opening::CheckSigner,
    Opening::SpendSign,
    Opening::SpendSigners,
    Opening::RestoreSlot,
    Opening::CheckBackup,
    Opening::ConvertFrom,
];

/// Invariant: Every form an opener takes has one way in, shown first or under Other forms, and no way leads to a form it does not take.
/// Regression: A form is listed by neither the first ways nor Other forms, so no press reaches it, or a form is shown first that its screen refuses.
/// Owner: app
#[test]
fn every_form_an_opener_takes_has_one_way_in() {
    for opening in OPENINGS {
        let mut ways = forms(opening.up_front());
        ways.extend(forms(&opening.others(0)));
        let mut takes = opening.opener().forms.to_vec();
        ways.sort_by_key(|f| f.code());
        takes.sort_by_key(|f| f.code());
        assert_eq!(ways, takes, "{opening:?}");
    }
}

/// Invariant: Check's backup menu puts only the share and Krux forms under Other forms.
/// Regression: The backup check offers the words form, which loads a key where the check only reads a copy.
/// Owner: app
#[test]
fn the_backup_check_takes_no_word_form() {
    assert_eq!(
        forms(&Opening::CheckBackup.others(0)),
        vec![Form::Slip39, Form::Xor, Form::Krux]
    );
}

/// Invariant: Loaded keys are ways under Other forms only for My seed makes my wallet.
/// Regression: Every opener lists the loaded keys, so Spend's sign card offers a key it did not ask for.
/// Owner: app
#[test]
fn loaded_keys_are_ways_only_for_the_seed_that_makes_a_wallet() {
    let with = Opening::SeedMakesWallet.others(2);
    assert_eq!(&with[with.len() - 2..], &[Way::Holder(0), Way::Holder(1)]);
    for opening in OPENINGS {
        let offered = opening.others(2).contains(&Way::Holder(0));
        assert_eq!(offered, opening == Opening::SeedMakesWallet, "{opening:?}");
    }
}

/// Invariant: Convert's From shows Add a key first and, under Other forms, only what it takes beyond a loaded key: a SLIP-39 set and an aezeed; no other form is a way of its own, nor is a loaded key.
/// Regression: Convert's From lists every registry form under Other forms beside Add a key, or has no way to a SLIP-39 set.
/// Owner: app
#[test]
fn convert_takes_its_forms_through_add_a_key() {
    assert_eq!(Opening::ConvertFrom.up_front(), &[Way::AddAKey]);
    assert_eq!(
        Opening::ConvertFrom.others(2),
        vec![Way::Form(Form::Slip39), Way::Aezeed]
    );
}

/// Invariant: Choosing another form forgets what the words form held and shows the chips of the other forms.
/// Regression: The words typed stay in the grid behind a form that takes none, and come back on the way back.
/// Owner: app
#[test]
fn choosing_a_form_forgets_the_words() {
    let view = TestView::device();
    let mut s = State::new(false);
    for c in "abandon ".chars() {
        let _ = seen(update(
            &mut s,
            Msg::Grid(grid::Msg::Key(Key::Char(c), false)),
            &view.ctx(),
        ));
    }
    assert!(s.grid().holds_any());
    let _ = seen(update(
        &mut s,
        Msg::Press(Press::Form(Form::Slip39.code())),
        &view.ctx(),
    ));
    assert_eq!(s.form(), Form::Slip39);
    assert!(s.other_forms());
    assert!(!s.grid().holds_any());
}

/// Invariant: After a lock the words typed on the grid are gone and the form is the words form again.
/// Regression: A lock leaves the grid's words in the part, so the next person reads a key.
/// Owner: app
#[test]
fn a_lock_leaves_no_word() {
    let view = TestView::device();
    let mut s = State::new(false);
    let _ = seen(update(
        &mut s,
        Msg::Press(Press::Form(Form::Slip39.code())),
        &view.ctx(),
    ));
    let _ = seen(update(
        &mut s,
        Msg::Grid(grid::Msg::Key(Key::Char('a'), false)),
        &view.ctx(),
    ));
    assert!(s.holds().typed);
    s.at_lock();
    assert!(!s.holds().any());
    assert_eq!(s.form(), Form::Words);
}

fn typed(s: &mut State, text: &str) {
    let view = TestView::device();
    for c in text.chars() {
        let _ = seen(update(
            s,
            Msg::Field(faraday_text_field::Msg::Key(Key::Char(c))),
            &view.ctx(),
        ));
    }
}

/// Invariant: A form typed as text takes its keys in the part's text field, by that form's rules: a share's words as lower case Latin letters and spaces, a codex32 string as letters and digits, a key or a seed as any character; choosing another form starts the field empty.
/// Regression: The typed way is a string the owner keeps and edits by hand, so it has no caret, no selection and no refusal of a character the form cannot hold, unlike every other field.
/// Owner: app
#[test]
fn a_form_typed_as_text_types_in_the_field_by_its_rules() {
    let view = TestView::device();
    let mut s = State::new(false);
    let choose = |s: &mut State, f: Form| {
        let _ = seen(update(s, Msg::Press(Press::Form(f.code())), &view.ctx()));
    };
    choose(&mut s, Form::Slip39);
    typed(&mut s, "Shadow 7pistol");
    assert_eq!(s.field().secret().as_str(), "shadow pistol");
    choose(&mut s, Form::Codex32);
    assert!(s.field().is_empty(), "another form starts the field empty");
    typed(&mut s, "MS10 te5t-");
    assert_eq!(s.field().secret().as_str(), "ms10te5t");
    choose(&mut s, Form::Xprv);
    typed(&mut s, "xprvA-b 9");
    assert_eq!(s.field().secret().as_str(), "xprvA-b 9");
    for f in Form::ALL {
        assert!(crate::field_rules(f).is_secret(), "{f:?}");
    }
}

/// Invariant: An extended key typed (or pasted) on the line is capped at the field: a key of more than 256 characters is not typed, so no text of any length reaches the key decoder.
/// Regression: A very long key or descriptor reached a quadratic base58 decoder, so one crafted key could stall the device (main c2c4c296f).
/// Owner: app
#[test]
fn a_key_longer_than_the_line_takes_is_not_typed() {
    let view = TestView::device();
    let mut s = State::new(false);
    let _ = seen(update(
        &mut s,
        Msg::Press(Press::Form(Form::Xprv.code())),
        &view.ctx(),
    ));
    typed(&mut s, &"x".repeat(300));
    assert_eq!(s.field().secret().as_str().len(), 256);
    assert_eq!(
        s.field().last(),
        faraday_text_field::Last::Refused(faraday_text_field::Refused::TooLong)
    );
    let long = SecretText::of(&"y".repeat(300));
    let _ = seen(update(
        &mut s,
        Msg::Field(faraday_text_field::Msg::Fill(long)),
        &view.ctx(),
    ));
    assert_eq!(
        s.field().secret().as_str().len(),
        256,
        "a fill over the cap is not taken"
    );
}

/// Invariant: The words forms take no key in the text field: what is typed there goes to the grid.
/// Regression: A key sent to the part on the words form is kept in a field nothing draws, and comes out when the form is changed back.
/// Owner: app
#[test]
fn the_words_form_takes_no_key_in_the_field() {
    let mut s = State::new(false);
    typed(&mut s, "abandon");
    assert!(s.field().is_empty());
    assert!(!s.holds().typed);
}

/// Invariant: What is typed in the text field is held as a secret on its way and a lock wipes it, with the form back to the words.
/// Regression: A lock leaves a typed extended key in the part, so the next person reads it.
/// Owner: app
#[test]
fn a_lock_wipes_the_text_field() {
    let view = TestView::device();
    let mut s = State::new(false);
    let _ = seen(update(
        &mut s,
        Msg::Press(Press::Form(Form::Xprv.code())),
        &view.ctx(),
    ));
    typed(&mut s, "xprv9s21");
    assert!(s.holds().typed);
    s.at_lock();
    assert!(s.field().is_empty());
    assert!(!s.holds().any());
    assert_eq!(s.form(), Form::Words);
}

/// A State with `form` chosen.
fn on(form: Form) -> State {
    let mut s = State::new(false);
    let press = Msg::Press(Press::Form(form.code()));
    let _ = seen(update(&mut s, press, &TestView::device().ctx()));
    s
}

/// Invariant: On a line of words a word is finished as its letters allow: a whole word takes its space, Tab completes the one word its letters can become, a second space is no key, and nothing is completed while the caret is inside the line; Enter gives a part to put in, or makes the key where the line is the key or is empty.
/// Regression: Tab or a whole word takes another word than its letters name, a letter put in mid-line completes the word at the end, or Enter over a share makes the key without it.
/// Owner: app
#[test]
fn a_line_of_words_completes_only_the_word_being_typed() {
    let view = TestView::device();
    let cx = view.ctx();
    let line = |s: &mut State, text: &str| {
        for c in text.chars() {
            let _ = line_key(s, Key::Char(c), &cx);
        }
    };
    let mut s = on(Form::Xor);
    assert_eq!(line_key(&mut s, Key::Enter, &cx), LineKey::Make);
    line(&mut s, "zoo");
    assert_eq!(s.field().secret().as_str(), "zoo ");
    assert_eq!(line_key(&mut s, Key::Char(' '), &cx), LineKey::Nothing);
    line(&mut s, "zo");
    assert!(!tab_ready(&s), "zone and zoo");
    let _ = line_key(&mut s, Key::Tab, &cx);
    assert_eq!(s.field().secret().as_str(), "zoo zo");
    line(&mut s, "n");
    assert!(tab_ready(&s));
    let _ = line_key(&mut s, Key::Tab, &cx);
    assert_eq!(s.field().secret().as_str(), "zoo zone ");
    line(&mut s, "abando");
    let _ = line_key(&mut s, Key::Home, &cx);
    assert!(!tab_ready(&s));
    assert_eq!(line_key(&mut s, Key::Char('a'), &cx), LineKey::Typed);
    assert_eq!(s.field().secret().as_str(), "azoo zone abando");
    let _ = line_key(&mut s, Key::Tab, &cx);
    assert_eq!(s.field().secret().as_str(), "azoo zone abando");
    assert_eq!(line_key(&mut s, Key::Enter, &cx), LineKey::Part);
    // A share's words are of SLIP-39's own list.
    let mut s = on(Form::Slip39);
    line(&mut s, "academi");
    let _ = line_key(&mut s, Key::Tab, &cx);
    assert_eq!(s.field().secret().as_str(), "academic ");
    let mut s = on(Form::Xprv);
    line(&mut s, "xprv9");
    assert_eq!(line_key(&mut s, Key::Enter, &cx), LineKey::Make);
}

/// Invariant: A paste gives the line what its keys would: words in small letters with single spaces, a codex32 string without its spaces, a key joined over its line breaks; a text with a character the form does not take, an empty one, one too long, one for a form not typed as text or one pasted with a stick in is refused whole, and the line stays as it was.
/// Regression: A paste leaves out the character it cannot take or the end of a text too long, so the key is read from other text than was copied.
/// Owner: app
#[test]
fn a_paste_is_what_its_keys_would_type_or_nothing() {
    let view = TestView::device();
    let put = |form: Form, text: &str, view: &TestView| {
        let mut s = on(form);
        typed(&mut s, "ab");
        let took = paste(&mut s, &SecretText::of(text), &view.ctx());
        (took, s.field().secret().as_str().to_owned())
    };
    for (form, text, line) in [
        (
            Form::Slip39,
            " Shadow\n\tPISTOL  academic ",
            "shadow pistol academic",
        ),
        (Form::Codex32, "MS12 NAME\r\nA320", "MS12NAMEA320"),
        (Form::Xprv, "xprv9s21\nZrQH143K", "xprv9s21ZrQH143K"),
    ] {
        assert_eq!(put(form, text, &view), (true, line.to_owned()));
    }
    let long = "x".repeat(257);
    for (form, text) in [
        (Form::Slip39, "shadow 7 pistol"),
        (Form::Codex32, "ms12-name"),
        (Form::Xprv, "xprv\u{7}9"),
        (Form::Xprv, " \n "),
        (Form::Xprv, &long),
    ] {
        assert_eq!(put(form, text, &view), (false, "ab".to_owned()), "{text:?}");
    }
    assert!(!put(Form::Words, "abandon", &view).0);
    let stick = TestView::device().with_stick_attached();
    assert_eq!(put(Form::Xprv, "xprv9", &stick), (false, "ab".to_owned()));
}

mod parts {
    use faraday_app_test::TestView;
    use faraday_bip::bip39::Language;
    use faraday_bip::codex32::Codex32;
    use faraday_forms::Form;

    use crate::{PartProblem, Parts, Took};

    /// BIP 93's 2-of-n vector, shares A and C.
    const SHARE_A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
    const SHARE_C: &str = "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";
    /// BIP 93's unshared secret, of another identifier.
    const SECRET: &str = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";
    /// SLIP-39's 2-of-3 vector, two shares, and a share of another set.
    const SLIP_A: &str = "shadow pistol academic always adequate wildlife fancy gross oasis cylinder mustang wrist rescue view short owner flip making coding armed";
    const SLIP_B: &str = "shadow pistol academic acid actress prayer class unknown daughter sweater depict flip twice unkind craft early superior advocate guest smoking";
    const SLIP_OTHER: &str = "humidity disease academic always aluminum jewelry energy woman receiver strategy amuse duckling lying evidence network walnut tactics forget hairy rebound impulse brother survive clothes stadium mailman rival ocean reward venture always armed unwrap";
    const ZEROS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    const LEGAL: &str =
        "legal winner thank year wave sausage worth useful legal winner thank yellow";

    /// Invariant: SLIP-39 shares are ready at their threshold and not before, and a share in already, one of another set or a line that is no share is refused by its own reason and counts for nothing.
    /// Regression: The same share twice, or shares of two sets, count towards the threshold, so a key is offered that the shares do not make.
    /// Owner: app
    #[test]
    fn shares_of_one_set_count_once_each() {
        let view = TestView::device();
        let cx = view.ctx();
        let mut p = Parts::default();
        let mut take = |line: &str| {
            let took = p.take(Form::Slip39, line, &cx);
            (took.err(), p.count(Form::Slip39), p.ready(Form::Slip39))
        };
        assert!(matches!(take(SLIP_A), (None, 1, false)));
        assert!(matches!(
            take(SLIP_A),
            (Some(PartProblem::ShareDuplicate), 1, false)
        ));
        assert!(matches!(
            take(SLIP_OTHER),
            (Some(PartProblem::OtherSeedString), 1, false)
        ));
        let typo = SLIP_B.replace("smoking", "academic");
        assert!(matches!(
            take(&typo),
            (Some(PartProblem::NotSlip39(_)), 1, false)
        ));
        assert!(matches!(take(SLIP_B), (None, 2, true)));
    }

    /// Invariant: codex32 strings of one seed make the key at their threshold, the unshared secret at once; the same string again adds nothing, one of another seed is refused, and one that fails its checksum is refused by its index.
    /// Regression: A string typed twice counts as two, or a string of another seed is taken beside the first.
    /// Owner: app
    #[test]
    fn strings_of_one_seed_count_once_each() {
        let view = TestView::device();
        let cx = view.ctx();
        let mut p = Parts::default();
        let mut take = |line: &str| {
            let took = p.take(Form::Codex32, line, &cx);
            (took, p.count(Form::Codex32), p.ready(Form::Codex32))
        };
        assert!(matches!(take(SHARE_A), (Ok(Took::In), 1, false)));
        assert!(matches!(take(SHARE_A), (Ok(Took::Already), 1, false)));
        assert!(matches!(
            take(SECRET),
            (Err(PartProblem::OtherSeedString), 1, false)
        ));
        let typo = SHARE_C.replace("6pn", "6pp");
        assert!(matches!(
            take(&typo),
            (
                Err(PartProblem::NotCodex32 {
                    index: Some(b'c'),
                    ..
                }),
                1,
                false
            )
        ));
        assert!(matches!(take(SHARE_C), (Ok(Took::Whole), 2, true)));
        let mut p = Parts::default();
        assert!(matches!(
            p.take(Form::Codex32, SECRET, &cx),
            Ok(Took::Whole)
        ));
    }

    /// Invariant: Another string at an index already in changes nothing until the person answers: the one held stays, and Replace puts the other in its place, never beside it.
    /// Regression: The string typed last takes the place of the one held unasked, or both stay and count as two.
    /// Owner: app
    #[test]
    #[allow(
        clippy::disallowed_methods,
        reason = "two made-up secrets of one identifier, for two strings at one index"
    )]
    fn a_string_that_clashes_waits_for_the_answer() {
        let view = TestView::device();
        let cx = view.ctx();
        let made = |seed: [u8; 16]| Codex32::from_seed(2, *b"name", &seed).expect("a secret");
        let (one, two) = (made([1; 16]), made([2; 16]));
        let (one, two) = (one.encode(), two.encode());
        let mut p = Parts::default();
        assert!(p.take(Form::Codex32, one.as_str(), &cx).is_ok());
        let Ok(Took::Clash(clash)) = p.take(Form::Codex32, two.as_str(), &cx) else {
            panic!("another string at S");
        };
        assert_eq!(clash.letter(), 'S');
        assert_eq!(p.codex32()[0].encode().as_str(), one.as_str());
        assert!(p.put_in_place(clash, &cx));
        assert_eq!(p.count(Form::Codex32), 1);
        assert_eq!(p.codex32()[0].encode().as_str(), two.as_str());
    }

    /// Invariant: Seed XOR parts are whole BIP-39 words of one length, in either case, and two or more make the words of their bits combined; a part that fails its checksum or has another length is refused and not counted.
    /// Regression: A part with a typo or of another length is combined in, so the words made are of a key the person never had.
    /// Owner: app
    #[test]
    fn seed_xor_parts_are_checked_before_they_combine() {
        let view = TestView::device();
        let cx = view.ctx();
        let mut p = Parts::default();
        assert!(p.take(Form::Xor, &ZEROS.to_uppercase(), &cx).is_ok());
        assert!(!p.ready(Form::Xor));
        assert!(matches!(p.xor_words(), Err(PartProblem::XorNeeds)));
        assert!(matches!(
            p.take(Form::Xor, &LEGAL.replace("yellow", "year"), &cx),
            Err(PartProblem::NotWords(_))
        ));
        let long = format!("{}art", "abandon ".repeat(23));
        assert!(matches!(
            p.take(Form::Xor, &long, &cx),
            Err(PartProblem::EveryPartHas)
        ));
        assert_eq!(p.count(Form::Xor), 1);
        assert!(p.take(Form::Xor, LEGAL, &cx).is_ok());
        assert!(p.ready(Form::Xor));
        let words = p.xor_words().map_err(|_| ()).expect("two parts");
        let words: Vec<&str> = words
            .indices()
            .iter()
            .map(|&i| Language::English.word(i))
            .collect();
        assert_eq!(words.join(" "), LEGAL, "a part of zeros changes nothing");
    }
}

mod slot {
    use core::str::FromStr;

    use faraday_bip::bitcoin::bip32::Xpub;
    use faraday_bip::keys::Fingerprint;
    use faraday_text::Text;

    use crate::{SlotKey, SlotRefusal, Wants};

    /// BIP 32's test vector 1, the master key and its first hardened child.
    const MASTER: &str = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";
    const CHILD: &str = "xpub68Gmy5EdvgibQVfPdqkBBCHxA5htiqg55crXYuXoQRKfDBFA1WEjWgP6LHhwBZeNK1VTsfTFUHCdrfp1bgwQ9xv5ski8PX9rL2dZXvgGDnw";
    const FP: Fingerprint = Fingerprint([0x34, 0x42, 0x19, 0x3e]);

    fn described() -> Wants {
        Wants::Described(vec![SlotKey {
            fingerprint: FP,
            key: Some((Text::of("m"), Text::of(MASTER))),
        }])
    }

    /// Invariant: A described wallet takes a seed for a slot only when the seed's whole extended key at the slot's path is the slot's key; a seed that has the slot's four-byte fingerprint and another key is refused.
    /// Regression: A slot matched by fingerprint alone takes a seed made with a wrong passphrase that happens to share it, or a forged fingerprint, as the wallet's key (main 070ceab53).
    /// Owner: app
    #[test]
    fn a_slot_is_matched_by_its_whole_key_not_its_fingerprint() {
        let same = |_: &_| Xpub::from_str(MASTER).ok();
        let other = |_: &_| Xpub::from_str(CHILD).ok();
        let wants = described();
        assert_eq!(wants.refusal(FP, Some(&same)), None);
        assert_eq!(wants.refusal(FP, Some(&other)), Some(SlotRefusal::NotAKey));
        // A key that cannot be worked out is not the slot's.
        assert_eq!(
            wants.refusal(FP, Some(&|_: &_| None)),
            Some(SlotRefusal::NotAKey)
        );
    }

    /// Invariant: A described wallet refuses a seed whose fingerprint is none of its slots', and with no key to match yet it finds the slot by fingerprint.
    /// Regression: A seed of another wallet is taken for a slot, or a seed of the wallet is refused before it is loaded and its key can be read.
    /// Owner: app
    #[test]
    fn a_described_wallet_refuses_a_fingerprint_it_does_not_name() {
        let wants = described();
        assert_eq!(
            wants.refusal(Fingerprint([1, 2, 3, 4]), None),
            Some(SlotRefusal::NotAKey)
        );
        assert_eq!(wants.refusal(FP, None), None);
    }

    /// Invariant: A wallet made from the seeds takes a seed already taken again, takes a new one while a slot is empty, and refuses a new one when every slot is filled.
    /// Regression: A fourth seed is taken for a wallet of three keys, or a seed taken already is refused as a second.
    /// Owner: app
    #[test]
    fn a_wallet_from_seeds_refuses_a_new_seed_when_every_slot_is_filled() {
        let full = Wants::Seeds {
            taken: vec![FP],
            room: false,
        };
        assert_eq!(full.refusal(FP, None), None);
        assert_eq!(
            full.refusal(Fingerprint([9, 9, 9, 9]), None),
            Some(SlotRefusal::EverySlot)
        );
        let room = Wants::Seeds {
            taken: vec![FP],
            room: true,
        };
        assert_eq!(room.refusal(Fingerprint([9, 9, 9, 9]), None), None);
        assert_eq!(Wants::Any.refusal(Fingerprint([9, 9, 9, 9]), None), None);
    }
}
