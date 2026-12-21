//! Generate with dice on Make a new vault, by presses and keys alone (`docs/VAULT.md` §3.1;
//! `main`'s `vault/dice.rs`).

use faraday_randomness::Pad;
use faraday_strings::EN;
use faraday_vault_list::{CreatePress, Press as List};

use super::backup_kef_paper::plug;
use super::{Kit, Run};
use crate::{AppPress, Press};

fn create(p: CreatePress) -> Press {
    Press::Vaults(faraday_vaults::Press::List(List::Flow(
        faraday_present::FlowPress::Own(p),
    )))
}

fn press(run: &mut Run, p: &Press) {
    run.scroll_to(p);
    run.touch(p);
    run.rest();
}

/// The word five ones make in the long list is drawn, whole.
fn word_drawn(run: &mut Run) -> bool {
    run.page_lines().iter().any(|t| t == "abacus")
}

/// Invariant: Generate with dice on Make a new vault opens the pad, five rolls draw their word, a stick put in takes the rolls and the word off the screen until it is out, and six words used become the passphrase, with their own bits said.
/// Regression: Make a new vault drew no Generate with dice, so a passphrase could only be typed.
/// Owner: app
#[test]
fn a_new_vaults_passphrase_is_rolled_with_dice() {
    let kit = Kit::with_an_empty_stick();
    let mut run = Run::start_kit(&kit.0, 1024, 600, 170);
    plug(&mut run, false);
    run.watch_text();
    run.touch(&Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    ))));
    run.rest();
    press(&mut run, &create(CreatePress::Dice(0)));
    let one = create(CreatePress::Pad(Pad::Face(1)));
    assert!(!word_drawn(&mut run));
    for _ in 0..5 {
        press(&mut run, &one);
    }
    assert!(word_drawn(&mut run), "five rolls: {:?}", run.texts());
    plug(&mut run, true);
    assert!(!word_drawn(&mut run) && !run.draws_where(|p| *p == one));
    plug(&mut run, false);
    run.scroll_to(&one);
    assert!(word_drawn(&mut run), "the stick out: {:?}", run.texts());
    run.typed(&"1".repeat(25));
    run.rest();
    press(&mut run, &create(CreatePress::Pad(Pad::Use)));
    let lines = run.page_lines();
    assert!(
        lines.iter().any(|t| t.contains("77.5 bits from dice")),
        "the words' own bits: {lines:?}"
    );
    assert!(!run.draws_where(|p| *p == one), "the entry is put away");
    assert!(
        !lines.iter().any(|t| t == EN.vault_no_passphrase),
        "the boxes hold the words"
    );
}

/// Invariant: A rolled word pressed opens the word list at that word, drawn, however far down the list it stands.
/// Regression: The marked word's place was told only while its row was drawn, so a word below the sheet's first rows was never scrolled to.
/// Owner: app
#[test]
fn a_rolled_word_opens_the_list_at_its_row() {
    let kit = Kit::with_an_empty_stick();
    let mut run = Run::start_kit(&kit.0, 1024, 600, 170);
    plug(&mut run, false);
    run.watch_text();
    run.touch(&Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    ))));
    run.rest();
    press(&mut run, &create(CreatePress::Dice(0)));
    let six = create(CreatePress::Pad(Pad::Face(6)));
    for _ in 0..5 {
        press(&mut run, &six);
    }
    let rolled = |p: &Press| matches!(p, Press::Vaults(v) if v.dice_word().is_some());
    run.scroll_where(rolled);
    let word = run
        .runtime
        .hits()
        .iter()
        .find(|h| rolled(&h.press))
        .map(|h| h.press.clone())
        .expect("the rolled word is pressable");
    run.touch(&word);
    // The glide to a word so far down takes more than one rest.
    for _ in 0..6 {
        run.rest();
    }
    // The long list's last word, which five sixes make: its row of the sheet is drawn.
    let row = Press::App(AppPress::Device(faraday_device::Press::WordList(
        faraday_word_list::Press::Mark(7775),
    )));
    assert!(
        run.draws_where(|p| *p == row),
        "the word's row is not in view"
    );
}
