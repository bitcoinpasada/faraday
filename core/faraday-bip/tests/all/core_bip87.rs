//! BIP-87's multisig path (`tools/vectors/bip87/`), read from the BIP's
//! text: the BIP carries no test vectors, only the path levels.

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_bip::keys::{MasterKey, MultisigScriptType, Network};
use faraday_crypto::work::Compute;

const BIP: &str = include_str!("../../../../tools/vectors/bip87/bip-0087.mediawiki");

/// The `<code>` value that follows `after` in the BIP's text.
fn code_after<'a>(after: &str) -> &'a str {
    let at = BIP
        .find(after)
        .unwrap_or_else(|| panic!("`{after}` in BIP-87"));
    let rest = &BIP[at + after.len()..];
    let from = rest.find("<code>").expect("a code value") + "<code>".len();
    let len = rest[from..].find("</code>").expect("its end");
    &rest[from..from + len]
}

/// Invariant: A multisig account at BIP-87's path has the purpose, the coin type of its network and the account number the BIP states, and no script level.
/// Regression: The script level of BIP-48 left in a BIP-87 path, or a testnet account at the mainnet coin type.
/// Owner: domain
#[test]
fn a_bip_87_account_path_is_the_one_the_bip_states() {
    let purpose = code_after("Purpose is a constant set to");
    let mainnet = code_after("Coin type");
    let testnets = code_after("for mainnet and");
    let first = code_after("Accounts are numbered from index");
    assert!(BIP.contains("(testnet, regtest, and signet)"));
    let c = Compute::unchecked();
    let mnemonic = Mnemonic::parse(
        &c,
        Language::English,
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
    )
    .unwrap();
    let seed = mnemonic.to_seed(&c, b"").unwrap();
    for (network, coin) in [
        (Network::Mainnet, mainnet),
        (Network::Testnet, testnets),
        (Network::Signet, testnets),
        (Network::Regtest, testnets),
    ] {
        let master = MasterKey::from_seed(&c, &seed, network);
        for account in [first.parse::<u32>().unwrap(), 1, 7] {
            let want = format!("m/{purpose}/{coin}'/{account}'");
            let got = master
                .multisig_account_path_at(MultisigScriptType::NativeSegwit, account, true)
                .unwrap();
            assert_eq!(
                format!("m/{got:#}").replace("m//", "m/"),
                want,
                "{network:?}"
            );
        }
    }
}
