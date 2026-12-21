//! The published address, descriptor-checksum and account vectors
//! (`tools/vectors/addresses/`): BIP-173 and BIP-350's segwit addresses,
//! BIP-380's checksum cases, and BIP-49, BIP-84 and BIP-86's test accounts.

use faraday_bip::address;
use faraday_bip::bip39::{Language, Mnemonic};
use faraday_bip::descriptor::{descriptor_checksum, verify_checksum};
use faraday_bip::keys::{MasterKey, Network, ScriptType};
use faraday_crypto::work::Compute;
use serde_json::Value;

const VECTORS: &str = include_str!("../../../../tools/vectors/addresses/vectors.json");

fn vectors() -> Value {
    serde_json::from_str(VECTORS).expect("the vector file")
}

fn list<'a>(v: &'a Value, name: &str) -> &'a Vec<Value> {
    let list = v[name].as_array().expect("a list");
    assert!(!list.is_empty(), "{name} is empty");
    list
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_else(|| panic!("{key} in {v}"))
}

const ALL: [Network; 4] = [
    Network::Mainnet,
    Network::Testnet,
    Network::Signet,
    Network::Regtest,
];

/// Invariant: Each valid segwit address of BIP-173 and BIP-350 reads on its network as the output script the BIP lists, and each invalid one is refused on every network.
/// Regression: A bech32 or bech32m checksum, a witness version or a program length accepted that the BIPs refuse, or a valid address read as another script.
/// Owner: domain
#[test]
fn segwit_addresses_read_as_bip_173_and_bip_350_say() {
    let v = vectors();
    for case in list(&v, "segwit_valid") {
        let (addr, script) = (text(case, "address"), text(case, "script"));
        let lower = addr.to_ascii_lowercase();
        let network = if lower.starts_with("bc1") {
            Network::Mainnet
        } else if lower.starts_with("tb1") {
            Network::Testnet
        } else {
            panic!("{addr}: a prefix the vectors do not name");
        };
        let got = address::parse(addr, network).unwrap_or_else(|e| panic!("{addr}: {e:?}"));
        let hex: String = got
            .script_pubkey()
            .as_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(hex, script, "{addr}");
    }
    for case in list(&v, "segwit_invalid") {
        let addr = text(case, "address");
        for network in ALL {
            assert!(
                address::parse(addr, network).is_err(),
                "{addr} ({}) on {network:?}",
                text(case, "reason")
            );
        }
    }
}

/// Invariant: A descriptor checksum is computed and checked as BIP-380's cases say: the valid one holds, and a missing, short, long, wrong or misspelt one does not.
/// Regression: A checksum accepted with a character wrong, missing or added, or one computed over a payload with characters outside the descriptor set.
/// Owner: domain
#[test]
fn descriptor_checksums_hold_as_bip_380_says() {
    let v = vectors();
    let mut valid = 0;
    for case in list(&v, "descriptor_checksums") {
        let (name, text) = (text(case, "name"), text(case, "text"));
        let holds = name == "Valid checksum";
        assert_eq!(verify_checksum(text), holds, "{name}: {text}");
        if holds {
            let (body, sum) = text.split_once('#').expect("a checksum");
            assert_eq!(
                descriptor_checksum(body).expect("a checksum"),
                sum.as_bytes()
            );
            valid += 1;
        }
        if name == "Invalid characters in payload" {
            let (body, _) = text.split_once('#').expect("a checksum");
            assert!(descriptor_checksum(body).is_none(), "{name}");
        }
    }
    assert_eq!(valid, 1, "BIP-380 lists one valid checksum");
}

/// Invariant: The test seed's BIP-49, BIP-84 and BIP-86 account 0 has the extended public key (SLIP-132 where the BIP uses it) and the receive and change addresses the BIPs list.
/// Regression: A derivation path, a script type or an address encoding off by one for one purpose.
/// Owner: domain
#[test]
fn bip_49_84_86_accounts_derive_as_the_bips_list_them() {
    let v = vectors();
    let c = Compute::unchecked();
    let mut addresses = 0;
    for case in list(&v, "accounts") {
        let script = match case["purpose"].as_u64().expect("a purpose") {
            49 => ScriptType::NestedSegwit,
            84 => ScriptType::NativeSegwit,
            86 => ScriptType::Taproot,
            other => panic!("purpose {other}: not read here"),
        };
        let network = match text(case, "network") {
            "mainnet" => Network::Mainnet,
            "testnet" => Network::Testnet,
            other => panic!("network {other}: not read here"),
        };
        let mnemonic = Mnemonic::parse(&c, Language::English, text(case, "mnemonic")).unwrap();
        let master = MasterKey::from_seed(&c, &mnemonic.to_seed(&c, b"").unwrap(), network);
        let account = master.account_xpub(&c, script, 0).unwrap();
        assert_eq!(account.slip132_string().as_str(), text(case, "xpub"));
        for a in list(case, "addresses") {
            let change = a["change"].as_u64().expect("a chain") == 1;
            let index = a["index"].as_u64().expect("an index") as u32;
            assert_eq!(
                account.address(change, index).unwrap().to_string(),
                text(a, "address"),
                "purpose {} chain {change} index {index}",
                case["purpose"]
            );
            addresses += 1;
        }
    }
    assert!(addresses > 0);
}
