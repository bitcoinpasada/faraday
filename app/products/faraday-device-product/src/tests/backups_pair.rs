//! The Backups page declares its panes like every menu page (F350 point 2): the session pane at
//! the left and its list in the menu pane, a wallet's detail replacing the list there and Back
//! or Escape returning it; on one column the detail stands alone. Driven by drawn presses and keys.

#![cfg(test)]

use faraday_backups_list::Press as B;
use faraday_port::event::{Input, Key};
use faraday_present::SessionPress;

use super::{ORDINARY, Run, vanity_finds_on_passphrase, vanity_press, with_typed_at};
use crate::{AppPress, Page, Press};

/// A window with the sidebar and room for the pair, and the phone's bar.
const WIDE: (u16, u16, u16) = (1366, 768, 96);
const BAR: (u16, u16, u16) = (400, 800, 160);

fn backups(p: B) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::BackupsList(p),
    )))
}

fn on_the_backups_page(run: &Run) -> bool {
    let there = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::Backups,
    ));
    run.page() == (there.scope, there.n)
}

fn is_choose(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::BackupsList(B::Choose(_))
        )))
    )
}

fn is_pane_row(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::BackupsList(B::Session(_))
        )))
    )
}

fn is_pane_wallet(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::BackupsList(B::Session(SessionPress::Wallet(_)))
        )))
    )
}

/// A wallet whose key is held for its backup, and the Backups page opened by the pane's row for
/// it on Home.
fn at_the_backups_page(size: (u16, u16, u16)) -> Run {
    let mut run = with_typed_at(size, ORDINARY);
    run.watch_text();
    vanity_finds_on_passphrase(&mut run, 0);
    run.touch(&vanity_press(faraday_vanity::Press::Use));
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.rest();
    let row = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Home(
                faraday_home::Press::Session(SessionPress::Backups)
            )))
        )
    };
    if run.draws_where(row) {
        run.touch_where(row);
    } else {
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Backups),
        ))));
    }
    run.rest();
    assert!(
        on_the_backups_page(&run),
        "the Backups page opened: {:?} {:?}",
        run.page(),
        run.texts()
    );
    run
}

fn escape(run: &mut Run) {
    run.input(Input::Key(Key::Escape));
    run.rest();
}

/// Invariant: Beside the session pane the Backups page lists its wallets in the menu pane and a wallet chosen replaces the list there with its detail, which Back's button in the detail and Escape return; the pane at the left stays drawn throughout and a second Escape leaves the page.
/// Regression: The page placed its own list and detail with the pane-pair helper, so it declared no panes and drew no session pane at its left.
/// Owner: app
#[test]
fn beside_the_session_pane_a_chosen_wallets_detail_replaces_the_list_and_back_returns_it() {
    let mut run = at_the_backups_page(WIDE);
    assert!(run.draws_where(is_choose), "the list's rows are drawn");
    assert!(
        run.draws_where(is_pane_row),
        "the session pane stands at the left"
    );
    assert!(
        !run.draws_where(|p| *p == backups(B::Close)),
        "the list has no way back to a list"
    );
    run.touch_where(is_choose);
    run.rest();
    assert!(
        !run.draws_where(is_choose),
        "the detail stands where the list stood"
    );
    assert!(
        run.draws_where(|p| *p == backups(B::Close)),
        "its Back is drawn"
    );
    assert!(run.draws_where(is_pane_row), "the pane stays");
    run.touch(&backups(B::Close));
    run.rest();
    assert!(run.draws_where(is_choose), "Back returns the list");
    // Escape is Back too: the detail first, then the page.
    run.touch_where(is_choose);
    run.rest();
    escape(&mut run);
    assert!(on_the_backups_page(&run), "Escape put the detail away only");
    assert!(run.draws_where(is_choose), "the list is back");
    escape(&mut run);
    assert!(
        !on_the_backups_page(&run),
        "the next Escape leaves the page"
    );
}

/// Invariant: A wallet's row in the session pane beside the Backups page opens that wallet's page.
/// Regression: The pane's rows beside Backups were drawn with no press that went anywhere.
/// Owner: app
#[test]
fn a_wallets_row_in_the_pane_beside_the_backups_opens_the_wallet() {
    let mut run = at_the_backups_page(WIDE);
    assert!(run.draws_where(is_pane_wallet), "the pane lists the wallet");
    run.touch_where(is_pane_wallet);
    run.rest();
    assert!(
        !on_the_backups_page(&run),
        "the wallet's row left the Backups page for the wallet's"
    );
}

/// Invariant: On one column (the phone's bar) the Backups page shows the wallet's detail alone: no list of wallets, no session pane and no Back inside the page, which is left by the bar's own.
/// Regression: The one-column Backups page took on the pair's list or its in-page Back.
/// Owner: app
#[test]
fn on_one_column_backups_shows_the_detail_alone() {
    let run = at_the_backups_page(BAR);
    assert!(
        !run.draws_where(is_choose),
        "one wallet: nothing to turn to"
    );
    assert!(
        !run.draws_where(is_pane_row),
        "no session pane on one column"
    );
    assert!(!run.draws_where(|p| *p == backups(B::Close)));
}

/// Invariant: Beside the session pane the bar's Back chevron over a wallet's detail is the detail's own Back, named after the list ("Back to Backups"): it returns the list and the page stays; with the list standing it goes where it did, to Wallets.
/// Regression: The chevron was the app's Back and left the page with the detail open, while the detail's own Back button, Escape and the Back gesture returned the list.
/// Owner: app
#[test]
fn the_bars_back_chevron_returns_a_wallets_detail_to_the_list() {
    let mut run = at_the_backups_page(WIDE);
    let in_bar = |run: &Run| {
        run.runtime
            .hits()
            .iter()
            .find(|h| h.press == backups(B::Close) && h.rect.y < 64)
            .map(|h| faraday_port::values::Point {
                x: h.rect.x + h.rect.w / 2,
                y: h.rect.y + h.rect.h / 2,
            })
    };
    assert!(in_bar(&run).is_none(), "the list has no detail to close");
    run.touch_where(is_choose);
    run.rest();
    let at = in_bar(&run).expect("the chevron closes the detail");
    run.fixtures
        .input(&[faraday_fixture_adapters::Scripted::Touch(at)]);
    run.settle();
    assert!(on_the_backups_page(&run), "the page stays");
    assert!(run.draws_where(is_choose), "the list is back");
    assert!(
        in_bar(&run).is_none(),
        "and the chevron goes to Wallets again"
    );
}
