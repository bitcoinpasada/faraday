//! What a PSBT in Files says of the wallet: which of several to spend from, the kind one seed
//! opens as, and what a second seed takes back.

use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{FileKind, WalletSource, WalletView};
use faraday_kernel::{StepFlow, WalletId};
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_testkit::{TestWallet, test_seeds};
use faraday_text::Text;

use super::loaded_seeds_on;
use super::opens::{Desk, one_seed};
use crate::{Kind, Own, State, Step};

fn came(seed: Fingerprint) -> Own {
    Own::Came {
        seed,
        scanned: false,
    }
}

/// The single-key wallet of this kind the seed makes, and a transaction that spends from it.
pub(super) fn paid_from(desk: &Desk, seed: Fingerprint, kind: Kind) -> (Text, Vec<u8>) {
    let mut cx = desk.tv.ctx();
    cx.view.session = &desk.held;
    let text = crate::opens::single(kind, seed, &cx).expect("the seed is held");
    let psbt = faraday_testkit::unsigned(&TestWallet {
        id: "paid",
        name: "Paid",
        descriptor: text.as_str().to_owned(),
        cosigner: None,
        fee: 1_000,
    })
    .expect("the wallet spends");
    (text, psbt)
}

fn scan_psbt(desk: &mut Desk, flow: &mut State, psbt: &[u8]) {
    let code = Bytes::new(psbt.to_vec());
    let _ = desk.send(flow, Own::Scanned { psbt: true, code });
}

/// Invariant: A transaction read beside one seed and nothing else opens the seed's wallet of the kind it spends from, with no guess to answer, and does not start the spend. One that spends from none of the seed's kinds opens nothing, and That's everything is still asked.
/// Regression: The transaction said which kind the wallet is and the person was still led through the guess from native SegWit.
/// Owner: app
#[test]
fn a_transaction_shows_the_kind_one_seed_opens_as() {
    let (mut desk, seed) = one_seed();
    let (text, psbt) = paid_from(&desk, seed, Kind::Taproot);
    let mut flow = desk.holding();
    let _ = desk.send(&mut flow, came(seed));
    scan_psbt(&mut desk, &mut flow, &psbt);
    let [wallet] = desk.held.wallets.as_slice() else {
        panic!("the transaction's wallet opens");
    };
    let c = faraday_app_test::test_compute();
    let paid = WalletPolicy::parse_any(c, &text).expect("a wallet");
    assert_eq!(wallet.policy.same_text(), paid.same_text());
    assert_eq!(flow.inner().wallet(), Some(wallet.id));
    assert_eq!(flow.inner().at(), Step::Check);
    assert!(!desk.draws(&flow, EN.spend_backup_no_money_shows));

    let (mut desk, seed) = one_seed();
    let (mut other, _) = one_seed();
    other.held.keys = loaded_seeds_on(Network::Testnet, 2);
    let second = other.held.keys.all().nth(1).expect("two keys").fingerprint;
    let (_, psbt) = paid_from(&other, second, Kind::Taproot);
    let mut flow = desk.holding();
    let _ = desk.send(&mut flow, came(seed));
    scan_psbt(&mut desk, &mut flow, &psbt);
    assert!(desk.held.wallets.is_empty());
    assert!(desk.draws(&flow, EN.spend_backup_that_s_everything));
}

/// Invariant: With several wallets loaded and none chosen, a seed that comes in opens the one the transaction in Files spends from; of two transactions, the one with the fewest signatures, then the first, says which.
/// Regression: The transaction waiting in Files was not read, so the person was asked which wallet it is for; or a cosigner's signed copy stood in for the transaction to sign.
/// Owner: app
#[test]
fn the_transaction_in_files_says_which_wallet_to_spend_from() {
    let (mut desk, seed) = one_seed();
    let (first, signed) = paid_from(&desk, seed, Kind::NativeSegwit);
    let (second, psbt) = paid_from(&desk, seed, Kind::NestedSegwit);
    let c = faraday_app_test::test_compute();
    for (n, text) in [(1, &first), (2, &second)] {
        desk.held.wallets.push(WalletView {
            id: WalletId::minted(n),
            name: Text::of("Loaded"),
            policy: WalletPolicy::parse_any(c, text).expect("a wallet"),
            source: WalletSource::Named(Text::of("wallet.txt")),
            checked: false,
            network: Network::Testnet,
            ticks: Vec::new(),
        });
    }
    let copy = desk.file("signed.psbt", FileKind::Psbt, &signed);
    // A cosigner signed this one.
    for (file, seen) in &mut desk.held.psbts {
        seen.sigs += usize::from(*file == copy);
    }
    let _ = desk.file("payment.psbt", FileKind::Psbt, &psbt);
    let mut flow = desk.holding();
    assert_eq!(flow.inner().wallet(), None);
    let _ = desk.send(&mut flow, came(seed));
    assert_eq!(flow.inner().wallet(), Some(WalletId::minted(2)));
    assert_eq!(flow.inner().at(), Step::Check);
}

/// Invariant: A second seed with no description takes the single-key wallet the first one opened back out of the session and asks for the description; a wallet a file named stays.
/// Regression: The first seed's guessed wallet stayed open beside the second seed, so a wallet of two keys was checked as the first key's alone.
/// Owner: app
#[test]
fn a_second_seed_takes_back_the_wallet_guessed_from_the_first() {
    let (mut desk, _) = one_seed();
    desk.held.keys = loaded_seeds_on(Network::Testnet, 2);
    let seeds: Vec<Fingerprint> = desk.held.keys.all().map(|k| k.fingerprint).collect();
    assert_eq!(seeds.len(), 2.min(test_seeds().len()));
    let mut flow = desk.holding();
    let _ = desk.send(&mut flow, came(seeds[0]));
    let _ = desk.press(&mut flow, EN.spend_backup_that_s_everything);
    assert_eq!(desk.held.wallets.len(), 1);
    let _ = desk.send(&mut flow, came(seeds[1]));
    assert!(desk.held.wallets.is_empty(), "the guess is taken back");
    assert_eq!(flow.inner().wallet(), None);
    assert_eq!(flow.inner().at(), Step::Holding);
    assert!(desk.draws(&flow, EN.spend_backup_i_can_t_find));

    desk.held.wallets.clear();
    let mut flow = desk.holding();
    let (text, _) = paid_from(&desk, seeds[0], Kind::NativeSegwit);
    let code = Bytes::new(text.as_bytes().to_vec());
    let _ = desk.send(&mut flow, Own::Scanned { psbt: false, code });
    let _ = desk.send(&mut flow, came(seeds[0]));
    let _ = desk.send(&mut flow, came(seeds[1]));
    assert_eq!(desk.held.wallets.len(), 1, "a wallet a file named stays");
}

/// Invariant: Spend from backup on a wallet file of Files opens that wallet although another one is chosen, and what was read for the other is gone.
/// Regression: The offer opened the tab on the wallet it stood at, and the file pressed was not used.
/// Owner: app
#[test]
fn the_tab_starts_again_on_a_wallet_file_of_files() {
    let (mut desk, seed) = one_seed();
    let (first, _) = paid_from(&desk, seed, Kind::NativeSegwit);
    let (second, _) = paid_from(&desk, seed, Kind::Taproot);
    let a = desk.file("first.txt", FileKind::Wallet, first.as_bytes());
    let b = desk.file("second.txt", FileKind::Wallet, second.as_bytes());
    let mut flow = desk.holding();
    let _ = desk.send(&mut flow, Own::TakeFile(a));
    let one = flow.inner().wallet().expect("the first file's wallet");
    let _ = desk.send(&mut flow, came(seed));
    let _ = desk.send(&mut flow, Own::TakeFile(b));
    let two = flow.inner().wallet().expect("the second file's wallet");
    assert_ne!(one, two);
    let name = |id| {
        let w = desk.held.wallets.iter().find(|w| w.id == id);
        w.map(|w| w.name.as_str().to_owned())
    };
    assert_eq!(name(two).as_deref(), Some("second"));
    assert_eq!(flow.inner().at(), Step::Check);
    assert_eq!(flow.inner().came(), [crate::Came::File(b)]);
}
