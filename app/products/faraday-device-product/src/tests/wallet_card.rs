//! A wallet's card on the Wallets page: its name renamed by typing, and its What you can do, each
//! row pressed as drawn.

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

/// Invariant: What you can do on a wallet's card draws Remove from session, and its press takes the wallet out of the session at once: its card and its row on Wallets are gone.
/// Regression: the card had no way to remove a wallet, or the press left the wallet in the session.
/// Owner: app
#[test]
fn remove_from_session_on_the_card_takes_the_wallet_away() {
    let mut run = card_open();
    run.touch_where(act(faraday_wallets::Act::Remove));
    run.rest();
    assert!(!run.draws_where(act(faraday_wallets::Act::Remove)));
    assert!(!run.draws_where(card(|c| matches!(c, faraday_wallets::Press::Open(_)))));
}

/// Invariant: Spend from this wallet, on the card of a wallet whose key is loaded, opens Spend from a backup on the wallet.
/// Regression: the card of a wallet that can spend offered no way to spend from it.
/// Owner: app
#[test]
fn spend_from_this_wallet_on_the_card_opens_the_spend_tab() {
    let mut run = card_open();
    assert!(!run.draws_where(act(faraday_wallets::Act::AddKey)));
    run.touch_where(act(faraday_wallets::Act::Spend));
    run.rest();
    let tab = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::SpendBackup,
    ));
    assert_eq!(run.page(), (tab.scope, tab.n));
}

/// Invariant: Back up on a wallet's card opens Back up, and Show wallet QR opens the QR sheet over the card.
/// Regression: a row of What you can do that opened nothing, as when the composite dropped what the card asked.
/// Owner: app
#[test]
fn back_up_and_show_wallet_qr_on_the_card_open_their_pages() {
    let mut run = card_open();
    let sheets = run.sheets();
    run.touch_where(act(faraday_wallets::Act::ShowWallet));
    run.rest();
    assert_eq!(run.sheets(), sheets + 1, "the QR sheet is up");
    run.input(Input::Key(Key::Escape));
    run.rest();
    run.touch_where(act(faraday_wallets::Act::BackUp));
    run.rest();
    assert_eq!(run.page().0, "backup.Backup");
}

fn holder() -> impl Fn(&Press) -> bool {
    card(|c| {
        matches!(
            c,
            faraday_wallets::Press::Chart {
                field: faraday_wallets::Field::Holder(_),
                ..
            }
        )
    })
}

/// Invariant: On the card of a wallet whose one key is held here, the chart has no Name its holder and no Open a vault to keep this.
/// Regression: Name its holder was offered on a key held here, whose holder is the person.
/// Owner: app
#[test]
fn a_key_held_here_has_no_name_its_holder() {
    let mut run = card_open();
    assert!(!run.draws_where(holder()));
    assert!(!drawn(&mut run, EN.glance_sheet_name_holder));
    assert!(!drawn(&mut run, EN.glance_sheet_open_vault_to_keep));
}
