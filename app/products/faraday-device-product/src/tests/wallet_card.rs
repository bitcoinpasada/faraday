//! A wallet's card on the Wallets page: its name renamed by typing.

use faraday_port::event::{Input, Key};
use faraday_strings::EN;

use super::{Run, open_wallets, vanity_press, vanity_searched};
use crate::{AppPress, Press};

pub(super) fn card(p: impl Fn(&faraday_wallets::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |press| {
        matches!(
            press,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Wallets(c)
            ))) if p(c)
        )
    }
}

pub(super) fn act(which: faraday_wallets::Act) -> impl Fn(&Press) -> bool {
    card(move |c| matches!(c, faraday_wallets::Press::Act { act, .. } if *act == which))
}

/// A single-key wallet in the session, its key loaded, its card open on the Wallets page.
fn card_open() -> Run {
    let mut run = vanity_searched('q');
    run.touch(&vanity_press(faraday_vanity::Press::Use));
    run.rest();
    open_wallets(&mut run);
    run.touch_where(card(|c| matches!(c, faraday_wallets::Press::Open(_))));
    run.rest();
    run
}

/// Whether `name` is drawn.
fn drawn(run: &mut Run, name: &str) -> bool {
    run.watch_text();
    run.texts().iter().any(|t| t == name)
}

/// Rename pressed on the card, its name taken back to nothing and `name` typed.
fn rename_typing(run: &mut Run, name: &str) {
    run.touch_where(card(|c| matches!(c, faraday_wallets::Press::Rename(_))));
    run.rest();
    for _ in 0..40 {
        run.input(Input::Key(Key::Backspace));
    }
    for c in name.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
}

/// Invariant: Rename on a wallet's card takes the keyboard: Enter closes the field (Rename is drawn again) and the name typed is the wallet's, on its card and on the Wallets list; Escape leaves the typed line, a second Escape (which is Back on the device) leaves the card and the name stays as it was.
/// Regression: Rename was drawn dimmed, so a wallet could not be renamed on the device; or Enter left the field open, the typed name drawn in it and kept nowhere.
/// Owner: app
#[test]
fn rename_on_the_card_keeps_the_name_typed() {
    let mut run = card_open();
    assert!(drawn(&mut run, EN.compact_rename));
    let before = run.texts();
    rename_typing(&mut run, "Pocket money");
    assert!(!drawn(&mut run, EN.compact_rename), "the field is open");
    // The first Escape leaves the name's line, the card stays; the next leaves the card.
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert!(
        !drawn(&mut run, EN.compact_rename),
        "Escape in the line leaves the field open"
    );
    run.input(Input::Key(Key::Escape));
    run.rest();
    assert!(
        !drawn(&mut run, "Pocket money"),
        "Escape keeps nothing: {:?} {:?}",
        run.page(),
        run.texts()
    );
    run.touch_where(card(|c| matches!(c, faraday_wallets::Press::Open(_))));
    run.rest();
    assert!(drawn(&mut run, EN.compact_rename), "the field is closed");
    assert!(!drawn(&mut run, "Pocket money"), "Escape kept nothing");
    let after = run.texts();
    assert!(
        before.iter().all(|t| after.contains(t)),
        "the old name stays"
    );
    rename_typing(&mut run, "Pocket money");
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(drawn(&mut run, EN.compact_rename), "Enter closes the field");
    assert!(drawn(&mut run, "Pocket money"), "the card shows the name");
    // The Wallets list, with the card left, names the wallet so too.
    open_wallets(&mut run);
    run.rest();
    assert!(
        drawn(&mut run, "Pocket money"),
        "the session keeps the name"
    );
}
