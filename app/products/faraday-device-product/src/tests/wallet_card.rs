//! A wallet's card on the Wallets page: its name renamed by typing, and its What you can do, each
//! row pressed as drawn.

use faraday_port::event::{Input, Key};

use super::{Run, open_wallets, vanity_press, vanity_searched};
use crate::{AppPress, Press};

fn card(p: impl Fn(&faraday_wallets::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |press| {
        matches!(
            press,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Wallets(c)
            ))) if p(c)
        )
    }
}

fn act(which: faraday_wallets::Act) -> impl Fn(&Press) -> bool {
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

/// The wallet's name as the card draws it: the line drawn where Rename was pressed.
fn renamed_to(run: &mut Run, name: &str) -> bool {
    run.watch_text();
    run.texts().iter().any(|t| t == name)
}

/// Invariant: Rename on a wallet's card takes the keyboard: Enter keeps the name typed and the card shows it.
/// Regression: Rename was drawn dimmed, so a wallet could not be renamed on the device.
/// Owner: app
#[test]
fn rename_on_the_card_keeps_the_name_typed() {
    let mut run = card_open();
    let rename = card(|c| matches!(c, faraday_wallets::Press::Rename(_)));
    run.touch_where(&rename);
    run.rest();
    for _ in 0..40 {
        run.input(Input::Key(Key::Backspace));
    }
    run.typed("Pocket money");
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(renamed_to(&mut run, "Pocket money"), "Enter keeps the name");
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

/// Invariant: Spend from this wallet, on the card of a wallet whose key is loaded, opens Spend.
/// Regression: the card of a wallet that can spend offered no way to spend from it.
/// Owner: app
#[test]
fn spend_from_this_wallet_on_the_card_opens_spend() {
    let mut run = card_open();
    assert!(!run.draws_where(act(faraday_wallets::Act::AddKey)));
    run.touch_where(act(faraday_wallets::Act::Spend));
    run.rest();
    assert_eq!(run.page().0, "device.Signing");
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

/// Invariant: Name its holder on a key of the wallet's chart opens the chart's sheet over the card, and its Cancel and Save each put it away.
/// Regression: Name its holder was drawn dimmed, so no holder could be named, or the sheet had no way out.
/// Owner: app
#[test]
fn name_its_holder_opens_the_charts_sheet_and_its_buttons_put_it_away() {
    let mut run = card_open();
    let sheets = run.sheets();
    let holder = card(|c| {
        matches!(
            c,
            faraday_wallets::Press::Chart {
                field: faraday_wallets::Field::Holder(_),
                ..
            }
        )
    });
    let save = card(|c| matches!(c, faraday_wallets::Press::ChartSave));
    let cancel = card(|c| matches!(c, faraday_wallets::Press::ChartCancel));
    for saves in [false, true] {
        run.touch_where(&holder);
        run.rest();
        assert_eq!(run.sheets(), sheets + 1, "the chart's sheet is up");
        if saves {
            run.touch_where(&save);
        } else {
            run.touch_where(&cancel);
        }
        run.rest();
        assert_eq!(run.sheets(), sheets, "its buttons put it away");
    }
}
