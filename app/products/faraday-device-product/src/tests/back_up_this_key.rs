//! Back up this key in a key's details, as a person does it: the key's copy made and typed back,
//! and Settings' Remove every key, which asks first only until then.
//!
//! Each test makes a wallet and types its words back, so each takes over a second.

#![cfg(test)]

use faraday_backup::board::{BoardPress, Ready};
use faraday_port::event::{Input, Key};
use faraday_present::{FlowPress, SessionPress};
use faraday_strings::{EN, fill};

use super::backup_sticks_read_back::{PASS, board, words_on_paper_checked};
use super::electrum_copy::{EXTENSION, LAST, at_the_copy, check, is, seek, to_the_copy, typed};
use super::electrum_words::{SEGWIT, add, on_add_a_key, on_the_electrum_form};
use super::remove_keys::remove_every;
use super::{
    AppPress, ORDINARY, Page, Press, Run, back_up, create_flow, making_a_wallet_on, settings_page,
};

/// The key's details on Home or the page shown, from its row in the session pane: Settings opens
/// none, and the row of details still open is left, as pressing it again closes them.
fn details(run: &mut Run) {
    let open = |s: &SessionPress| {
        matches!(
            s,
            SessionPress::ElectrumWallet(_) | SessionPress::BackUpKey(_)
        )
    };
    if run.page() == settings_page() {
        run.touch(&Press::App(AppPress::Open(Page::Device(
            faraday_device::Page::Home,
        ))));
        run.rest();
    }
    if !run.draws_where(is(open)) {
        run.touch_where(is(|s| matches!(s, SessionPress::Key(_))));
        run.rest();
    }
    assert!(run.draws_where(is(open)), "the details: {:?}", run.texts());
}

/// Settings' Remove every key pressed: whether its sheet comes up and names the key as kept nowhere
/// else. The sheet is put away again.
fn asks_first(run: &mut Run) -> bool {
    run.touch(&Press::App(AppPress::Open(Page::Settings(
        faraday_settings::Page::Settings,
    ))));
    assert_eq!(run.page(), settings_page());
    run.touch(&remove_every());
    run.after_the_slide();
    if run.sheets() == 0 {
        return false;
    }
    let texts = run.texts();
    assert!(
        texts.iter().any(|t| t.ends_with(EN.vaults_nowhere_else)),
        "{texts:?}"
    );
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Away,
    ))));
    run.rest();
    true
}

/// Invariant: Back up this key, in the details of a key whose wallet is loaded, opens that wallet's copy of the key. With the backup opened and the copy not typed back, Settings' Remove every key asks first, as for a key kept nowhere else; once the whole copy is typed back it removes the key at one press.
/// Regression: Back up this key was drawn and led nowhere; or opening the backup counted as a copy, so Remove every key took the last copy of the key without asking; or a copy checked whole was still said to be nowhere else.
/// Owner: app
#[test]
fn a_key_backed_up_from_its_details_is_removed_without_asking_once_its_copy_is_checked() {
    let mut run = on_the_electrum_form(Run::start_at(1280, 800, 96));
    add(&mut run, SEGWIT, "");
    details(&mut run);
    let offered = is(|s| matches!(s, SessionPress::BackUpKey(_)));
    assert!(!run.draws_where(&offered), "no wallet backs it up yet");
    run.touch_where(is(|s| matches!(s, SessionPress::ElectrumWallet(_))));
    run.rest();
    details(&mut run);
    assert!(run.texts().iter().any(|t| t == EN.key_back_up_this_key));
    run.touch_where(&offered);
    run.rest();
    to_the_copy(&mut run);
    assert!(asks_first(&mut run), "the copy is shown to be made");

    // The details now say the backup is under way, and lead back to the same item.
    details(&mut run);
    let texts = run.texts();
    assert!(
        texts.iter().any(|t| t == EN.backup_flow_continue),
        "{texts:?}"
    );
    run.touch_where(&offered);
    run.rest();
    let show = back_up(FlowPress::Own(faraday_backup::Press::CopyShow));
    assert!(seek(&mut run, &|p| *p == show), "{:?}", run.texts());
    check(&mut run, &format!("{} ", SEGWIT.replace(LAST, "gold")));
    assert!(asks_first(&mut run), "the copy typed back differs");

    details(&mut run);
    run.touch_where(&offered);
    run.rest();
    // The eleven words that matched are still typed: the last is typed again.
    typed(&mut run, &format!("{LAST} "));
    assert!(!asks_first(&mut run), "the copy is checked");
    let none = fill(EN.settings_loaded, &["0", EN.settings_keys]);
    assert!(run.texts().contains(&none), "{:?}", run.texts());
}

/// Whether the Lock sheet, as a change of mode in Settings asks it, says a key's copy is checked.
/// The sheet is put away again.
fn lock_says_checked(run: &mut Run) -> bool {
    run.touch(&Press::App(AppPress::Open(Page::Settings(
        faraday_settings::Page::Settings,
    ))));
    let ask = Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    ));
    run.scroll_to(&ask);
    run.touch(&ask);
    run.rest();
    assert_eq!(run.sheets(), 1, "{:?}", run.texts());
    let checked = run
        .texts()
        .iter()
        .any(|t| t.ends_with(EN.vaults_copy_checked));
    run.input(Input::Back);
    run.rest();
    assert_eq!(run.sheets(), 0);
    checked
}

/// With the key's words typed back right and its passphrase not: the Lock sheet does not say its
/// copy is checked and Remove every key asks. Back up this key then opens the passphrase's line, and
/// once `passphrase` is typed back there, the sheet says it and the key goes at one press.
fn goes_only_once_checked(run: &mut Run, passphrase: &str) {
    assert!(!lock_says_checked(run), "the words alone are checked");
    assert!(asks_first(run), "the words alone are checked");
    details(run);
    run.touch_where(is(|s| matches!(s, SessionPress::BackUpKey(_))));
    run.rest();
    check(run, passphrase);
    run.input(Input::Key(Key::Enter));
    run.rest();
    let texts = run.texts();
    assert!(
        texts.iter().any(|t| t == EN.copy_check_passphrase_matches),
        "{texts:?}"
    );
    assert!(lock_says_checked(run), "words and passphrase are checked");
    assert!(!asks_first(run), "words and passphrase are checked");
}

/// Invariant: A key made with a passphrase, its words typed back and its passphrase not, is not said on the Lock sheet to have its copy checked, and Remove every key asks first; once the passphrase is typed back too, the sheet says it and the key goes at one press.
/// Regression: The words alone counted, so a key whose passphrase was written down wrong went unasked, and the words left opened another, empty wallet.
/// Owner: app
#[test]
fn a_key_with_a_passphrase_goes_unasked_only_once_its_passphrase_is_checked() {
    // The one key of the session, so that what the sheets say is said of it.
    let mut run = on_add_a_key(Run::start_at(1280, 800, 96));
    add(&mut run, ORDINARY, PASS);
    let mut run = making_a_wallet_on(run);
    for _ in 0..3 {
        run.scroll_to(&create_flow(FlowPress::continue_hit()));
        run.touch(&create_flow(FlowPress::continue_hit()));
        run.rest();
    }
    board(&mut run, BoardPress::Plan(Ready::PaperOnly));
    words_on_paper_checked(&mut run);
    goes_only_once_checked(&mut run, PASS);
}

/// Invariant: An Electrum key's extension counts as its passphrase does: until it is typed back, the Lock sheet does not say the copy is checked and Remove every key asks first.
/// Regression: The extension was not asked for, so an Electrum key whose words alone were checked went unasked, and the words left opened another, empty wallet.
/// Owner: app
#[test]
fn an_electrum_key_goes_unasked_only_once_its_extension_is_checked() {
    let mut run = at_the_copy(EXTENSION);
    check(&mut run, &format!("{SEGWIT} "));
    goes_only_once_checked(&mut run, EXTENSION);
}
