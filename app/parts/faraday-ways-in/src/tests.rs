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

/// Invariant: Add a key shows Scan, the words and codex32 first and puts every other form it takes, then the 15, 18 and 21 word counts, under Other forms.
/// Regression: A form an opener takes is listed by neither the first ways nor Other forms, so no press reaches it.
/// Owner: app
#[test]
fn add_a_key_lists_every_form_once() {
    let first = Opening::AddAKey.up_front();
    assert_eq!(
        first,
        &[Way::Scan, Way::Form(Form::Words), Way::Form(Form::Codex32)]
    );
    let others = Opening::AddAKey.others(0);
    assert_eq!(
        forms(&others),
        vec![
            Form::Slip39,
            Form::Xor,
            Form::Krux,
            Form::Xprv,
            Form::HexSeed
        ]
    );
    assert_eq!(
        &others[others.len() - 3..],
        &[Way::Words(15), Way::Words(18), Way::Words(21)]
    );
}

/// Invariant: Check's backup menu takes no word form, and Check a signer's Other forms is always a sheet.
/// Regression: The backup check offers the words form, which loads a key where the check only reads a copy.
/// Owner: app
#[test]
fn the_backup_check_takes_no_word_form() {
    let all: Vec<Form> = Opening::CheckBackup.opener().forms.to_vec();
    assert!(!all.contains(&Form::Words));
    assert_eq!(
        forms(&Opening::CheckBackup.others(0)),
        vec![Form::Slip39, Form::Xor, Form::Krux]
    );
    assert!(Opening::CheckSigner.sheet_only());
    assert!(!Opening::AddAKey.sheet_only());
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
        Msg::Grid(grid::Msg::Key(Key::Char('a'), false)),
        &view.ctx(),
    ));
    assert!(s.holds().typed);
    s.at_lock();
    assert!(!s.holds().any());
}
