//! Miniscript and taproot-tree wallets: the forms they are written in,
//! the keys they need and the waits their ways to spend impose.

use faraday_bip::policy::{Error, WalletPolicy};
use faraday_bip::spend::{Lock, SpendPath};
use faraday_crypto::work::Compute;

/// The two fixture wallets, as `tools/vectors/psbt/` holds them.
const LIANA: &str = include_str!("../../../../tools/vectors/psbt/wallet-liana.policy");
const TREE: &str = include_str!("../../../../tools/vectors/psbt/wallet-tree.policy");

fn path(keys: &[usize], locks: &[Lock]) -> SpendPath {
    SpendPath {
        keys: keys.to_vec(),
        locks: locks.to_vec(),
    }
}

/// The Liana fixture's two keys, as texts for [`WalletPolicy::from_parts`].
fn liana_keys() -> Vec<String> {
    let c = Compute::unchecked();
    WalletPolicy::parse_any(&c, LIANA)
        .expect("the fixture wallet")
        .keys()
        .iter()
        .map(|k| String::from(&*k.key_text()))
        .collect()
}

/// Invariant: A miniscript or taproot-tree wallet is written back in the two-part form it was read in, and its descriptor form reads as the same wallet.
/// Regression: The template written for a script wallet loses or renumbers a placeholder, or its descriptor reads as another wallet, so an exported policy is not the one imported.
/// Owner: domain
/// Both forms of one miniscript wallet are one wallet: the two-part
/// policy the fixture holds, and the descriptor with its checksum.
#[test]
fn a_miniscript_wallet_reads_the_same_from_both_forms() {
    let c = Compute::unchecked();
    for text in [LIANA, TREE] {
        let policy = WalletPolicy::parse_any(&c, text).expect("the fixture wallet");
        assert_eq!(format!("{}\n", &*policy.to_text()), *text);
        let descriptor = policy.to_descriptor_checksummed();
        assert_eq!(WalletPolicy::parse_any(&c, &descriptor).unwrap(), policy);
    }
}

/// Invariant: A miniscript wallet whose key has a receive chain and no change chain is refused.
/// Regression: The two-chain rule is applied to the named templates only, so a miniscript wallet whose change could never be verified is read.
/// Owner: domain
/// A key with a receive chain and nothing else is not a wallet: its
/// change could never be verified.
#[test]
fn a_miniscript_key_without_both_chains_is_refused() {
    let c = Compute::unchecked();
    let policy = WalletPolicy::parse_any(&c, LIANA).expect("the fixture wallet");
    let one_chain = policy.to_descriptor().replace("/<0;1>/*", "/0/*");
    assert_eq!(
        WalletPolicy::from_descriptor(&c, &one_chain),
        Err(Error::Derivation)
    );
}

/// Invariant: An absolute wait below 500 000 000 is a block height and one above it is a time.
/// Regression: The height and time arms are swapped or merged, so a wait of a date reads as a block height.
/// Owner: domain
/// `after()` above 500 000 000 is a time, below it a height.
#[test]
fn an_absolute_locktime_is_a_height_or_a_time() {
    let c = Compute::unchecked();
    let keys = liana_keys();
    let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    for (template, lock) in [
        (
            "wsh(or_d(pk(@0/**),and_v(v:pkh(@1/**),after(800000))))",
            Lock::Height(800_000),
        ),
        (
            "wsh(or_d(pk(@0/**),and_v(v:pkh(@1/**),after(1789000000))))",
            Lock::Time(1_789_000_000),
        ),
    ] {
        let policy = WalletPolicy::from_parts(&c, template, &refs).expect(template);
        assert_eq!(
            policy.spend_paths(),
            vec![path(&[0], &[]), path(&[1], &[lock])]
        );
    }
}

/// Invariant: A relative wait written with `older()`'s time flag is that many units of 512 seconds, not blocks.
/// Regression: The time flag is ignored, or kept in the count, so a wait of a day reads as blocks or as millions of units.
/// Owner: domain
/// `older(4194474)` is the time flag (bit 22) and 170 units: about a day.
#[test]
fn a_relative_time_wait_is_counted_in_its_own_units() {
    let c = Compute::unchecked();
    let keys = liana_keys();
    let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    let template = "wsh(or_d(pk(@0/**),and_v(v:pkh(@1/**),older(4194474))))";
    let policy = WalletPolicy::from_parts(&c, template, &refs).expect(template);
    assert_eq!(
        policy.spend_paths(),
        vec![path(&[0], &[]), path(&[1], &[Lock::Intervals(170)])]
    );
}
