//! What a PSBT in Files says of the wallet: which of several to spend from, the kind one seed
//! opens as, and what a second seed takes back.

use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{self, FileKind, WalletSource, WalletView};
use faraday_kernel::{StepFlow, WalletId, shared};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::bytes::Bytes;
use faraday_present::ShowFlow;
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
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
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
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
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

/// Invariant: Begun from a wallet's card, the tab lists only the PSBTs of Files that spend from that wallet, one that comes in later among them, and the one being signed is marked and takes no press.
/// Regression: Every PSBT of Files was listed under the wallet, another wallet's among them, and the one being signed was offered again.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn a_wallets_card_lists_its_own_transactions() {
    let (mut desk, seed) = one_seed();
    let (first, own) = paid_from(&desk, seed, Kind::NativeSegwit);
    let (second, others) = paid_from(&desk, seed, Kind::NestedSegwit);
    let c = faraday_app_test::test_compute();
    for (n, text) in [(1, &first), (2, &second)] {
        desk.held.wallets.push(WalletView {
            id: WalletId::minted(n),
            name: Text::of("Loaded"),
            policy: WalletPolicy::parse_any(c, text).expect("a wallet"),
            source: WalletSource::Named(Text::of("wallet.txt")),
            checked: true,
            network: Network::Testnet,
            ticks: Vec::new(),
        });
    }
    let _ = desk.file("own.psbt", FileKind::Psbt, &own);
    let _ = desk.file("others.psbt", FileKind::Psbt, &others);
    let mut flow = desk.holding();
    let from = WalletId::minted(1);
    let _ = desk.send(&mut flow, Own::Begin { from });
    assert_eq!(flow.inner().at(), Step::Write);
    // Each row's name, what it says and whether it takes a press.
    let rows = |desk: &Desk, flow: &State| -> Vec<(String, String, bool)> {
        let mut cx = desk.tv.ctx();
        cx.view.session = &desk.held;
        faraday_app_test::with_show(|show| {
            let mut out = Vec::new();
            for block in ShowFlow::card(flow.inner(), &cx.view, show).0 {
                if let Block::List { rows, .. } = block {
                    out.extend(rows.into_iter().map(|r| {
                        (
                            r.headline.as_str().to_owned(),
                            r.supporting.as_str().to_owned(),
                            matches!(r.offered, Offered::Yes(_)),
                        )
                    }));
                }
            }
            out
        })
    };
    let row = |name: &str, says: &str, press| (name.to_owned(), says.to_owned(), press);
    let offered = |name| row(name, EN.spend_backup_use_this_one, true);
    assert_eq!(rows(&desk, &flow), [offered("own.psbt")]);

    let late = desk.file("late.psbt", FileKind::Psbt, &own);
    let came = shared::Changed::Session(session::Changed::FileCame(late));
    let _ = desk.notice(&mut flow, &came);
    let spending = Own::Spending(Some(session::SpendOpen {
        wallet: Some(from),
        source: Text::of("own.psbt"),
        txid: [0; 32],
        begun: true,
        finished: false,
    }));
    let _ = desk.send(&mut flow, spending);
    let signing = row("own.psbt", EN.spend_backup_signing_this_one, false);
    assert_eq!(rows(&desk, &flow), [signing, offered("late.psbt")]);
}
