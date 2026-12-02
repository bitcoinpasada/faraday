//! Files wallets write, from their own repositories (`tools/vectors/wallet-files`): Coldcard's,
//! Caravan's, Electrum's and Liana's, read as the wallet each describes.

use crate::common::{compute, tools_vector};
use faraday_intake::wallet::{Refusal, first_address, read_wallet};

const CC: &str = "wallet-files/coldcard/testing/data/multisig";
const CARAVAN: &str = "wallet-files/caravan/fixtures";

/// What a file reads as: its wallet's text and first address, or its refusal.
fn read(path: &str) -> Result<(String, String), String> {
    let c = compute();
    match read_wallet(&c, &tools_vector(path)) {
        Ok(w) => {
            let first = first_address(&c, &w)
                .map(|(_, a)| String::from(&*a))
                .unwrap_or_default();
            Ok((String::from(&*w.same_text()), first))
        }
        Err(Refusal::NotAWallet(why)) => Err(String::from(&*why)),
    }
}

fn wallet(path: &str) -> (String, String) {
    read(path).unwrap_or_else(|why| panic!("{path} was refused: {why}"))
}

/// Invariant: A multisig wallet Coldcard's own test data holds in three forms (its setup file, its descriptor and Electrum's wallet file) reads as one wallet, with one first address, for each of the three script kinds.
/// Regression: One of the forms is read with another script, another key order or another derivation, so the same wallet is shown as two.
/// Owner: domain
#[test]
fn coldcards_three_forms_of_a_multisig_wallet_read_as_one() {
    for kind in ["p2sh", "p2sh-p2wsh", "p2wsh"] {
        let export = wallet(&format!("{CC}/export-{kind}-myself.txt"));
        let desc = wallet(&format!("{CC}/desc-{kind}-myself.txt"));
        let electrum = wallet(&format!("{CC}/el-{kind}-myself.json"));
        assert!(!export.1.is_empty(), "{kind}: no first address");
        assert_eq!(export, desc, "{kind}: setup file and descriptor");
        assert_eq!(export, electrum, "{kind}: setup file and Electrum file");
    }
}

/// Invariant: Caravan's wallet configuration and Coldcard's setup file written for Caravan's tests, of one script kind and network, read as the same wallet.
/// Regression: Caravan's configuration is read at the wrong network or script, so its wallet differs from the one its Coldcard file describes.
/// Owner: domain
#[test]
fn a_caravan_configuration_is_the_wallet_its_coldcard_file_describes() {
    for (name, short) in [
        ("P2SH", "p2sh"),
        ("P2SH-P2WSH", "p2sh-p2wsh"),
        ("P2WSH", "p2wsh"),
    ] {
        for (net, letter) in [("MAINNET", "m"), ("TESTNET", "t")] {
            let caravan = wallet(&format!(
                "{CARAVAN}/caravan/bitcoin-2-of-2-{name}_{net}.json"
            ));
            let coldcard = wallet(&format!("{CARAVAN}/coldcard/wc-{short}_{letter}.txt"));
            assert_eq!(caravan, coldcard, "{name} {net}");
        }
    }
}

/// Invariant: A Coldcard cosigner key file (one key, no wallet) and the multisig setting Coldcard stores are refused as wallets, and Coldcard's generic export and Electrum's wallet file with Coldcard keys read.
/// Regression: A file that holds one key or a device's own setting is taken for a wallet, or a wallet file other wallets read is refused.
/// Owner: domain
#[test]
fn keys_and_settings_are_refused_and_the_wallets_around_them_are_read() {
    for file in [
        "ccxp-0F056943.json",
        "ccxp-6BA6CFD0.json",
        "ccxp-747B698E.json",
        "ccxp-7BB026BE.json",
        "setting-p2sh-myself.json",
        "setting-p2sh-p2wsh-myself.json",
        "setting-p2wsh-myself.json",
    ] {
        assert!(
            read(&format!("{CC}/{file}")).is_err(),
            "{file} was read as a wallet"
        );
    }
    for file in [
        "wallet-files/coldcard/docs/sample-electrum-wallets/electrum-2-of-4.json",
        "wallet-files/coldcard/docs/sample-electrum-wallets/electrum-single.json",
        "wallet-files/coldcard/testing/data/coldcard-export.json",
        "wallet-files/liana/liana-gui/test_assets/coldcard-export.json",
    ] {
        let _ = wallet(file);
    }
}
