//! Sign with {key}: the time the signatures will carry, read off the clock with its time of day
//! and zone, and the Set the time button beside it, by drawn presses alone from the vault's GPG
//! keys; and the way back from Set the time to the sheet with its files still ticked (F63).

use faraday_port::event::{Input, Key};
use faraday_strings::EN;

use super::gpg_restore::{at_the_gpg_keys_with, at_the_gpg_keys_with_files, key_rows};
use super::{Contents, Press, Run, gpg};
use crate::AppPress;

/// The vault's GPG keys, the first key's page, Sign and Sign with {key} up over it.
fn at_the_sign_sheet() -> Run {
    let mut run = at_the_gpg_keys_with("release.pdf", b"%PDF-1.4 release notes".to_vec());
    run.watch_text();
    let first = key_rows(&run)[0];
    run.touch(&Press::Vaults(faraday_vaults::Press::Contents(
        Contents::Item(first),
    )));
    run.touch(&gpg(faraday_gpg::Press::Sign));
    run.touch(&gpg(faraday_gpg::Press::SignSheet));
    run
}

/// Invariant: Sign with {key} shows the signature time as the clock reads, date, time of day and zone, and its Set the time opens the settings page that sets the clock.
/// Regression: The sheet showed the date alone with no way to set the time, so a clock a day off signed with a wrong date unseen.
/// Owner: app
#[test]
fn the_sign_sheet_reads_the_clock_and_sets_the_time() {
    let mut run = at_the_sign_sheet();
    let set = gpg(faraday_gpg::Press::SetTime);
    run.scroll_to(&set);
    assert!(run.draws_where(|p| *p == set), "Set the time is drawn");
    assert!(
        run.texts().iter().any(|t| {
            let b = t.as_bytes();
            t.ends_with("UTC")
                && t.len() == 23
                && b[4] == b'-'
                && b[10] == b' '
                && b[13] == b':'
                && b[16] == b':'
        }),
        "the signature time reads date, time of day and zone: {:?}",
        run.texts()
    );
    let page = run.page();
    run.touch(&set);
    assert_ne!(run.page(), page, "Set the time is shown");
    let settings = faraday_settings::ANCHORS
        .iter()
        .find(|a| a.scope == "settings.SetTime")
        .map(|a| (a.scope, a.n));
    assert_eq!(Some(run.page()), settings);
}

/// Two files in the Inbox, the first key's page, both files ticked and Sign with {key} up.
fn at_the_sign_sheet_with_two_ticked() -> Run {
    let mut run = at_the_gpg_keys_with_files(vec![
        ("manual.pdf", b"%PDF-1.4 the manual".to_vec()),
        ("release.pdf", b"%PDF-1.4 release notes".to_vec()),
    ]);
    run.watch_text();
    let first = key_rows(&run)[0];
    run.touch(&Press::Vaults(faraday_vaults::Press::Contents(
        Contents::Item(first),
    )));
    run.touch(&gpg(faraday_gpg::Press::Sign));
    for k in 0..2 {
        let tick = gpg(faraday_gpg::Press::Tick(k));
        run.scroll_to(&tick);
        run.touch(&tick);
    }
    run.touch(&gpg(faraday_gpg::Press::SignSheet));
    assert!(
        two_ticked(&mut run),
        "both files are ticked: {:?}",
        run.texts()
    );
    run
}

/// The sheet is up over the key's page with both files ticked: its hold, scrolled to as a person
/// scrolls to it, counts two.
fn two_ticked(run: &mut Run) -> bool {
    run.scroll_to(&gpg(faraday_gpg::Press::SignCancel));
    let hold = EN.vault_hold_to_sign_files.replace("{}", "2");
    run.texts().contains(&hold)
}

/// The signature time the sheet reads, as drawn beside its Set the time.
fn reading(run: &mut Run) -> Option<String> {
    // From the page's top down to the button, as a person scrolls back to it.
    run.wheel_until(&|_| false, -40);
    run.scroll_to(&gpg(faraday_gpg::Press::SetTime));
    run.texts()
        .into_iter()
        .find(|t| t.len() >= 23 && t.as_bytes()[10] == b' ' && t.contains(" UTC"))
}

/// Set the time pressed on the sheet: the settings page that sets the clock is shown.
fn to_set_the_time(run: &mut Run) {
    let set = gpg(faraday_gpg::Press::SetTime);
    run.scroll_to(&set);
    run.touch(&set);
    assert_eq!(run.page().0, "settings.SetTime", "Set the time is shown");
}

/// A way out of Set the time, by its name, and the presses that take it.
type Way = (&'static str, fn(&mut Run));

/// Invariant: Set the time opened from Sign with {key} comes back to the sheet when it is left by Back, Escape, Keep this time, Set or Enter, with the same files ticked and the clock's new reading (F63).
/// Regression: Set the time from the sheet landed on Settings, and the key's page and both ticks were lost, so a person who checked the clock began the signing again from the vault.
/// Owner: app
#[test]
fn set_the_time_from_the_sign_sheet_comes_back_to_it_with_the_files_ticked() {
    let mut run = at_the_sign_sheet_with_two_ticked();
    let vault_page = run.page();
    let ways: [Way; 5] = [
        ("Back", |run| {
            run.touch(&Press::Settings(faraday_settings::Press::SetTimeBack));
        }),
        // The first Escape leaves the field the page opened on.
        ("Escape", |run| {
            run.input(Input::Key(Key::Escape));
            run.rest();
            run.input(Input::Key(Key::Escape));
        }),
        // Keep this time and Set are drawn once a zone is chosen.
        ("Keep this time", |run| {
            let list = Press::Settings(faraday_settings::Press::ZoneList(true));
            run.scroll_to(&list);
            run.touch(&list);
            run.touch_where(|p| matches!(p, Press::Settings(faraday_settings::Press::Zone(_))));
            run.touch(&Press::Settings(faraday_settings::Press::Keep));
        }),
        ("Set", |run| {
            run.typed("11:00");
            run.touch(&Press::Settings(faraday_settings::Press::Set));
        }),
        ("Enter", |run| {
            run.typed("12:00");
            run.input(Input::Key(Key::Enter));
        }),
    ];
    for (way, leave) in ways {
        to_set_the_time(&mut run);
        leave(&mut run);
        run.rest();
        assert_eq!(run.page(), vault_page, "{way} shows the vault page again");
        assert!(
            two_ticked(&mut run),
            "{way}: the sheet is up with both files ticked: {:?}",
            run.texts()
        );
    }
    let read = reading(&mut run).unwrap_or_default();
    assert!(
        read.contains(" 12:00:"),
        "the sheet reads the time set: {read:?} in {:?}",
        run.texts()
    );
}

/// Invariant: Settings left from Set the time for another page ends the signing that asked for it, as any leaving of the key's page does.
/// Regression: The sheet kept for the way back stayed after the person went elsewhere, so the vault opened later showed a key's page and ticks from an earlier visit.
/// Owner: app
#[test]
fn leaving_set_the_time_elsewhere_ends_the_sign() {
    let mut run = at_the_sign_sheet_with_two_ticked();
    to_set_the_time(&mut run);
    run.touch(&Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::Home,
    ))));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    run.rest();
    assert!(!two_ticked(&mut run), "no sheet: {:?}", run.texts());
    assert!(
        !run.draws_where(|p| *p == gpg(faraday_gpg::Press::Sign)),
        "the key's page is not shown"
    );
}

/// Invariant: Set the time, gone to from a page and come back from, is off the way: the mouse's forward button does not open it again.
/// Regression: Set the time stayed on the trail after the person came back from it, so Forward opened it again with nothing to set it for (main 3f3b64116)
/// Owner: app
#[test]
fn set_the_time_left_is_not_opened_again_by_forward() {
    let mut run = at_the_sign_sheet();
    let page = run.page();
    to_set_the_time(&mut run);
    run.touch(&Press::Settings(faraday_settings::Press::SetTimeBack));
    assert_eq!(run.page(), page, "back on the sheet's page");
    run.input(Input::Forward);
    run.rest();
    assert_eq!(run.page(), page, "nothing to open");
}
