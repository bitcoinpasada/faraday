//! The accounts of the "abandon … about" mnemonic: their descriptors
//! against miniscript, their SLIP-132 keys read back, and the secret key
//! types' traits.

use std::str::FromStr;

use faraday_bip::account::AccountXpub;
use faraday_bip::bip39::{Language, Mnemonic};
use faraday_bip::keys::{Fingerprint, MasterKey, Network, ScriptType};
use faraday_bip::miniscript::Descriptor;
use faraday_bip::miniscript::descriptor::DescriptorPublicKey;
use faraday_bip::slip132;
use faraday_crypto::work::Compute;

const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn master(network: Network) -> MasterKey {
    let c = Compute::unchecked();
    let m = Mnemonic::parse(&c, Language::English, ABANDON).unwrap();
    MasterKey::from_seed(&c, &m.to_seed(&c, b"").unwrap(), network)
}

/// Invariant: Each script type's account descriptor pays the account's own receive and change addresses, as miniscript derives them from it.
/// Regression: An arm of the account descriptor's match writes another script's wrapper, so a watch-only wallet set up from it watches other addresses.
/// Owner: domain
#[test]
fn every_accounts_descriptor_pays_the_accounts_own_addresses() {
    let c = Compute::unchecked();
    let m = master(Network::Mainnet);
    let secp = bitcoin::secp256k1::Secp256k1::verification_only();
    for script_type in ScriptType::ALL {
        let account = m.account_xpub(&c, script_type, 0).unwrap();
        let descriptor = Descriptor::<DescriptorPublicKey>::from_str(&account.descriptor())
            .unwrap_or_else(|e| panic!("{script_type}: {e}"));
        let chains = descriptor
            .into_single_descriptors()
            .expect("a receive chain and a change chain");
        assert_eq!(chains.len(), 2, "{script_type}");
        for (chain, single) in chains.iter().enumerate() {
            for index in [0u32, 1] {
                let theirs = single
                    .clone()
                    .at_derivation_index(index)
                    .expect("index")
                    .derived_descriptor(&secp)
                    .expect("derivation")
                    .address(bitcoin::Network::Bitcoin)
                    .expect("an address");
                assert_eq!(
                    account.address(chain == 1, index).unwrap(),
                    theirs,
                    "{script_type} chain {chain} index {index}"
                );
            }
        }
    }
}

/// Invariant: Every account key Faraday writes in its SLIP-132 form, for every script type and network, reads back as the same key and the script its version names.
/// Regression: An entry of the writer's version table disagrees with the reader's, so a key Faraday exports reads as another script or not at all.
/// Owner: domain
#[test]
fn slip132_round_trip_all_types_and_networks() {
    let c = Compute::unchecked();
    for network in Network::ALL {
        let m = master(network);
        for script_type in ScriptType::ALL {
            let account = m.account_xpub(&c, script_type, 3).unwrap();
            let (decoded, decoded_type) = slip132::decode_xpub(&account.slip132_string())
                .unwrap_or_else(|e| panic!("{script_type} on {network}: {e:?}"));
            assert_eq!(&decoded, account.xpub(), "{script_type} on {network}");
            // BIP-86 has no version of its own: its key is written as BIP-32's.
            let expected_type = match script_type {
                ScriptType::Taproot => ScriptType::Legacy,
                other => other,
            };
            assert_eq!(decoded_type, expected_type, "{script_type} on {network}");
        }
    }
}

/// `MasterKey` and `DerivedKey` must not implement `Debug`, `Clone` or
/// `Display`; `AccountXpub` may. Checked with the inherent-shadows-trait
/// trick: the inherent `IMPLS` is chosen only when its bound holds.
mod no_leaky_traits {
    use core::fmt::{Debug, Display};
    use core::marker::PhantomData;

    pub trait DoesNotImpl {
        const IMPLS: bool = false;
    }
    impl<T> DoesNotImpl for T {}

    pub struct IsDebug<T>(PhantomData<T>);
    impl<T: Debug> IsDebug<T> {
        pub const IMPLS: bool = true;
    }
    pub struct IsClone<T>(PhantomData<T>);
    impl<T: Clone> IsClone<T> {
        pub const IMPLS: bool = true;
    }
    pub struct IsDisplay<T>(PhantomData<T>);
    impl<T: Display> IsDisplay<T> {
        pub const IMPLS: bool = true;
    }
}

/// Invariant: A master or derived private key implements none of Debug, Clone or Display, so it is never printed or copied.
/// Regression: A hand-written impl Debug or Clone is added to MasterKey or DerivedKey, which the secret-types lint (derives and Display only) does not see.
/// Owner: domain
#[test]
// The probes resolve at compile time; asserting on them is the point.
#[allow(
    clippy::assertions_on_constants,
    reason = "the assertion pins a constant on purpose"
)]
fn secret_key_types_have_no_debug_clone_or_display() {
    use faraday_bip::keys::DerivedKey;
    use no_leaky_traits::{DoesNotImpl, IsClone, IsDebug, IsDisplay};

    // Sanity: the probe reports true for a type that does implement.
    assert!(<IsDebug<AccountXpub>>::IMPLS);
    assert!(<IsClone<AccountXpub>>::IMPLS);
    assert!(<IsDisplay<Fingerprint>>::IMPLS);
    assert!(!<IsDisplay<AccountXpub>>::IMPLS);

    assert!(!<IsDebug<MasterKey>>::IMPLS);
    assert!(!<IsClone<MasterKey>>::IMPLS);
    assert!(!<IsDisplay<MasterKey>>::IMPLS);
    assert!(!<IsDebug<DerivedKey>>::IMPLS);
    assert!(!<IsClone<DerivedKey>>::IMPLS);
    assert!(!<IsDisplay<DerivedKey>>::IMPLS);
}
