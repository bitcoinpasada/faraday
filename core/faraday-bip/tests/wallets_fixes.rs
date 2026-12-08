//! Which wallet a description is, and which wallets no device can sign for, as the session reads
//! them from `faraday_bip::policy`: rules restored by fixes on `main`
//! (`docs/migration/inventory/features/wallets.md`).
#![allow(
    clippy::disallowed_methods,
    reason = "tests mint their own work token; library code does not"
)]

use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;

/// Two multisig account keys of two seeds, with their origins.
const A: &str = "[6738736c/48'/0'/0'/2']xpub6FC1fXFP1GXLX5TKtcjHGT4q89SDRehkQLtbKJ2PzWcvbBHtyDsJPLtpLtkGqYNYZdVVAjRQ5kug9CsapegmmeRutpP7PW4u4wVF9JfkDhw";
const B: &str = "[b2b1f0cf/48'/0'/0'/2']xpub6EWhjpPa6FqrcaPBuGBZRJVjzGJ1ZsMygRF26RwN932Vfkn1gyCiTbECVitBjRCkexEvetLdiqzTcYimmzYxyR1BZ79KNevgt61PDcukmC7";

/// BIP 390's two MuSig2 participants, with origins under two seeds.
const MUSIG_A: &str = "[6738736c/86'/0'/0']xpub6ERApfZwUNrhLCkDtcHTcxd75RbzS1ed54G1LkBUHQVHQKqhMkhgbmJbZRkrgZw4koxb5JaHWkY4ALHY2grBGRjaDMzQLcgJvLJuZZvRcEL";
const MUSIG_B: &str = "[b2b1f0cf/86'/0'/0']xpub68NZiKmJWnxxS6aaHmn81bvJeTESw724CRDs6HbuccFQN9Ku14VQrADWgqbhhTHBaohPX4CjNLf9fq9MYo6oDaPPLPxSb7gwQN3ih19Zm4Y";
/// The second participant's key as a second account of the first participant's seed.
const MUSIG_B_OF_A: &str = "[6738736c/86'/0'/1']xpub68NZiKmJWnxxS6aaHmn81bvJeTESw724CRDs6HbuccFQN9Ku14VQrADWgqbhhTHBaohPX4CjNLf9fq9MYo6oDaPPLPxSb7gwQN3ih19Zm4Y";

fn wallet(template: &str, keys: &[&str]) -> WalletPolicy {
    WalletPolicy::from_parts(&Compute::unchecked(), template, keys).expect("the wallet reads")
}

/// Invariant: A sortedmulti wallet is one wallet whichever order its keys are written in, and a multi wallet with its keys in another order is another wallet.
/// Regression: The wallet comparison keeps a sortedmulti's keys in the order written, so Caravan's file and Coldcard's file for one wallet count as two wallets (main e45fa284d)
/// Owner: domain
#[test]
fn a_sortedmulti_wallet_is_one_wallet_in_either_key_order() {
    let sorted = "wsh(sortedmulti(2,@0/**,@1/**))";
    assert_eq!(
        wallet(sorted, &[A, B]).same_text(),
        wallet(sorted, &[B, A]).same_text()
    );
    let ordered = "wsh(multi(2,@0/**,@1/**))";
    assert_ne!(
        wallet(ordered, &[A, B]).same_text(),
        wallet(ordered, &[B, A]).same_text()
    );
}

/// Invariant: A MuSig2 wallet two of whose keys come from one seed is marked as one this device cannot sign for, and the same wallet over two seeds is not.
/// Regression: The one-seed check compares the keys themselves rather than their master fingerprints, so a MuSig2 wallet over two accounts of one seed is added and can never sign (main 7fcae04a9)
/// Owner: domain
#[test]
fn a_musig_wallet_of_two_keys_from_one_seed_is_marked_as_such() {
    let template = "tr(musig(@0,@1)/**)";
    assert!(!wallet(template, &[MUSIG_A, MUSIG_B]).musig_one_seed());
    assert!(wallet(template, &[MUSIG_A, MUSIG_B_OF_A]).musig_one_seed());
}
