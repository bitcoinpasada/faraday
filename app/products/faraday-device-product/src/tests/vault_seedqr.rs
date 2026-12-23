//! A key record's Show SeedQR on the vault's contents: the code is drawn by the kit's reveal only
//! once the device check is understood, and it goes when the page leaves the record.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

#![cfg(test)]

use faraday_present::Pressed as _;
use faraday_strings::EN;
use faraday_vault_contents::Press as Contents;

use super::{Run, contents, open_the_vault, with_the_vault};
use crate::{AppPress, Press};

const WIDE: (u16, u16, u16) = (1366, 768, 96);
const SMALL: (u16, u16, u16) = (480, 640, 286);

fn understood(p: &Press) -> bool {
    p.kind() == "faraday-devices.Understood"
}

fn shows(run: &mut Run, line: &str) -> bool {
    run.rest();
    run.texts().iter().any(|t| t == line)
}

/// The test vault on a display of `size`, unlocked by its passphrase, its Load sheet declined, and
/// the page of its key record up.
fn at_the_key(size: (u16, u16, u16)) -> Run {
    let mut run = with_the_vault(size);
    run.watch_text();
    // Vaults from the navigation where it is drawn, else from Home's place (the small panel).
    let open = Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    )));
    if run.draws_where(|p| *p == open) {
        run.touch(&open);
    } else {
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Vaults),
        ))));
    }
    run.rest();
    open_the_vault(&mut run);
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.rest();
    if run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    }
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::Kind(0))));
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
    run
}

fn show_seedqr(run: &mut Run) {
    run.scroll_where(contents(|c| matches!(c, Contents::SeedQr)));
    run.touch_where(contents(|c| matches!(c, Contents::SeedQr)));
    run.rest();
}

/// Invariant: A key record's Show SeedQR draws the code only after the device check is understood, and Hide SeedQR puts it away.
/// Regression: The SeedQR shown at the press with no device check, the way past a capture or remote device that every secret on the page waits for.
/// Owner: app
#[test]
fn show_seedqr_waits_for_the_device_check() {
    for size in [WIDE, SMALL] {
        let mut run = at_the_key(size);
        assert!(shows(&mut run, EN.vault_show_seedqr), "{:?}", run.texts());
        show_seedqr(&mut run);
        assert!(
            run.draws_where(understood),
            "the first reveal asks the device check"
        );
        assert!(!shows(&mut run, EN.vault_hide_seedqr), "nothing before it");
        run.touch_where(understood);
        run.rest();
        assert!(shows(&mut run, EN.vault_hide_seedqr), "{:?}", run.texts());
        show_seedqr(&mut run);
        assert!(shows(&mut run, EN.vault_show_seedqr));
        assert!(!shows(&mut run, EN.vault_hide_seedqr));
    }
}

/// Invariant: The SeedQR on show goes when the page leaves the key record: back on the list and to the record again, it is shut and asks again.
/// Regression: The code held after Back and drawn again when the record was opened, with no device check.
/// Owner: app
#[test]
fn the_seedqr_goes_when_the_record_is_left() {
    let mut run = at_the_key(WIDE);
    show_seedqr(&mut run);
    if run.draws_where(understood) {
        run.touch_where(understood);
        run.rest();
    }
    assert!(shows(&mut run, EN.vault_hide_seedqr), "{:?}", run.texts());
    run.touch_where(contents(|c| matches!(c, Contents::ItemBack)));
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
    assert!(!shows(&mut run, EN.vault_hide_seedqr), "{:?}", run.texts());
    assert!(shows(&mut run, EN.vault_show_seedqr));
}

/// Whether the key's words are drawn in clear: the test vault's seed begins with "bacon".
fn words_shown(run: &mut Run) -> bool {
    run.rest();
    run.texts().iter().any(|t| t.contains("bacon"))
}

/// Invariant: With a key record's words shown, Show SeedQR puts the code on the screen with the words taken off it: the code is the only secret shown, on a wide display and a small one.
/// Regression: The SeedQR came up beside the words, so a camera pointed at the code read the words as well.
/// Owner: app
#[test]
fn show_seedqr_takes_the_shown_words_off_the_screen() {
    for size in [(1280, 800, 96), SMALL] {
        let mut run = at_the_key(size);
        run.scroll_where(contents(|c| {
            matches!(c, Contents::Eye(faraday_vault_contents::Secret::Words))
        }));
        run.touch_where(contents(|c| {
            matches!(c, Contents::Eye(faraday_vault_contents::Secret::Words))
        }));
        run.rest();
        if run.draws_where(understood) {
            run.touch_where(understood);
        }
        assert!(
            words_shown(&mut run),
            "{size:?}: the words show: {:?}",
            run.texts()
        );
        show_seedqr(&mut run);
        if run.draws_where(understood) {
            run.touch_where(understood);
        }
        assert!(
            shows(&mut run, EN.vault_hide_seedqr),
            "{size:?}: {:?}",
            run.texts()
        );
        assert!(
            !words_shown(&mut run),
            "{size:?}: the words are off the screen: {:?}",
            run.texts()
        );
    }
}

/// Invariant: With a key record's SeedQR on show, a press on the eye of its words takes the code off the screen and shows the words, so the words are never beside a code; on a wide display and a small one.
/// Regression: The words showed beside the SeedQR, so a camera pointed at the code read the words as well.
/// Owner: app
#[test]
fn the_words_eye_takes_the_seedqr_off_the_screen() {
    for size in [(1280, 800, 96), SMALL] {
        let mut run = at_the_key(size);
        run.watch_text();
        show_seedqr(&mut run);
        if run.draws_where(understood) {
            run.touch_where(understood);
        }
        assert!(
            shows(&mut run, EN.vault_hide_seedqr),
            "{size:?}: {:?}",
            run.texts()
        );
        run.scroll_where(contents(|c| {
            matches!(c, Contents::Eye(faraday_vault_contents::Secret::Words))
        }));
        run.touch_where(contents(|c| {
            matches!(c, Contents::Eye(faraday_vault_contents::Secret::Words))
        }));
        run.rest();
        if run.draws_where(understood) {
            run.touch_where(understood);
        }
        assert!(
            words_shown(&mut run),
            "{size:?}: the words show: {:?}",
            run.texts()
        );
        run.scroll_where(contents(|c| matches!(c, Contents::SeedQr)));
        assert!(
            shows(&mut run, EN.vault_show_seedqr),
            "{size:?}: the code is off the screen: {:?}",
            run.texts()
        );
        assert!(!shows(&mut run, EN.vault_hide_seedqr), "{size:?}");
    }
}
