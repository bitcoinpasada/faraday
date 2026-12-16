//! An open vault's head on the small panel, by drawn presses: Rename, Change passphrase, Memory
//! and the ⋮ each stand as wide as their label, wrapping where the next does not fit, so each is
//! drawn and touched where it stands with the vault's contents still in view. On a wide window
//! Change passphrase's dialog stands above the on-screen keyboard, its Save within reach.

#![cfg(test)]

use faraday_pass_field::{Press as PassPress, Which};
use faraday_port::event::{Input, Key, KeyBy};
use faraday_vault_contents::Press as Contents;

use super::lock_truth::after_the_lock;
use super::vault_rekey::{opened, opened_at, unlock_page};
use super::{Run, contents, has};
use crate::{AppPress, Press};

/// Invariant: On the small panel an open vault's head draws Rename, Change passphrase, Memory and the ⋮ with no scroll, every kind the vault lists under them, and each opens what it names when touched.
/// Regression: The head's four actions share one row in fixed parts too narrow for "Change passphrase", or stack one to a row and push the vault's items below the fold (main's `wrap_buttons`).
/// Owner: app
#[test]
fn the_heads_actions_stand_together_on_the_small_panel() {
    let mut run = opened(Some([7; 32]));
    run.rest();
    for (name, is) in [
        ("Rename", Contents::Rename),
        ("Change passphrase", Contents::ChangePassphrase),
        ("Memory", Contents::MemoryAsk),
        ("⋮", Contents::More),
    ] {
        let want = is.clone();
        assert!(
            run.draws_where(contents(move |c| *c == want)),
            "{name} is drawn without a scroll"
        );
    }
    // The test vault lists three kinds (its keys, wallets and entries): each row stands too.
    let kinds = run
        .runtime
        .hits()
        .iter()
        .filter(|h| contents(|c| matches!(c, Contents::Kind(_)))(&h.press))
        .count();
    assert_eq!(
        kinds,
        3,
        "every kind stands under the head: {:?}",
        run.texts()
    );
    run.touch_where(contents(|c| matches!(c, Contents::MemoryAsk)));
    run.rest();
    assert!(run.rekey_up(), "Memory opens its dialog");
    run.touch_where(contents(|c| matches!(c, Contents::RekeyCancel)));
    run.rest();
    assert!(!run.rekey_up());
    run.touch_where(contents(|c| matches!(c, Contents::More)));
    run.rest();
    assert!(
        run.draws_where(contents(|c| matches!(c, Contents::KeyAsk))),
        "the ⋮ opens its menu"
    );
}

/// Invariant: An open vault's head says how often the vault was sealed, and its Lock is the app's Lock: after its sheet, where it asks, the next start holds the vault in its files with nothing open.
/// Regression: The head had no Lock and no seal count, so a person in the vault went back to its card to lock it and could not tell which copy was open.
/// Owner: app
#[test]
fn the_head_says_the_seals_and_locks() {
    let mut run = opened(Some([7; 32]));
    run.rest();
    let sealed = faraday_strings::EN.vault_seals;
    let lead = &sealed[..sealed.find("{}").unwrap_or(sealed.len())];
    assert!(run.shows_text(lead), "{:?}", run.texts());
    run.touch_where(contents(|c| matches!(c, Contents::Lock)));
    run.rest();
    let sure = Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    )));
    if has(&run, &sure) {
        run.touch(&sure);
        run.rest();
    }
    let mut next = after_the_lock(&run);
    next.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    super::open_the_vault(&mut next);
    assert_eq!(next.page(), unlock_page(), "the vault is locked again");
}

/// The on-screen keyboard's key for `c`, where it is drawn over Change passphrase's dialog.
fn screen_key(run: &Run, c: char) -> Option<Press> {
    run.runtime.hits().iter().find_map(|h| match &h.press {
        Press::Vaults(faraday_vaults::Press::Contents(Contents::RekeyKey(t)))
            if t.by == KeyBy::Screen && t.key == Key::Char(c) =>
        {
            Some(h.press.clone())
        }
        _ => None,
    })
}

/// Types `text` into Change passphrase's box `which` on the on-screen keyboard's keys, the
/// dialog's body scrolled to it by the wheel turned over the dialog, as a person brings a box the
/// room above the keys does not hold into view.
fn keyed(run: &mut Run, which: Which, text: &str) {
    let is = move |c: &Contents| *c == Contents::RekeyPass(PassPress::Box(which));
    for _ in 0..20 {
        if run.draws_where(contents(is)) {
            break;
        }
        let Some(at) = run.runtime.hits().iter().find_map(|h| match &h.press {
            Press::Vaults(faraday_vaults::Press::Contents(Contents::RekeyPass(_))) => {
                Some(faraday_port::values::Point {
                    x: h.rect.x + h.rect.w / 2,
                    y: h.rect.y + h.rect.h / 2,
                })
            }
            _ => None,
        }) else {
            break;
        };
        run.input(Input::Wheel { at, dx: 0, dy: 40 });
        run.rest();
    }
    run.touch_where(contents(is));
    run.rest();
    for c in text.chars() {
        let key = screen_key(run, c).expect("the keyboard stands over the dialog");
        run.touch(&key);
        run.rest();
    }
}

/// Invariant: On a wide window with the bar's keyboard up, Change passphrase's dialog stands above the on-screen keyboard: the button over the dialog brings the keys up, the new passphrase typed on them into each box (the dialog's body scrolled where its room above the keys does not hold both) and Save touched seal the vault and close it.
/// Regression: On the wide layout the bar's keyboard button stood under the dialog's scrim, so a window with no physical keyboard could not bring the keys up to type a new passphrase, and a dialog under the docked keys had Save beneath them (`main`'s `wide_keyboard_button`).
/// Owner: app
#[test]
fn change_passphrase_stands_above_the_wide_keyboard() {
    let mut run = opened_at((1024, 600, 170), Some([7; 32]));
    run.touch_where(contents(|c| matches!(c, Contents::ChangePassphrase)));
    run.rest();
    run.touch_where(contents(|c| {
        *c == Contents::RekeyPass(PassPress::Box(Which::First))
    }));
    run.rest();
    // The bar is under the dialog's scrim: its keyboard button stands again over the dialog.
    run.touch(&Press::App(AppPress::Keyboard));
    for _ in 0..10 {
        run.rest();
    }
    keyed(&mut run, Which::First, "newpass");
    keyed(&mut run, Which::Again, "newpass");
    assert!(screen_key(&run, 'a').is_some(), "the keyboard is still up");
    run.touch_where(contents(|c| matches!(c, Contents::RekeySave)));
    run.rest();
    assert_eq!(
        run.page(),
        unlock_page(),
        "Save sealed the vault and closed it: {:?}",
        run.texts()
    );
}
