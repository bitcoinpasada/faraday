//! The accounts of the test phrase as Bitcoin Core derives them (`tools/vectors/seed-check`):
//! BIP-44's key and addresses, BIP-48's cosigner key, and the keys and address the Compare of
//! "My seed makes my wallet" is held to.

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_bip::keys::{MasterKey, MultisigScriptType, Network, ScriptType};
use faraday_crypto::work::Compute;
use serde_json::Value;

fn vectors(file: &str) -> Value {
    let full = format!(
        "{}/../../tools/vectors/seed-check/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{full}: {e}"));
    serde_json::from_str(&text).expect("json")
}

fn master(phrase: &str) -> MasterKey {
    let c = Compute::unchecked();
    let m = Mnemonic::parse(&c, Language::English, phrase).unwrap();
    MasterKey::from_seed(&c, &m.to_seed(&c, b"").unwrap(), Network::Mainnet)
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_else(|| panic!("{key}"))
}

/// Invariant: The test phrase's BIP-44 account and BIP-48 native segwit cosigner key, and the first receive and change addresses of the BIP-44 account, are the ones Bitcoin Core derives from the same phrase.
/// Regression: A BIP-44 or BIP-48 account is derived at the wrong path, so a wallet is built over a key that is not the seed's account.
/// Owner: domain
#[test]
fn the_bip44_and_bip48_accounts_are_the_ones_bitcoin_core_derives() {
    let c = Compute::unchecked();
    let v = vectors("vectors.json");
    let m = master(text(&v, "phrase"));
    let legacy = m.account_xpub(&c, ScriptType::Legacy, 0).unwrap();
    assert_eq!(legacy.xpub_string().as_str(), text(&v["bip44"], "xpub"));
    assert_eq!(
        legacy.path().to_string().replace('\'', "h"),
        text(&v["bip44"], "origin")
    );
    assert_eq!(
        legacy.address(false, 0).unwrap().to_string(),
        text(&v["bip44"], "receive")
    );
    assert_eq!(
        legacy.address(true, 0).unwrap().to_string(),
        text(&v["bip44"], "change")
    );
    let multi = m
        .multisig_account_xpub(&c, MultisigScriptType::NativeSegwit, 0)
        .unwrap();
    assert_eq!(multi.xpub().to_string(), text(&v["bip48"], "xpub"));
    assert_eq!(
        multi.path().to_string().replace('\'', "h"),
        text(&v["bip48"], "origin")
    );
}

/// Invariant: Three BIP-48 cosigners' keys and fingerprints, and the BIP-84 change address at index 7, are the ones btclib and Bitcoin Core's reference bech32 give for the same phrases.
/// Regression: A cosigner's key or fingerprint is worked out wrongly from a phrase other than the test phrase, or a change address is taken from the receive chain.
/// Owner: domain
#[test]
fn the_cosigner_keys_and_a_change_address_are_those_other_implementations_give() {
    let c = Compute::unchecked();
    let v = vectors("compare.json");
    let m = master(text(&v, "phrase"));
    let account = m.account_xpub(&c, ScriptType::NativeSegwit, 0).unwrap();
    assert_eq!(
        account.address(true, 7).unwrap().to_string(),
        text(&v, "bip84_change_7")
    );
    let cosigners = v["cosigners"].as_array().expect("cosigners");
    assert_eq!(cosigners.len(), 3);
    let mut keys = Vec::new();
    for cosigner in cosigners {
        let k = master(text(cosigner, "phrase"));
        let x = k
            .multisig_account_xpub(&c, MultisigScriptType::NativeSegwit, 0)
            .unwrap();
        assert_eq!(
            x.master_fingerprint().to_string(),
            text(cosigner, "fingerprint")
        );
        assert_eq!(x.xpub().to_string(), text(cosigner, "xpub"));
        keys.push(format!(
            "[{}/{}]{}/<0;1>/*",
            x.master_fingerprint(),
            x.path().to_string().replace('\'', "h"),
            x.xpub()
        ));
    }
    // The three keys, at their origins, are the wallet the Compare is held to.
    assert_eq!(
        format!("wsh(sortedmulti(2,{}))", keys.join(",")),
        text(&v, "wallet").split('#').next().unwrap()
    );
}
