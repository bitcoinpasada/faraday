//! Sign with {key}: the time the signatures will carry, read off the clock with its time of day
//! and zone, and the Set the time button beside it, by drawn presses alone from the vault's GPG
//! keys.

use super::gpg_restore::{at_the_gpg_keys_with, key_rows};
use super::{Contents, Press, Run, gpg};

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
