//! The network rule of the test kit's sticks: testnet unless another network is asked, a Mainnet
//! stick made on Mainnet throughout, and an unknown network refused before anything is written.

use std::process::Command;

use faraday_bip::keys::Network;
use faraday_testkit_sticks::{UnknownNetwork, network, test_stick};

fn holds(files: &[(String, Vec<u8>)], text: &str) -> bool {
    files
        .iter()
        .any(|(_, b)| b.windows(text.len()).any(|w| w == text.as_bytes()))
}

/// Invariant: With no network asked the sticks are made on testnet, and a network is used only when it is named.
/// Regression: The default turns to Mainnet, and a tour or a test reads Mainnet keys from a stick it took for a test one.
/// Owner: domain
#[test]
fn the_sticks_are_on_testnet_unless_another_network_is_asked() {
    assert_eq!(network(None), Ok(Network::Testnet));
    assert_eq!(network(Some("testnet")), Ok(Network::Testnet));
    assert_eq!(network(Some("mainnet")), Ok(Network::Mainnet));
    let files = test_stick(Network::Testnet).expect("the test stick");
    assert!(holds(&files, "tpubD"), "no tpub on the testnet stick");
    assert!(
        holds(&files, "/48h/1h/0h/2h]"),
        "no coin type 1 path on the testnet stick"
    );
    assert!(!holds(&files, "xpub6"), "an xpub on the testnet stick");
}

/// Invariant: A stick made for Mainnet holds the test wallets at coin type 0 with xpubs, and no testnet key.
/// Regression: Asking for Mainnet changes the label and keeps testnet keys, so the Mainnet tour reads a testnet stick.
/// Owner: domain
#[test]
fn a_mainnet_stick_has_xpubs_at_coin_type_zero() {
    let files = test_stick(Network::Mainnet).expect("the Mainnet stick");
    assert!(holds(&files, "xpub6"), "no xpub on the Mainnet stick");
    assert!(
        holds(&files, "/48h/0h/0h/2h]"),
        "no coin type 0 path on the Mainnet stick"
    );
    assert!(!holds(&files, "tpubD"), "a tpub on the Mainnet stick");
}

/// Invariant: A network name the test kit does not know is refused, by the library and by the program with exit code 2.
/// Regression: A mistyped name falls back to a network nobody chose, and the stick is written anyway.
/// Owner: domain
#[test]
fn an_unknown_network_is_refused() {
    assert_eq!(
        network(Some("moon")),
        Err(UnknownNetwork(String::from("moon")))
    );
    let out = Command::new(env!("CARGO_BIN_EXE_faraday-testkit-sticks"))
        .args(["--network", "moon", "unused"])
        .output()
        .expect("faraday-testkit-sticks runs");
    assert_eq!(out.status.code(), Some(2));
}
