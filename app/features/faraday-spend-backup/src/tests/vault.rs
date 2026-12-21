//! A vault on the tab: its Unlock and its Load asked of the vault owner, and what the tab does with
//! what a vault brought.

use std::cell::RefCell;
use std::rc::Rc;

use faraday_app_test::{TestView, test_compute};
use faraday_bip::keys::Network;
use faraday_kernel::feature::VaultAsk;
use faraday_kernel::session::{self, FileKind};
use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{self, VaultKeys};
use faraday_kernel::{Carried, Edits, FileId, StepFlow};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_strings::{EN, fill};
use faraday_testkit::{VAULT_PASSPHRASE, key_vault, test_seeds};

use super::loaded::{loaded, rows, seeded};
use super::loaded_seeds_on;
use super::opens::{Desk, one_seed, sheet_of};
use super::payers::paid_from;
use crate::{Came, Kind, Out, Own, State, Step};

/// The vault owner's side: one vault of a seed alone, opened from `from` once that is set, and
/// whether it keeps a wallet the session lacks.
struct Shelf {
    none: OpenVaults,
    open: OpenVaults,
    vault: VaultId,
    sources: Vec<FileId>,
    now: Rc<RefCell<Now>>,
}

#[derive(Default)]
struct Now {
    open: bool,
    lends: bool,
}

impl vaults::Read for Shelf {
    fn open(&self) -> &OpenVaults {
        if self.now.borrow().open {
            &self.open
        } else {
            &self.none
        }
    }
    fn open_sources(&self) -> &[FileId] {
        if self.now.borrow().open {
            &self.sources
        } else {
            &[]
        }
    }
    fn opened_from(&self, file: FileId) -> Option<VaultId> {
        (self.now.borrow().open && self.sources.contains(&file)).then_some(self.vault)
    }
    fn lends_wallet(&self, file: FileId) -> bool {
        self.opened_from(file).is_some() && self.now.borrow().lends
    }
    fn vault_keys(&self) -> &[VaultKeys] {
        &[]
    }
    fn current(&self) -> Option<VaultId> {
        None
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

const NAME: &str = "mine.kdbx";

/// `desk` with a locked vault of a seed alone in Files: its file, the vault once open, and what is
/// true of it now.
fn with_a_vault(desk: &mut Desk) -> (FileId, VaultId, Rc<RefCell<Now>>) {
    let bytes = key_vault(test_seeds()[0].words).expect("a vault of one key");
    let file = desk.file(NAME, FileKind::Vault, &bytes);
    let mut open = OpenVaults::default();
    let Ok((vault, _)) = open.unlock(test_compute(), bytes, VAULT_PASSPHRASE) else {
        panic!("the vault opens")
    };
    let now = Rc::new(RefCell::new(Now::default()));
    let shelf = Shelf {
        none: OpenVaults::default(),
        open,
        vault,
        sources: vec![file],
        now: Rc::clone(&now),
    };
    desk.tv = TestView::device()
        .with_selftest_passed()
        .with_vaults(Box::new(shelf));
    (file, vault, now)
}

/// The one thing asked of the vault owner, for `file`.
fn asked(outs: &[Out], file: FileId) -> VaultAsk {
    let [Out::Vault(of, name, ask)] = outs else {
        panic!("one thing is asked of the vault owner");
    };
    assert_eq!((*of, name.as_str()), (file, NAME));
    *ask
}

/// The vault unlocked from the tab: Unlock pressed, and the tab shown again with it open.
fn unlocked(desk: &mut Desk, flow: &mut State, file: FileId, now: &RefCell<Now>) {
    let outs = desk.press(flow, &fill(EN.spend_backup_unlock_n, &[NAME]));
    assert_eq!(asked(&outs, file), VaultAsk::UnlockAndBack);
    now.borrow_mut().open = true;
    let outs = desk.send(flow, Own::Shown);
    assert_eq!(asked(&outs, file), VaultAsk::LoadHere);
}

/// Invariant: A vault unlocked from the tab has its Load asked for as the tab is shown again; Load from asks for it once more while the vault keeps a wallet the session lacks, and is gone once it keeps none.
/// Regression: Not now on the vault's Load left no way to load it from the tab, or Load from stood with nothing to load.
/// Owner: app
/// Slow (over 0.1 s): making and opening a vault derives its key.
#[test]
fn load_from_asks_again_for_what_the_vault_still_keeps() {
    let mut desk = Desk::new();
    let (file, _, now) = with_a_vault(&mut desk);
    let mut flow = desk.holding();
    unlocked(&mut desk, &mut flow, file, &now);
    let load = fill(EN.load_sheet_title, &[NAME]);
    assert!(!desk.draws(&flow, &load));
    now.borrow_mut().lends = true;
    let outs = desk.press(&mut flow, &load);
    assert_eq!(asked(&outs, file), VaultAsk::LoadHere);
}

/// Invariant: Two seeds a vault brought with no wallet count as come in, and the tab asks for the wallet they are of; it opens none of one seed alone.
/// Regression: The seeds of a vault were in the session and the tab still asked for the first one, or it guessed a single-key wallet from one of them.
/// Owner: app
/// Slow (over 0.1 s): making and opening a vault derives its key.
#[test]
fn two_seeds_of_a_vault_ask_for_their_wallet() {
    let mut desk = Desk::new();
    let (file, vault, now) = with_a_vault(&mut desk);
    let mut flow = desk.holding();
    unlocked(&mut desk, &mut flow, file, &now);
    assert!(!desk.draws(&flow, EN.spend_backup_i_can_t_find));
    desk.held.keys = loaded_seeds_on(Network::Testnet, 2);
    let seeds: Vec<Came> = desk
        .held
        .keys
        .all()
        .map(|k| Came::Seed(k.fingerprint))
        .collect();
    let _ = desk.notice(&mut flow, &Changed::Vaults(vaults::Changed::Loaded(vault)));
    assert_eq!(flow.inner().came(), seeds);
    assert!(desk.held.wallets.is_empty());
    assert_eq!(flow.inner().at(), Step::Holding);
    assert!(desk.draws(&flow, EN.spend_backup_i_can_t_find));
}

/// Invariant: With a vault's seeds loaded and no wallet in it, split sheets already in Files that make the wallet put it on its sheet with no press.
/// Regression: The sheets beside the vault waited for a press of Rebuild, or for the person to bring them in again.
/// Owner: app
/// Slow (over 0.1 s): making and opening a vault derives its key.
#[test]
fn split_sheets_in_files_open_with_a_vaults_seeds() {
    let mut desk = Desk::new();
    let (file, vault, now) = with_a_vault(&mut desk);
    let mut flow = desk.holding();
    for (name, which) in [("a.txt", [0, 1]), ("b.txt", [1, 2])] {
        let _ = desk.file(name, FileKind::Share, sheet_of(&which, "Ours").as_bytes());
    }
    // The tab on screen reads the sheets of Files.
    let _ = desk.send(&mut flow, Own::Shown);
    unlocked(&mut desk, &mut flow, file, &now);
    assert!(desk.sheet(&flow).is_none());
    desk.held.keys = loaded_seeds_on(Network::Testnet, 1);
    let _ = desk.notice(&mut flow, &Changed::Vaults(vaults::Changed::Loaded(vault)));
    desk.hold(&mut flow);
    assert_eq!(desk.held.wallets[0].name.as_str(), "Ours");
}

/// Invariant: A wallet that left the session while the tab was away opens again from its description when the tab is shown.
/// Regression: The tab came back with its wallet gone and its description in Files, and asked for the description again.
/// Owner: app
#[test]
fn a_wallet_that_left_opens_again_as_the_tab_is_shown() {
    let (mut desk, seed) = one_seed();
    let (text, _) = paid_from(&desk, seed, Kind::NativeSegwit);
    let file = desk.file("mine.txt", FileKind::Wallet, text.as_str().as_bytes());
    let mut flow = desk.holding();
    let _ = desk.send(&mut flow, Own::UseFile(file));
    let gone = desk.held.wallets.remove(0).id;
    let gone = Changed::Session(session::Changed::WalletGone(gone));
    let _ = desk.notice(&mut flow, &gone);
    assert!(desk.held.wallets.is_empty() && flow.inner().wallet().is_none());
    let _ = desk.send(&mut flow, Own::Shown);
    let [wallet] = desk.held.wallets.as_slice() else {
        panic!("the wallet is open again");
    };
    assert_eq!(flow.inner().wallet(), Some(wallet.id));
}

/// Invariant: With a wallet loaded that is short of its keys, its row names the locked vault that may hold them, and the card unlocks that vault and comes back; a wallet whose keys are here offers no Unlock.
/// Regression: The row said only that no key is here, with the vault that holds it locked in Files.
/// Owner: app
/// Slow (over 0.1 s): making and opening a vault derives its key.
#[test]
fn a_wallet_short_of_keys_offers_the_locked_vault() {
    let (mut desk, seed) = seeded();
    let _ = loaded(&mut desk, seed, Kind::NativeSegwit);
    let (file, ..) = with_a_vault(&mut desk);
    let unlock = fill(EN.spend_backup_unlock_n, &[NAME]);
    let (flow, _) = desk.restart(&mut Carried::empty());
    assert!(!desk.draws(&flow, &unlock));

    desk.held.keys = loaded_seeds_on(desk.held.keys.network(), 0);
    let (mut flow, _) = desk.restart(&mut Carried::empty());
    let [(line, _)] = &rows(&desk, &flow)[..] else {
        panic!("the wallet's row alone");
    };
    assert!(line.contains(NAME), "{line}");
    let outs = desk.press(&mut flow, &unlock);
    assert_eq!(asked(&outs, file), VaultAsk::UnlockAndBack);
}
