//! Files' Load the wallet on a Coldcard export, run whole by drawn presses: an export of a
//! single-sig and a silent payments account asks which loads on the account sheet over Restore
//! (`docs/INTEROP.md` §5), and an export of one account loads with no sheet.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press.

use faraday_files_area::{FilesPress, Offer};
use faraday_port::event::Key;
use faraday_present::FlowPress;
use faraday_present::account::Account;
use faraday_strings::EN;

use super::inbox_loader::{card_is_silent, drawn, export, wallets_listed};
use super::restore_load_wallet::{answer_the_vault_question, on_files_with, restore, restore_page};
use super::{AppPress, Press, Run, files_press, has, key};

const SMALL: (u16, u16, u16) = (480, 640, 286);

/// Files' Load the wallet pressed on the file's own menu, on a device with `text` in its Inbox as
/// a Coldcard export.
fn load_the_wallet(text: &str) -> Run {
    let mut run = pressed(text);
    for _ in 0..5 {
        run.rest();
    }
    run.watch_text();
    run.rest();
    run
}

/// [`load_the_wallet`] with the file's bytes not yet answered: the frames after are the test's.
fn pressed(text: &str) -> Run {
    let mut run = on_files_with(SMALL, "coldcard.json", text);
    run.touch_where(files_press(|f| matches!(f, FilesPress::Menu(_))));
    run.touch_where(files_press(|f| {
        matches!(f, FilesPress::Offer(Offer::LoadWallet(_)))
    }));
    run.watch_text();
    run
}

fn choice(account: Account) -> Press {
    restore(faraday_restore::Press::Which(account))
}

/// Restore stands on the description's one open slot: the single-sig account was read.
fn on_the_single_sig_slot(run: &mut Run) -> bool {
    let not_here = restore(faraday_restore::Press::NotHere);
    run.scroll_to(&not_here);
    has(run, &not_here)
}

/// Invariant: Files' Load the wallet on a Coldcard export of a single-sig and a silent payments account asks which loads before anything is read, and loads the account chosen: the single-sig one as Restore's description with its slot open, the silent payments one as a wallet in the session with its page open; Cancel and Escape load neither
/// Regression: Load the wallet read the export's single-sig account through the one reader and never asked, so a person who brought a Coldcard export with a silent payments account beside it could never load that account here
/// Owner: app
#[test]
fn load_the_wallet_on_a_coldcard_export_of_two_accounts_asks_which_loads() {
    let both = export(true);
    let single_name = faraday_strings::fill(EN.wallet_account_single, &["BIP-84"]);

    // Each choice.
    for account in [Account::SingleSig, Account::Silent] {
        let mut run = load_the_wallet(&both);
        assert_eq!(run.page(), restore_page(), "Restore is open");
        assert!(drawn(&run, EN.wallet_account_head), "{:?}", run.texts());
        assert!(drawn(&run, &single_name) && drawn(&run, EN.wallet_account_silent));
        assert!(
            !on_the_single_sig_slot(&mut run),
            "nothing is read before the choice"
        );
        run.touch(&choice(account));
        run.rest();
        run.rest();
        assert!(!drawn(&run, EN.wallet_account_head), "the sheet is gone");
        match account {
            Account::SingleSig => {
                answer_the_vault_question(&mut run);
                assert!(on_the_single_sig_slot(&mut run), "{:?}", run.texts());
                assert_eq!(wallets_listed(&mut run), 0, "Restore waits for its seed");
            }
            Account::Silent => {
                assert_eq!(wallets_listed(&mut run), 1, "{:?}", run.texts());
                assert!(card_is_silent(&mut run), "{:?}", run.texts());
            }
        }
    }

    // Cancel, then Escape: neither account loads and Restore stays on its first card.
    for way in [None, Some(Key::Escape)] {
        let mut run = load_the_wallet(&both);
        assert!(drawn(&run, EN.wallet_account_head));
        match way {
            None => run.touch(&Press::App(AppPress::Device(
                faraday_device::Press::Wallets(faraday_wallets_area::Press::Restore(
                    FlowPress::Own(faraday_restore::Press::WhichNot),
                )),
            ))),
            Some(k) => key(&mut run, k),
        }
        run.rest();
        assert!(!drawn(&run, EN.wallet_account_head), "the sheet is gone");
        assert!(!on_the_single_sig_slot(&mut run), "nothing was read");
        assert_eq!(wallets_listed(&mut run), 0, "neither account is loaded");
    }
}

/// Invariant: Files' Load the wallet on a Coldcard export of one account asks nothing and reads its wallet as Restore's description; one whose silent payments account is damaged is refused with that account's line and neither account is read
/// Regression: Every export was asked, or the damaged account was dropped and the other read without a word
/// Owner: app
#[test]
fn load_the_wallet_on_a_coldcard_export_of_one_account_asks_nothing() {
    let mut run = load_the_wallet(&export(false));
    assert!(!drawn(&run, EN.wallet_account_head), "{:?}", run.texts());
    answer_the_vault_question(&mut run);
    assert!(on_the_single_sig_slot(&mut run), "{:?}", run.texts());

    let damaged = export(true).replace("m/352'/0'/0'", "m/352'/1'/0'");
    let mut run = pressed(&damaged);
    let mut said = false;
    for _ in 0..8 {
        run.rest();
        assert!(!drawn(&run, EN.wallet_account_head), "{:?}", run.texts());
        // The note may wrap: its lines read in order, joined by the spaces they broke at.
        said |= run.texts().join(" ").contains(EN.wallet_sp_origin);
    }
    assert!(said, "the damaged account's line is told");
    assert!(!on_the_single_sig_slot(&mut run), "neither account is read");
}
