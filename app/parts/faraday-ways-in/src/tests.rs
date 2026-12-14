//! The ways in's rules: which ways each opener shows first and which are under Other forms, the
//! form pick, and what a lock leaves of what was typed.

use faraday_app_test::{TestView, seen};
use faraday_forms::Form;
use faraday_kernel::AtLock;
use faraday_port::event::Key;
use faraday_word_grid as grid;

use crate::{Msg, Opening, Press, State, Way, update};

fn forms(ways: &[Way]) -> Vec<Form> {
    ways.iter()
        .filter_map(|w| match w {
            Way::Form(f) => Some(*f),
            _ => None,
        })
        .collect()
}

/// Invariant: Add a key puts every form it takes that is not up front under Other forms, and no word count: the lengths are the word grid's.
/// Regression: A form an opener takes is listed by neither the first ways nor Other forms, so no press reaches it.
/// Owner: app
#[test]
fn add_a_key_lists_every_form_once() {
    let others = Opening::AddAKey.others(0);
    assert_eq!(
        forms(&others),
        vec![
            Form::Slip39,
            Form::Xor,
            Form::Krux,
            Form::Xprv,
            Form::HexSeed,
            Form::Electrum
        ]
    );
    assert_eq!(others.len(), 6);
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
    assert!(
        Opening::SpendSign
            .others(2)
            .iter()
            .all(|w| !matches!(w, Way::Holder(_)))
    );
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
    let long = faraday_text::secret::SecretText::of(&"y".repeat(300));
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
    /// Regression: A slot matched by fingerprint alone takes a seed made with a wrong passphrase that happens to share it, or a forged fingerprint, as the wallet's key (main's fix 070ceab53).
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
