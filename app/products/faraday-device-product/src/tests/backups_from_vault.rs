//! The Backups page fed from a vault, run whole: a wallet whose plan an open vault keeps shows its
//! places there, and once the vault is locked the wallet is listed still, with the vault to unlock.
//!
//! The test here can take over a second in a debug build: it starts the whole app, locks it and
//! opens a vault twice, whose key it works out each time.

use faraday_backups_list::Press as B;
use faraday_strings::EN;

use super::coins_moved::{on_testnet, the_card_from_the_vault};
use super::lock_truth::{after_the_lock, press_lock};
use super::{Run, go_to, has, with_a_vault_given};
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

/// Invariant: A wallet whose plan an open vault keeps shows the plan's places on Backups, and a place's press opens the wallet's card, where its chart stands; after a lock the wallet is still listed, its vault's Unlock opens that vault, and Backups comes back with the places.
/// Regression: Nothing fed the page: every loaded wallet read as without a backup plan, and a wallet known only from a vault was not listed after a lock.
/// Owner: app
#[test]
fn a_wallet_kept_in_a_vault_shows_its_places_and_is_listed_after_a_lock() {
    let mut run = on_testnet(
        with_a_vault_given(
            faraday_testkit::files_plan_vault().unwrap_or_default(),
            (480, 640, 286),
            None,
        ),
        Some([7; 32]),
    );
    the_card_from_the_vault(&mut run);
    to_backups(&mut run);
    assert!(run.draws_where(a_place), "its places: {:?}", run.texts());
    run.touch_where(a_place);
    run.rest();
    assert_eq!(run.page(), page(faraday_wallets_area::Page::Wallets));

    press_lock(&mut run);
    let lock = Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    )));
    if has(&run, &lock) {
        run.touch(&lock);
    }
    let mut next = after_the_lock(&run);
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
    // Known from the open vault and not loaded: its places are said, with no press of their own.
    let texts = next.texts();
    assert!(
        texts.iter().any(|t| t == "Stick of files") && !next.draws_where(&unlock),
        "its places: {texts:?}"
    );
}
