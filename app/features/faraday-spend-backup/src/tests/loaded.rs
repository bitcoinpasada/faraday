//! The tab with something loaded already: its wallets and keys lead it, and Spend from this wallet
//! goes on with what is open or waiting for that wallet.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{FileKind, WalletSource, WalletView};
use faraday_kernel::{Carried, KeyId, StepFlow, WalletId};
use faraday_present::FlowPress;
use faraday_strings::{EN, fill};
use faraday_text::Text;

use super::opens::{Desk, one_seed};
use super::payers::paid_from;
use super::start_over::{answer, open, question};
use super::{loaded_seeds_on, picked};
use crate::{Came, Kind, Out, Press, State, Step};

/// The wallet of the desk's one seed, loaded as from its card's file, and a transaction of it.
pub(super) fn loaded(desk: &mut Desk, seed: Fingerprint, kind: Kind) -> (WalletId, Vec<u8>) {
    let (text, psbt) = paid_from(desk, seed, kind);
    let c = faraday_app_test::test_compute();
    let id = WalletId::minted(u32::try_from(desk.held.wallets.len()).unwrap_or(0) + 50);
    desk.held.wallets.push(WalletView {
        id,
        name: Text::of("Loaded"),
        policy: faraday_intake::wallet::read_wallet(c, &text).expect("a wallet"),
        source: WalletSource::Named(Text::of("loaded.txt")),
        checked: false,
        network: desk.held.keys.network(),
        ticks: Vec::new(),
    });
    (id, psbt)
}

/// The desk of one seed, its key offered by its handle as the session offers it.
pub(super) fn seeded() -> (Desk, Fingerprint) {
    let (mut desk, seed) = one_seed();
    desk.held.held.push((KeyId::minted(7), seed));
    (desk, seed)
}

/// The row of the pick with this press, pressed.
fn row(desk: &mut Desk, flow: &mut State, press: &Press) -> Vec<Out> {
    let row = rows(desk, flow).into_iter().find(|(_, p)| p == press);
    desk.send(flow, row.expect("the row is drawn").1.into())
}

/// The rows of the open step's pick: each one's line and its press.
pub(super) fn rows(desk: &Desk, flow: &State) -> Vec<(String, Press)> {
    let mut cx = desk.tv.ctx();
    cx.view.session = &desk.held;
    picked(flow.inner(), &cx)
        .into_iter()
        .map(|(_, line, press)| match press {
            Some(FlowPress::Own(press)) => (line, press),
            _ => panic!("every wallet's row leads on"),
        })
        .collect()
}

/// Invariant: A MuSig2 wallet is ready to spend only with every one of its seeds here: with one of three its row says one of three is here and leads to the wallet, and with all three to the spend.
/// Regression: A wallet whose script states no quorum counted as ready with one key, so the tab led its person to a spend the keys here cannot sign.
/// Owner: app
#[test]
fn a_musig_wallet_is_ready_with_every_seed_only() {
    let mut desk = Desk::new();
    let id = WalletId::minted(50);
    desk.held.wallets.push(WalletView {
        id,
        name: Text::of("Loaded"),
        policy: faraday_testkit::musig_policy().expect("a wallet"),
        source: WalletSource::Named(Text::of("loaded.txt")),
        checked: false,
        network: desk.held.keys.network(),
        ticks: Vec::new(),
    });
    for (seeds, leads) in [(1, Press::OpenWallet(id)), (3, Press::SpendFrom(id))] {
        desk.held.keys = loaded_seeds_on(desk.held.keys.network(), seeds);
        let (flow, _) = desk.restart(&mut Carried::empty());
        let [(line, press)] = &rows(&desk, &flow)[..] else {
            panic!("the wallet's row alone");
        };
        assert!(*press == leads, "{line}");
        let one = fill(
            EN.spend_backup_here_needed,
            &["1", EN.spend_backup_key, "3"],
        );
        assert_eq!(line.contains(&one), seeds == 1, "{line}");
    }
}

/// Invariant: Opened with a key loaded and no way in taken, the tab shows the key no wallet uses in place of the map, and offers its single-key wallet, which opens as a guess on Check the money; the map is one press away, and with nothing loaded it leads as before.
/// Regression: The tab asked someone with a loaded seed to walk through six stops and bring the seed in again.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn a_loaded_seed_leads_the_tab_to_its_wallet() {
    let (mut desk, seed) = seeded();
    let (mut flow, _) = desk.restart(&mut Carried::empty());
    assert!(!desk.draws(&flow, EN.spend_backup_start));
    assert!(
        desk.said(&flow)
            .contains(&EN.spend_backup_keys_without_wallet.to_owned())
    );
    let _ = row(&mut desk, &mut flow, &Press::SeedWallet(seed));
    assert_eq!(desk.held.wallets.len(), 1);
    assert_eq!(flow.inner().at(), Step::Check);
    assert_eq!(flow.inner().guess_key(), Some(seed));
    assert!(desk.draws(&flow, EN.spend_backup_no_money_shows));

    let (mut desk, _) = seeded();
    let (mut flow, _) = desk.restart(&mut Carried::empty());
    let _ = desk.press(&mut flow, EN.spend_backup_walk_through);
    assert!(desk.draws(&flow, EN.spend_backup_start));

    let mut none = Desk::new();
    none.held.keys = loaded_seeds_on(faraday_bip::keys::Network::Testnet, 0);
    let (flow, _) = none.restart(&mut Carried::empty());
    assert!(none.draws(&flow, EN.spend_backup_start));
}

/// Invariant: With something loaded, the description in Files is offered beside the key no wallet uses, and opens the wallet from there.
/// Regression: Open on the first page read the file and left the person on the page it was pressed on.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn a_description_in_files_opens_from_what_is_loaded() {
    let (mut desk, seed) = seeded();
    let (text, _) = paid_from(&desk, seed, Kind::NativeSegwit);
    let file = desk.file("mine.txt", FileKind::Wallet, text.as_str().as_bytes());
    let (mut flow, _) = desk.restart(&mut Carried::empty());
    let _ = row(&mut desk, &mut flow, &Press::UseFile(file));
    assert_eq!(flow.inner().came(), [Came::File(file)]);
    assert_eq!(flow.inner().at(), Step::Check);
}

/// Invariant: With something loaded, a wallet whose keys here can sign is spent from by its row, and one short of its keys opens on its own page; each line says which it is.
/// Regression: A wallet no key here signs for began a spend that could not be signed.
/// Owner: app
#[test]
fn a_loaded_wallets_row_spends_only_where_its_keys_can_sign() {
    let (mut desk, seed) = seeded();
    let (id, _) = loaded(&mut desk, seed, Kind::NativeSegwit);
    let (flow, _) = desk.restart(&mut Carried::empty());
    let [(line, Press::SpendFrom(to))] = &rows(&desk, &flow)[..] else {
        panic!("the wallet's row spends from it");
    };
    let can = fill(EN.spend_backup_can_spend_count, &["1", "1"]);
    assert!(line.starts_with(&can), "{line}");
    assert_eq!(*to, id);

    desk.held.keys = loaded_seeds_on(desk.held.keys.network(), 0);
    let (mut flow, _) = desk.restart(&mut Carried::empty());
    let [(line, press @ Press::OpenWallet(_))] = &rows(&desk, &flow)[..] else {
        panic!("the wallet's row opens its page");
    };
    assert!(line.starts_with(EN.spend_backup_no_key_here), "{line}");
    let outs = desk.send(&mut flow, press.clone().into());
    assert!(matches!(outs.as_slice(), [Out::OpenWallet(to)] if *to == id));
}

/// Invariant: Spend from a wallet goes on with that wallet's open spend, else opens the transaction of it that waits in Files, the one with the fewest signatures; a transaction of another wallet opens nothing, and the wallet's first page stands.
/// Regression: A spend under way, or its transaction already in Files, was asked for again from the first page.
/// Owner: app
#[test]
fn spend_from_a_wallet_goes_on_with_what_is_there() {
    let (mut desk, seed) = seeded();
    let (id, psbt) = loaded(&mut desk, seed, Kind::NativeSegwit);
    let (other, _) = loaded(&mut desk, seed, Kind::NestedSegwit);
    let copy = desk.file("signed.psbt", FileKind::Psbt, &psbt);
    // A cosigner signed this one.
    for (file, seen) in &mut desk.held.psbts {
        seen.sigs += usize::from(*file == copy);
    }
    let file = desk.file("pay.psbt", FileKind::Psbt, &psbt);
    let (mut flow, _) = desk.restart(&mut Carried::empty());
    let outs = row(&mut desk, &mut flow, &Press::SpendFrom(id));
    assert!(matches!(outs.as_slice(), [Out::UsePsbt(f)] if *f == file));

    let (mut flow, _) = desk.restart(&mut Carried::empty());
    assert!(row(&mut desk, &mut flow, &Press::SpendFrom(other)).is_empty());
    assert_eq!(flow.inner().at(), Step::Check);

    let (mut flow, _) = desk.restart(&mut Carried::empty());
    let _ = desk.send(&mut flow, open(Some(id), true));
    let outs = desk.press(&mut flow, EN.spend_backup_continue_signing);
    assert!(matches!(outs.as_slice(), [Out::CarryOn]));
    assert_eq!(flow.inner().wallet(), Some(id));
}

/// Invariant: Spend from a wallet while a spend of another is begun asks first: Keep going keeps that spend, and the yes gives it up and goes on to the wallet pressed. A spend nothing was done in gives way unasked.
/// Regression: The other wallet's spend, its signatures with it, was dropped by a press on a wallet's card, or stayed open beside the one begun.
/// Owner: app
#[test]
fn another_wallets_begun_spend_goes_only_by_the_questions_yes() {
    let (mut desk, seed) = seeded();
    let (id, psbt) = loaded(&mut desk, seed, Kind::NativeSegwit);
    let (other, _) = loaded(&mut desk, seed, Kind::NestedSegwit);
    let file = desk.file("pay.psbt", FileKind::Psbt, &psbt);
    let (mut flow, _) = desk.restart(&mut Carried::empty());
    let _ = desk.send(&mut flow, open(Some(other), true));
    for yes in [false, true] {
        assert!(desk.send(&mut flow, Press::SpendFrom(id).into()).is_empty());
        assert!(question(&desk, &flow).is_some());
        if yes {
            let outs = answer(&mut desk, &mut flow, EN.spend_backup_start_over);
            assert!(matches!(outs.as_slice(), [Out::GiveUp, Out::UsePsbt(f)] if *f == file));
            assert_eq!(flow.inner().wallet(), Some(id));
        } else {
            assert!(answer(&mut desk, &mut flow, EN.flow_keep_going).is_empty());
            assert!(flow.inner().spend().is_some_and(|s| s.begun));
            assert_eq!(flow.inner().wallet(), None);
        }
    }

    let (mut flow, _) = desk.restart(&mut Carried::empty());
    let _ = desk.send(&mut flow, open(Some(other), false));
    let outs = desk.send(&mut flow, Press::SpendFrom(id).into());
    assert!(matches!(outs.as_slice(), [Out::GiveUp, Out::UsePsbt(_)]));
}
