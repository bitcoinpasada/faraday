//! The mutation sweep of the crate's one parser on the fuzz targets' list (07 §7.4): an
//! extended private key or a hex master seed taken in as text, read as its fuzz target
//! (`keys_xprv`) reads it, its origin checks included. Seeded with BIP 32's vector 1, as the
//! target's corpus is.

use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;
use faraday_keys::Keys;
use faraday_keys::xprv::{XprvError, XprvRefusal, parse_hex_seed};
use faraday_test_support::sweep;

/// BIP 32's vector 1: its master xprv, that key under its own origin, and its seed in hex.
const MASTER: &[u8] = b"xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
const WITH_ORIGIN: &[u8] = b"[3442193e]xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
const SEED: &[u8] = b"000102030405060708090a0b0c0d0e0f";

/// Invariant: No damaged extended private key or hex seed makes the key reader panic or hang, and a key it reads is held while one it refuses leaves none, on either network.
/// Regression: A length read from a damaged key indexes past its end, or a refused key is left in the session.
/// Owner: domain
#[test]
fn hostile_keys_xprv() {
    sweep("keys_xprv", &[MASTER, WITH_ORIGIN, SEED], |bytes| {
        let Ok(text) = core::str::from_utf8(bytes) else {
            return;
        };
        let c = Compute::unchecked();
        for network in [Network::Mainnet, Network::Testnet] {
            let mut keys = Keys::on(network, true);
            let read = keys.add_xprv(&c, text, "");
            assert_eq!(keys.is_empty(), read.is_err());
            if let Ok(fp) = read
                && !text.trim().starts_with('[')
            {
                let [a, b, c1, d] = fp.0;
                let own = format!("[{a:02x}{b:02x}{c1:02x}{d:02x}]{text}");
                let other = format!("[{:02x}{b:02x}{c1:02x}{d:02x}]{text}", a ^ 1);
                let path = format!("[{a:02x}{b:02x}{c1:02x}{d:02x}/0h]{text}");
                assert!(Keys::on(network, true).add_xprv(&c, &own, "").is_ok());
                assert!(matches!(
                    Keys::on(network, true).add_xprv(&c, &other, ""),
                    Err(XprvError::Read(XprvRefusal::OriginDiffers { .. }))
                ));
                assert!(matches!(
                    Keys::on(network, true).add_xprv(&c, &path, ""),
                    Err(XprvError::Read(XprvRefusal::OriginPath))
                ));
            }
        }
        if let Ok(seed) = parse_hex_seed(text) {
            assert!((16..=64).contains(&seed.len()));
            let _ = Keys::on(Network::Mainnet, true).add_seed(&c, &seed, "");
        }
    });
}
