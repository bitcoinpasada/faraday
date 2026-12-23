//! An Electrum key's words copied by hand and checked on Back up's copy item, as a person does it
//! (`docs/KEY-FORMS.md` §8.4): the words typed on Add a key's Electrum form, Load its Electrum
//! wallet from the key's details, the wallet's Back up, and Check my copy typed back. The words
//! are Electrum's own test case (`tools/vectors/electrum/vectors.json`).
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press.

use faraday_port::event::{Input, Key};
use faraday_present::{FlowPress, SessionPress};
use faraday_strings::{EN, fill};

use super::electrum_words::{SEGWIT, add, on_the_electrum_form};
use super::{Run, back_up, back_up_continue, session_press, understood};
use crate::{AppPress, Press};

/// The last of the segwit words, drawn by Show the seed.
pub(super) const LAST: &str = "silver";

/// An extension of the person's own, typed on Add a key's Electrum form.
pub(super) const EXTENSION: &str = "Électrum pass";

pub(super) fn is(want: fn(&SessionPress) -> bool) -> impl Fn(&Press) -> bool {
    move |p| session_press(p).is_some_and(want)
}

/// Whether the drawn press is the wallet card's Back up.
pub(super) fn backs_up(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Wallets(faraday_wallets::Press::Act {
                act: faraday_wallets::Act::BackUp,
                ..
            })
        )))
    )
}

/// Whether the drawn press is one of the checklist's rows.
fn a_row(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Backup(FlowPress::Own(faraday_backup::Press::Open(_)))
        )))
    )
}

/// A control anywhere on the page: the wheel up to the top, then down, as a person looks.
pub(super) fn seek(run: &mut Run, is: &dyn Fn(&Press) -> bool) -> bool {
    run.wheel_until(is, -40);
    run.wheel_until(is, 40);
    run.draws_where(is)
}

/// Electrum's segwit words loaded with `extension` on the wide window, their wallet loaded from
/// the key's details, and its Back up begun from the wallet's card on its page: the checklist
/// made and walked to the copy item.
pub(super) fn at_the_copy(extension: &str) -> Run {
    let mut run = on_the_electrum_form(Run::start_at(1280, 800, 96));
    add(&mut run, SEGWIT, extension);
    run.touch_where(is(|s| matches!(s, SessionPress::Key(_))));
    run.rest();
    // Load its Electrum wallet opens the wallet's page.
    run.touch_where(is(|s| matches!(s, SessionPress::ElectrumWallet(_))));
    run.rest();
    assert!(
        seek(&mut run, &backs_up),
        "the wallet's card offers Back up"
    );
    run.touch_where(backs_up);
    run.rest();
    to_the_copy(&mut run);
    run
}

/// A backup just begun on its plan: the checklist made and walked by its own presses to the copy
/// item.
pub(super) fn to_the_copy(run: &mut Run) {
    let forward = back_up_continue();
    let show = back_up(FlowPress::Own(faraday_backup::Press::CopyShow));
    // Make the checklist.
    run.scroll_to(&forward);
    run.touch(&forward);
    for _ in 0..6 {
        run.rest();
        if seek(run, &|p| *p == show) {
            return;
        }
        if seek(run, &a_row) {
            // The checklist: the one row that opens, the item before the copy.
            run.touch_where(a_row);
        } else {
            // That item's own Done, which goes on to the next.
            seek(run, &|p| *p == forward);
            run.touch(&forward);
        }
    }
    panic!("the checklist reaches the copy item: {:?}", run.texts());
}

pub(super) fn typed(run: &mut Run, text: &str) {
    for c in text.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
}

/// Check my copy, the open item's Continue, and `text` typed into it.
pub(super) fn check(run: &mut Run, text: &str) {
    let forward = back_up_continue();
    assert!(
        seek(run, &|p| *p == forward),
        "Check my copy is drawn: {:?}",
        run.texts()
    );
    run.touch(&forward);
    run.rest();
    typed(run, text);
}

fn says(run: &Run, line: &str) -> bool {
    run.texts().iter().any(|t| t == line)
}

/// Invariant: On an Electrum key's wallet, Back up's copy item shows Electrum's words behind the device check, offers no SeedQR or scan, and Check my copy typed back says the copy matches; with one word changed it names that word.
/// Regression: The copy item of an Electrum key showed nothing, compared the copy as BIP-39 words and never matched, or the key was not in the plan at all, so a person who wrote down Electrum's words could not check them.
/// Owner: app
#[test]
fn an_electrum_keys_words_are_shown_and_checked_on_its_copy_item() {
    let mut run = at_the_copy("");
    run.watch_text();
    assert!(
        !run.draws_where(|p| *p == back_up(FlowPress::Own(faraday_backup::Press::CopySeedQr))),
        "an Electrum seed has no SeedQR to show"
    );
    assert!(
        !run.draws_where(|p| *p == back_up(FlowPress::Own(faraday_backup::Press::CopyScan))),
        "nor a scan of one"
    );
    let show = back_up(FlowPress::Own(faraday_backup::Press::CopyShow));
    run.touch(&show);
    run.rest();
    understood(&mut run);
    run.rest();
    run.scroll_to(&show);
    assert!(
        run.texts().iter().any(|t| t == LAST),
        "Show the seed draws Electrum's words: {:?}",
        run.texts()
    );
    check(&mut run, &format!("{} ", SEGWIT.replace(LAST, "gold")));
    assert!(
        says(&run, &fill(EN.copy_check_word_differs, &["12"])),
        "the word that differs is named: {:?}",
        run.texts()
    );
    // The eleven words before it stay: the last is typed again.
    typed(&mut run, &format!("{LAST} "));
    assert!(
        says(&run, EN.copy_check_your_copy),
        "the copy matches: {:?}",
        run.texts()
    );
}

/// Invariant: On an Electrum key loaded with an extension, Back up's passphrase line checks the extension typed back: another says it differs, and the extension in capitals, which Electrum's normalisation makes the same, matches.
/// Regression: The extension was not on the plan, was compared byte for byte as a BIP-39 passphrase, or was compared with the words, so a correct copy in capitals was refused or a wrong one accepted.
/// Owner: app
#[test]
fn an_electrum_keys_extension_is_checked_on_its_passphrase_line() {
    let mut run = at_the_copy(EXTENSION);
    run.watch_text();
    check(&mut run, &format!("{SEGWIT} "));
    assert!(says(&run, EN.copy_check_your_copy), "{:?}", run.texts());
    // The copy item's Continue goes on to the passphrase line.
    let forward = back_up_continue();
    seek(&mut run, &|p| *p == forward);
    run.touch(&forward);
    run.rest();
    assert!(
        seek(&mut run, &|p| *p
            == back_up(FlowPress::Own(faraday_backup::Press::CopyShow))),
        "the passphrase line is open: {:?}",
        run.texts()
    );
    check(&mut run, "electrum pas");
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(
        says(&run, EN.copy_check_passphrase_differs),
        "another extension differs: {:?}",
        run.texts()
    );
    check(&mut run, "ÉLECTRUM PASS");
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(
        says(&run, EN.copy_check_passphrase_matches),
        "the extension matches: {:?}",
        run.texts()
    );
}

/// Invariant: A word of an Electrum key typed back in Check my copy leaves the page once it is taken, and the one being typed is drawn.
/// Regression: Each word of the seed typed back stood in the clear beside the next (main's `Cells::masked`).
/// Owner: app
#[test]
fn an_electrum_word_typed_back_leaves_the_page_once_taken() {
    let mut run = at_the_copy("");
    run.watch_text();
    let drawn = |run: &Run, word: &str| run.texts().iter().any(|t| t.contains(word));
    // Neither word is the seed's; "zoo" is taken at its last letter.
    check(&mut run, "zo");
    assert!(drawn(&run, "zo"), "the word being typed is drawn");
    typed(&mut run, "o");
    assert!(!drawn(&run, "zo"), "the word taken is not");
    typed(&mut run, "wr");
    assert!(!drawn(&run, "zo"), "nor beside the next");
    assert!(drawn(&run, "wr"), "which is drawn");
}
