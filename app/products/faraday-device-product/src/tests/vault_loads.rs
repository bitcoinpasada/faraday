//! What an open vault says it could not read and what it loads, by drawn presses: an unreadable
//! item's reason, a vault of one wallet loading at its unlock, and the ways out of a record's
//! page to the wallet or key it loaded.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

#![cfg(test)]

use faraday_strings::EN;

use super::coins_moved::{on_testnet, wallets};
use super::secure_boot_keys::to_vaults;
use super::vault_rekey::{contents_page, unlock};
use super::{Contents, Run, contents, go_to, has, open_the_vault, with_a_vault_given};
use crate::{AppPress, Page, Press};

/// `file` opened from the vault list by drawn presses, with the passphrase `pass`, on Testnet
/// where `testnet`.
fn unlocked(file: Vec<u8>, pass: &str, testnet: bool) -> Run {
    let mut run = with_a_vault_given(file, (1400, 1600, 96), Some([7; 32]));
    if testnet {
        run = on_testnet(run, Some([9; 32]));
    }
    to_vaults(&mut run);
    open_the_vault(&mut run);
    run.typed(pass);
    run.touch_where(unlock());
    run.rest();
    run.watch_text();
    run
}

/// Invariant: an item the vault could not read shows its title, the field at fault and why, a wallet's with the reason its policy is refused.
/// Regression: the row showed the title over an empty line, so nothing said which field was wrong (main 95d5cec38).
/// Owner: app
#[test]
fn an_item_the_vault_could_not_read_says_why() {
    let key = "[b3118e52/48h/0h/0h/2h]xpub6Du5Jn6eYZE96ccmAc1ZTFPzdnzrvqfG4mpamDun2qZYKywoiQJMCbS3kWWMr6U3XW6s125RLsaPABWgv2yA749ieaMe67FxkTjMsbcxCch";
    let other = "[793cc70b/48h/0h/0h/2h]xpub6ErVmcYYHmavsMgxEcTZyzN5sqth1ZyRpFNJC26ij1wYGC2SBKYrgt9yariSbn7HLRoZUvhUhmPfsRTPrdhhGFscpPZzmch6UTdmRP1aZUj";
    let policy = format!("wsh(sortedmulti(2,@0/**,@1/**,@2/**))\n{other}\n{key}\n{key}");
    let file = faraday_testkit::wallet_text_vault("abc", "Holiday", &policy).unwrap_or_default();
    let mut run = unlocked(file, "abc", false);
    assert_eq!(run.page(), contents_page());
    let page = run.page_lines().join(" ");
    let why = faraday_strings::bip::policy_error(&faraday_bip::policy::Error::RepeatedKey);
    for said in ["Holiday", "policy · ", EN.vault_fault_wallet, why.as_str()] {
        assert!(page.contains(said), "{said}: {page}");
    }
}

/// Invariant: a vault of one wallet set to load at unlock, and nothing else, loads it and its seeds at the unlock with nothing asked, and the person stays in the vault (F280).
/// Regression: such a vault showed the Load sheet, with one thing to press (main 46ea72627).
/// Owner: app
#[test]
fn a_vault_of_one_wallet_loads_at_its_unlock_with_nothing_asked() {
    let mut run = unlocked(
        faraday_testkit::savings_vault().unwrap_or_default(),
        "test vault",
        true,
    );
    run.rest();
    assert!(!run.draws_where(contents(|c| matches!(c, Contents::LoadTicked))));
    assert_eq!(run.page(), contents_page());
    go_to(
        &mut run,
        faraday_device::Page::Wallets(faraday_wallets_area::Page::WalletsStart),
        faraday_home::Place::Wallets,
    );
    run.rest();
    assert!(run.draws_where(wallets(|w| matches!(w, faraday_wallets::Press::Open(_)))));
}

/// The open vault's page, and the first record of `kind` on it opened.
fn at_the_first(run: &mut Run, kind: usize) {
    let home = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
    if has(run, &home) {
        run.touch(&home);
        run.rest();
    }
    to_vaults(run);
    run.rest();
    open_the_vault(run);
    run.rest();
    if run.draws_where(contents(|c| matches!(c, Contents::ItemBack))) {
        run.touch_where(contents(|c| matches!(c, Contents::ItemBack)));
    }
    run.touch_where(contents(
        move |c| matches!(c, Contents::Kind(k) if *k == kind),
    ));
    run.rest();
    run.touch_where(contents(|c| matches!(c, Contents::Item(_))));
    run.rest();
}

/// Invariant: a vault record's page leads out to what it loaded: a wallet to its page in Wallets, a key to Explore, the backup of its wallet and Convert a seed.
/// Regression: Open in Wallets, Open the key, Back it up and Convert were pressed and nothing opened.
/// Owner: app
#[test]
fn a_records_page_leads_to_what_it_loaded() {
    use faraday_wallets_area::{Page as Wallets, anchor};
    let mut run = unlocked(
        faraday_testkit::savings_vault().unwrap_or_default(),
        "test vault",
        true,
    );
    run.rest();
    type Way = (usize, fn(&Contents) -> bool, faraday_port::values::Anchor);
    let ways: [Way; 4] = [
        (
            1,
            |c| matches!(c, Contents::OpenWallet),
            anchor(Wallets::Wallets),
        ),
        (
            0,
            |c| matches!(c, Contents::OpenKey),
            anchor(Wallets::Explore),
        ),
        (
            0,
            |c| matches!(c, Contents::BackUp),
            anchor(Wallets::Backup),
        ),
        (
            0,
            |c| matches!(c, Contents::Convert),
            faraday_keys_area::anchor(faraday_keys_area::Page::Convert),
        ),
    ];
    for (n, (kind, way, to)) in ways.into_iter().enumerate() {
        at_the_first(&mut run, kind);
        run.touch_where(contents(way));
        run.rest();
        assert_eq!(run.page(), (to.scope, to.n), "way out {n}");
    }
}
