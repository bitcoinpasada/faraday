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

/// Coldcard's own descriptor for a wallet, as Faraday writes a wallet: without its checksum, and
/// with the receive and change chains in one `<0;1>`.
fn as_written(desc: &str) -> String {
    let body = desc.trim().split('#').next().unwrap_or_default();
    body.replace("/0/*", "/<0;1>/*")
}

/// Invariant: A multisig wallet Coldcard's own test data holds in three forms (its setup file, its descriptor and Electrum's wallet file) reads as the descriptor Coldcard wrote for it, for each of the three script kinds.
/// Regression: One of the forms is read with another script, another key order or another derivation, so the same wallet is shown as two or as a wallet Coldcard does not describe.
/// Owner: domain
#[test]
fn coldcards_three_forms_of_a_multisig_wallet_read_as_the_descriptor_coldcard_wrote() {
    for kind in ["p2sh", "p2sh-p2wsh", "p2wsh"] {
        let want = as_written(&tools_vector(&format!("{CC}/desc-{kind}-myself.txt")));
        for form in [
            format!("{CC}/export-{kind}-myself.txt"),
            format!("{CC}/desc-{kind}-myself.txt"),
            format!("{CC}/el-{kind}-myself.json"),
        ] {
            let (text, first) = wallet(&form);
            assert_eq!(text, want, "{form}");
            assert!(!first.is_empty(), "{form}: no first address");
        }
    }
}

/// Invariant: Caravan's wallet configuration reads as a sortedmulti wallet of the script kind and network it names, over each cosigner's key under that cosigner's fingerprint and path.
/// Regression: Caravan's configuration is read at the wrong network or script, or a cosigner's fingerprint or path is dropped or taken from another cosigner.
/// Owner: domain
#[test]
fn a_caravan_configuration_is_the_wallet_it_names() {
    for name in ["P2SH", "P2SH-P2WSH", "P2WSH"] {
        for net in ["MAINNET", "TESTNET"] {
            let path = format!("{CARAVAN}/caravan/bitcoin-2-of-2-{name}_{net}.json");
            let file: serde_json::Value = serde_json::from_str(&tools_vector(&path)).expect("json");
            let (text, first) = wallet(&path);
            let (open, close) = match name {
                "P2SH" => ("sh(sortedmulti(", "))"),
                "P2SH-P2WSH" => ("sh(wsh(sortedmulti(", ")))"),
                _ => ("wsh(sortedmulti(", "))"),
            };
            let quorum = file["quorum"]["requiredSigners"].as_u64().expect("quorum");
            assert!(
                text.starts_with(&format!("{open}{quorum},")) && text.ends_with(close),
                "{path}: {text}"
            );
            let keys = file["extendedPublicKeys"].as_array().expect("keys");
            assert_eq!(keys.len(), 2, "{path}");
            for k in keys {
                let origin = k["bip32Path"].as_str().expect("path").replacen("m", "", 1);
                let origin = origin.replace('\'', "h");
                let want = format!(
                    "[{}{origin}]{}",
                    k["xfp"].as_str().expect("xfp"),
                    k["xpub"].as_str().expect("xpub")
                );
                assert!(text.contains(&want), "{path}: {want} not in {text}");
            }
            assert!(!first.is_empty(), "{path}: no first address");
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
    ] {
        let _ = wallet(file);
    }
    // A generic export reads as its BIP-84 account, at the first address Coldcard derived.
    for file in [
        "wallet-files/coldcard/testing/data/coldcard-export.json",
        "wallet-files/liana/liana-gui/test_assets/coldcard-export.json",
    ] {
        let export: serde_json::Value = serde_json::from_str(&tools_vector(file)).expect("json");
        let want = export["bip84"]["first"].as_str().expect("bip84 first");
        assert_eq!(wallet(file).1, want, "{file}");
    }
}
