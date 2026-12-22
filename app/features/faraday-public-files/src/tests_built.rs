//! The backup's files as Faraday makes them for a wallet, read back as Restore reads them: a
//! `sortedmulti` wallet's multisig config and its split sheets give the same wallet back, and a
//! wallet they would not give back (`multi`, keys kept in their order) has neither.

use faraday_app_test::test_compute;
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;

use faraday_kernel::WalletId;
use faraday_plan::Item;

use crate::{Built, Inputs, Order, PublicFile, kinds, made, offers};

const SORTED: &str = "wsh(sortedmulti(2,[6738736c/48h/0h/0h/2h]xpub6FC1fXFP1GXLX5TKtcjHGT4q89SDRehkQLtbKJ2PzWcvbBHtyDsJPLtpLtkGqYNYZdVVAjRQ5kug9CsapegmmeRutpP7PW4u4wVF9JfkDhw/<0;1>/*,[b2b1f0cf/48h/0h/0h/2h]xpub6EWhjpPa6FqrcaPBuGBZRJVjzGJ1ZsMygRF26RwN932Vfkn1gyCiTbECVitBjRCkexEvetLdiqzTcYimmzYxyR1BZ79KNevgt61PDcukmC7/<0;1>/*))";
const UNSORTED: &str = "wsh(multi(2,[6738736c/48h/0h/0h/2h]xpub6FC1fXFP1GXLX5TKtcjHGT4q89SDRehkQLtbKJ2PzWcvbBHtyDsJPLtpLtkGqYNYZdVVAjRQ5kug9CsapegmmeRutpP7PW4u4wVF9JfkDhw/<0;1>/*,[b2b1f0cf/48h/0h/0h/2h]xpub6EWhjpPa6FqrcaPBuGBZRJVjzGJ1ZsMygRF26RwN932Vfkn1gyCiTbECVitBjRCkexEvetLdiqzTcYimmzYxyR1BZ79KNevgt61PDcukmC7/<0;1>/*))";

const SINGLE: &str = "wpkh([0f056943/84h/0h/0h]xpub6CRQzb8u9dmMcq5XAwwRn9gcoYCjndJkhKgD11WKzbVGd932UmrExWFxCAvRnDN3ez6ZujLmMvmLBaSWdfWVn75L83Qxu1qSX4fJNrJg2Gt/<0;1>/*)";

fn inputs(descriptor: &str) -> Inputs {
    let policy = WalletPolicy::parse_any(test_compute(), descriptor).expect("a sample descriptor");
    let fps = policy.keys().iter().map(|k| k.fingerprint()).collect();
    Inputs::new(
        "Joint Savings",
        policy,
        Network::Mainnet,
        fps,
        "2 of 2",
        (2, 2),
        None,
        false,
        false,
    )
}

fn text(files: &[(String, Vec<u8>)], ends: &str) -> Vec<String> {
    files
        .iter()
        .filter(|(n, _)| n.ends_with(ends))
        .map(|(_, b)| String::from_utf8(b.clone()).expect("text"))
        .collect()
}

/// Invariant: A `sortedmulti` wallet's multisig config is written, and read back as Restore reads it gives the wallet's own addresses.
/// Regression: The multisig config was not offered, as its text was not built, so a Coldcard or Sparrow could not be given the wallet (main's wallet_backup::multisig_config).
/// Owner: app
#[test]
fn a_sorted_multisigs_config_gives_the_wallet_back() {
    let c = test_compute();
    let inp = inputs(SORTED);
    let m = made(c, &inp, &Built::of(&inp), PublicFile::MultisigConfig);
    assert!(m.toast.is_none(), "{:?}", m.toast);
    let [config] = text(&m.files, "-multisig-config.txt")
        .try_into()
        .expect("one config");
    let wallet = WalletPolicy::parse_any(c, SORTED).expect("the wallet");
    assert!(faraday_intake::rebuild::rebuilds(
        c,
        Network::Mainnet,
        &wallet,
        &[config]
    ));
}

/// Invariant: A `sortedmulti` wallet's split sheets are written as a PDF and a text file each, and any two of them read back give the wallet's own addresses.
/// Regression: Split sheets were not offered, as their text was not built, so a split backup could not be made.
/// Owner: app
#[test]
fn split_sheets_are_written_and_give_the_wallet_back() {
    let c = test_compute();
    let inp = inputs(SORTED);
    let m = made(c, &inp, &Built::of(&inp), PublicFile::SplitShares);
    assert!(m.toast.is_none(), "{:?}", m.toast);
    let shares = text(&m.files, ".txt");
    assert_eq!(
        shares.len(),
        2,
        "{:?}",
        m.files.iter().map(|f| &f.0).collect::<Vec<_>>()
    );
    let sheets = text(&m.files, ".pdf");
    assert_eq!(sheets.len(), 2);
    let wallet = WalletPolicy::parse_any(c, SORTED).expect("the wallet");
    assert!(faraday_intake::rebuild::rebuilds(
        c,
        Network::Mainnet,
        &wallet,
        &shares
    ));
    assert!(!faraday_intake::rebuild::rebuilds(
        c,
        Network::Mainnet,
        &wallet,
        &shares[..1]
    ));
}

/// Invariant: A wallet whose keys keep their order (`multi`) is offered no multisig config and no split sheets, and pressing either writes nothing: they would give another wallet back.
/// Regression: A config or sheets of a `multi` wallet were written, and the wallet Restore made from them was another (main's rebuilt_as).
/// Owner: app
#[test]
fn an_unsorted_multisig_has_no_config_and_no_split_sheets() {
    let c = test_compute();
    let inp = inputs(UNSORTED);
    let wallet = WalletPolicy::parse_any(c, UNSORTED).expect("the wallet");
    for k in [PublicFile::MultisigConfig, PublicFile::SplitShares] {
        assert!(!offers(&wallet, false, k));
        assert!(made(c, &inp, &Built::of(&inp), k).files.is_empty());
    }
    assert!(offers(&wallet, false, PublicFile::BackupSheet));
}

/// Invariant: The wallet's backup sheet lists each key with its fingerprint and the wallet's first receive address.
/// Regression: The backup sheet was not offered, as its text was not built (main's sheet_wallet_on).
/// Owner: app
#[test]
fn the_backup_sheet_lists_the_keys_and_the_first_address() {
    let c = test_compute();
    let inp = inputs(SORTED);
    let m = made(c, &inp, &Built::of(&inp), PublicFile::BackupSheet);
    let [sheet] = text(&m.files, "-backup.pdf").try_into().expect("one sheet");
    assert!(sheet.contains("6738736c") && sheet.contains("b2b1f0cf"));
    let wallet = WalletPolicy::parse_any(c, SORTED).expect("the wallet");
    let first = wallet.address_at(c, Network::Mainnet, false, 0);
    let first = first.expect("an address").to_string();
    assert!(sheet.contains(&first), "{sheet}");
}

/// Invariant: A software the plan names that has no file of its own for the wallet is given its descriptor, once, and so is a plan that names none; a split plan makes split sheets only of a wallet they rebuild, and the whole sheet of any other.
/// Regression: The checklist asks for a config or split sheets the wallet has not, so a plan holding them makes nothing and never reaches Lock and write (main's backup_public_for).
/// Owner: app
#[test]
fn the_checklist_makes_only_files_the_wallet_has() {
    let order = |item: Item, software: [bool; 5]| Order {
        wallet: WalletId::minted(0),
        item,
        split: true,
        software,
        form: [false, true],
        omit: 1,
    };
    let of = |descriptor: &str, item, software| {
        let wallet = WalletPolicy::parse_any(test_compute(), descriptor).expect("the wallet");
        kinds(&wallet, &order(item, software))
    };
    use PublicFile::{
        BackupSheet, Bsms, CoreImport, Descriptor, MultisigConfig, SplitShares, WalletJson,
    };
    let (all, none) = ([true, true, true, true, false], [false; 5]);
    let public = Item::PublicFiles;
    assert!(of(SORTED, public, all) == [WalletJson, MultisigConfig, Bsms, CoreImport]);
    assert!(of(UNSORTED, public, all) == [WalletJson, Descriptor, Bsms, CoreImport]);
    assert!(of(SINGLE, public, all) == [WalletJson, Descriptor, CoreImport]);
    assert!(of(SORTED, public, none) == [Descriptor]);
    assert!(of(SORTED, Item::Sheets, none) == [SplitShares]);
    assert!(of(UNSORTED, Item::Sheets, none) == [BackupSheet]);
}
