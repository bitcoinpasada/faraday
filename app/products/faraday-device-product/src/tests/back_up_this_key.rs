//! Back up this key in a key's details, as a person does it: the key's copy made and typed back,
//! and Settings' Remove every key, which asks first only until then.

use faraday_present::{FlowPress, SessionPress};
use faraday_strings::{EN, fill};

use super::electrum_copy::{LAST, check, is, seek, to_the_copy, typed};
use super::electrum_words::{SEGWIT, add, on_the_electrum_form};
use super::remove_keys::remove_every;
use super::{AppPress, Page, Press, Run, back_up, settings_page};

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
