//! The Backups page fed from a vault, run whole: a wallet whose plan an open vault keeps shows its
//! places there, and once the vault is locked the wallet is listed still, with the vault to unlock.
//!
//! A test here can take over a second in a debug build: it starts the whole app, locks it and
//! opens a vault, whose key it works out each time.

use faraday_backups_list::Press as B;
use faraday_strings::EN;

use super::coins_moved::{on_testnet, the_card_from_the_vault, through};
use super::files_delete::menus;
use super::lock_truth::{after_the_lock, press_lock};
use super::stick_visit_routes::open_files;
use super::{Run, back_up_continue, files_press, go_to, has, with_a_vault_given};
use crate::{AppPress, Press};

/// A press of the Backups page that `is`.
fn backups(is: impl Fn(&B) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::BackupsList(b)
            ))) if is(b)
        )
    }
}

fn a_place(p: &Press) -> bool {
    backups(|b| matches!(b, B::Place(..)))(p)
}

fn page(page: faraday_wallets_area::Page) -> (&'static str, u32) {
    let a = faraday_device::anchor(faraday_device::Page::Wallets(page));
    (a.scope, a.n)
}

fn to_backups(run: &mut Run) {
    let home = Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::Home,
    )));
    if has(run, &home) {
        run.touch(&home);
        run.rest();
    }
    go_to(
        run,
        faraday_device::Page::Wallets(faraday_wallets_area::Page::Backups),
        faraday_home::Place::Backups,
    );
    run.rest();
    run.watch_text();
}

/// The Spending wallet loaded from the vault that keeps its plan, on its card.
fn from_the_vault() -> Run {
    let mut run = on_testnet(
        with_a_vault_given(
            faraday_testkit::files_plan_vault().unwrap_or_default(),
            (480, 640, 286),
            None,
        ),
        Some([7; 32]),
    );
    the_card_from_the_vault(&mut run);
    run
}

/// The next process after a Lock, the Lock sheet's own Lock pressed where it asks.
fn locked(run: &mut Run) -> Run {
    press_lock(run);
    let lock = Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    )));
    if has(run, &lock) {
        run.touch(&lock);
    }
    after_the_lock(run)
}

/// Invariant: A wallet whose plan an open vault keeps shows the plan's places on Backups, and a place's press opens the wallet's card, where its chart stands; after a lock the wallet is still listed, its vault's Unlock opens that vault, and Backups comes back with the places.
/// Regression: Nothing fed the page: every loaded wallet read as without a backup plan, and a wallet known only from a vault was not listed after a lock.
/// Owner: app
#[test]
fn a_wallet_kept_in_a_vault_shows_its_places_and_is_listed_after_a_lock() {
    let mut run = from_the_vault();
    to_backups(&mut run);
    assert!(run.draws_where(a_place), "its places: {:?}", run.texts());
    run.touch_where(a_place);
    run.rest();
    assert_eq!(run.page(), page(faraday_wallets_area::Page::Wallets));

    let mut next = locked(&mut run);
    to_backups(&mut next);
    let unlock = backups(|b| matches!(b, B::Unlock(Some(_), _)));
    assert!(
        next.draws_where(&unlock) && !next.draws_where(a_place),
        "listed from its locked vault: {:?}",
        next.texts()
    );
    let texts = next.texts();
    assert!(
        !texts.iter().any(|t| t == EN.backups_no_wallet),
        "{texts:?}"
    );
    next.touch_where(&unlock);
    next.typed("test vault");
    next.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    next.rest();
    assert_eq!(next.page(), page(faraday_wallets_area::Page::Backups));
    // Known from the open vault and not loaded: its places are said, with no press of their own,
    // and no Unlock anywhere on the page.
    let (texts, unlocks) = through(&mut next, &unlock);
    assert!(
        texts.iter().any(|t| t == "Stick of files") && !unlocks,
        "its places: {texts:?}"
    );
}

/// Invariant: On Backups, Open the wallet opens the wallet's card, Back up opens its backup, and once its checklist is made and left the same button says Continue and comes back to that checklist; after a lock, with the vault's file no longer in Files, Unlock opens the vault list.
/// Regression: The page's buttons were drawn dimmed and pressed nothing.
/// Owner: app
#[test]
fn each_button_of_backups_opens_what_it_names() {
    let mut run = from_the_vault();
    to_backups(&mut run);
    run.touch_where(backups(|b| matches!(b, B::Open(_))));
    run.rest();
    assert_eq!(run.page(), page(faraday_wallets_area::Page::Wallets));

    let back_up = || backups(|b| matches!(b, B::BackUp(_)));
    let says = |run: &mut Run, words: &str| through(run, &|_| false).0.iter().any(|t| t == words);
    to_backups(&mut run);
    assert!(says(&mut run, EN.backups_back_up));
    assert!(!says(&mut run, EN.backup_flow_continue));
    run.touch_where(back_up());
    run.rest();
    assert_eq!(run.page(), page(faraday_wallets_area::Page::Backup));
    // The board of the kept plan: Make the checklist.
    let forward = back_up_continue();
    run.scroll_to(&forward);
    run.touch(&forward);
    run.rest();
    let checklist = run.page_lines();
    to_backups(&mut run);
    assert!(says(&mut run, EN.backup_flow_continue));
    run.touch_where(back_up());
    run.rest();
    assert_eq!(run.page(), page(faraday_wallets_area::Page::Backup));
    assert_eq!(run.page_lines(), checklist, "as it was left");

    let mut next = locked(&mut run);
    open_files(&mut next);
    let menu = menus(&next).first().expect("the vault's file").clone();
    next.touch(&menu);
    next.rest();
    next.touch_where(files_press(|f| {
        matches!(f, faraday_files_area::FilesPress::Remove(_))
    }));
    next.rest();
    let hold =
        |p: &Press| files_press(|f| matches!(f, faraday_files_area::FilesPress::DeleteHold))(p);
    let held = next.runtime.hits().iter().find(|h| hold(&h.press));
    if let Some(hold) = held.map(|h| h.press.clone()) {
        next.hold(&hold);
        next.rest();
    }
    assert!(menus(&next).is_empty(), "the file is gone from Files");
    to_backups(&mut next);
    next.touch_where(backups(|b| matches!(b, B::Unlock(None, _))));
    next.rest();
    assert_eq!(next.page(), ("vaults.Vaults", 0));
}
