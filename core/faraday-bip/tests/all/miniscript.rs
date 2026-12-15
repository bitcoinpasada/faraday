//! Miniscript and taproot-tree wallets: the addresses they pay to, the
//! ways they can be spent, and the forms they are written in.
//!
//! Addresses are checked against `miniscript` used directly, which is
//! the second implementation the review of an address needs, and against
//! the addresses recorded in `tools/vectors/psbt/README.md`, which
//! Bitcoin Core's `deriveaddresses` produced.

use std::str::FromStr;

use faraday_bip::keys::{Network, ScriptType};
use faraday_bip::miniscript::Descriptor;
use faraday_bip::miniscript::descriptor::DescriptorPublicKey;
use faraday_bip::policy::{Error, MiniscriptKind, Template, WalletPolicy};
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

/// The address a wallet pays to is the address `miniscript` derives from
/// the same descriptor, on both chains and at more than one index.
fn matches_miniscript(policy: &WalletPolicy, network: Network) {
    let c = Compute::unchecked();
    let descriptor = Descriptor::<DescriptorPublicKey>::from_str(&policy.to_descriptor())
        .expect("the wallet's own descriptor");
    let chains = descriptor
        .into_single_descriptors()
        .expect("a receive chain and a change chain");
    let secp = bitcoin::secp256k1::Secp256k1::verification_only();
    for (chain, descriptor) in chains.iter().enumerate() {
        for index in [0u32, 1, 7] {
            let theirs = descriptor
                .clone()
                .at_derivation_index(index)
                .expect("index")
                .derived_descriptor(&secp)
                .expect("derivation")
                .address(bitcoin::Network::from(network))
                .expect("an address");
            let ours = policy
                .address_at(&c, network, chain == 1, index)
                .expect("an address");
            assert_eq!(ours, theirs, "chain {chain} index {index}");
        }
    }
}

/// The Liana-shaped wallet: one key spends now, the other spends alone
/// after a year of blocks.
#[test]
fn a_wsh_miniscript_wallet_names_its_two_spend_paths() {
    let c = Compute::unchecked();
    let policy = WalletPolicy::parse_any(&c, LIANA).expect("the fixture wallet");
    assert_eq!(
        policy.template(),
        Template::Miniscript {
            kind: MiniscriptKind::Wsh
        }
    );
    assert_eq!(policy.script_type(), ScriptType::NativeSegwit);
    assert_eq!(policy.quorum(), None);
    assert_eq!(policy.keys().len(), 2);
    assert_eq!(
        policy.spend_paths(),
        vec![path(&[0], &[]), path(&[1], &[Lock::Blocks(52_560)]),]
    );
    matches_miniscript(&policy, Network::Regtest);
}

/// The taproot tree: the key path first, then the leaf that waits and
/// the leaf that does not.
#[test]
fn a_taproot_tree_wallet_lists_the_key_path_before_its_leaves() {
    let c = Compute::unchecked();
    let policy = WalletPolicy::parse_any(&c, TREE).expect("the fixture wallet");
    assert_eq!(policy.template(), Template::Tree);
    assert_eq!(policy.script_type(), ScriptType::Taproot);
    assert_eq!(policy.keys().len(), 3);
    assert_eq!(
        policy.spend_paths(),
        vec![
            path(&[0], &[]),
            path(&[1], &[Lock::Blocks(4_320)]),
            path(&[2], &[]),
        ]
    );
    matches_miniscript(&policy, Network::Regtest);
}

/// The addresses Bitcoin Core's `deriveaddresses` gives for the same two
/// descriptors, recorded in `tools/vectors/psbt/README.md`.
#[test]
fn the_fixture_wallets_pay_the_addresses_bitcoin_core_derives() {
    let c = Compute::unchecked();
    const CASES: &[(&str, &[(&str, &str)])] = &[
        (
            LIANA,
            &[
                (
                    "bcrt1qcn77knrrdsk3wpjmndhe4xuntfqq3ft7xtr0yu23grfeqgsxkn2qjk0fz5",
                    "bcrt1q5kpvx7hd28xgmxq2rv5cvvwu2dtm5qfhxzsdg7300jjy3r694r2qn045yn",
                ),
                (
                    "bcrt1qk93r8dd9jsf9ev4lzdzknj49se3fkmq9hju0tx8mwuhchfahn28q0l7hyz",
                    "bcrt1qemhk2n6cfm5w9xqhuzp94wgwprclmwvkk2ex9fksr55chlmjnugq083cg5",
                ),
            ],
        ),
        (
            TREE,
            &[
                (
                    "bcrt1p0sf2utyzdhg8gcek3zjrh638jyns5dnfk0g6l25a9aem2v9lwjhqm20kl5",
                    "bcrt1pw60dya6xsx3y3xh35xu5r3xzdyh2j942kaz9gg8qtfhg7dz7t0usv0ge4q",
                ),
                (
                    "bcrt1pn4y4wpq7zdvjq8kyy5r6mfkckxkdvtwqcunp2mh80mqf4x47qu2q7gaumk",
                    "bcrt1pnxumakwwk2yr6ejukntjxkf00ap8e06t6axel3jlsqjng9l9yuqqncymvc",
                ),
            ],
        ),
    ];
    for (text, addresses) in CASES {
        let policy = WalletPolicy::parse_any(&c, text).expect("the fixture wallet");
        for (index, (receive, change)) in addresses.iter().enumerate() {
            let index = index as u32;
            assert_eq!(
                policy
                    .address_at(&c, Network::Regtest, false, index)
                    .expect("an address")
                    .to_string(),
                *receive
            );
            assert_eq!(
                policy
                    .address_at(&c, Network::Regtest, true, index)
                    .expect("an address")
                    .to_string(),
                *change
            );
        }
    }
}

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
        // The checksum this crate computes is the one `miniscript`
        // computes for the same descriptor.
        assert_eq!(
            faraday_bip::miniscript::descriptor::checksum::desc_checksum(&policy.to_descriptor())
                .expect("a descriptor"),
            policy.checksum()
        );
        // `miniscript` writes a hardened step `'`, with the checksum of
        // that text: it is the same wallet.
        let theirs = Descriptor::<DescriptorPublicKey>::from_str(&policy.to_descriptor())
            .expect("a descriptor")
            .to_string();
        assert_eq!(WalletPolicy::parse_any(&c, &theirs).unwrap(), policy);
    }
}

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

/// Invariant: A miniscript wallet whose script is not sane (a spend that needs no signature, mixed delays in one branch, a key named twice) is refused, in wsh and in a taproot leaf.
/// Regression: A miniscript wallet that is not sane is read and signed for, where Bitcoin Core refuses it (main 683e73f9e).
/// Owner: domain
/// A miniscript wallet whose script is not sane is refused, as Bitcoin
/// Core refuses it: one with a spend that needs no signature, one with a
/// block delay and a time delay in one branch, in `wsh` and in a taproot
/// leaf, and one that names a key twice.
#[test]
fn a_miniscript_that_is_not_sane_is_refused() {
    let c = Compute::unchecked();
    let (_, keys) = LIANA.split_once('\n').expect("a template line");
    let (_, tree_keys) = TREE.split_once('\n').expect("a template line");
    for (template, keys) in [
        ("wsh(or_d(pk(@0/**),or_d(pk(@1/**),older(52560))))", keys),
        (
            "wsh(or_d(pk(@0/**),and_v(v:pkh(@1/**),and_v(v:older(52560),older(4194305)))))",
            keys,
        ),
        (
            "tr(@0/**,{or_d(pk(@1/**),older(4320)),pk(@2/**)})",
            tree_keys,
        ),
        (
            "wsh(or_d(multi(2,@0/**,@1/**,@2/**),and_v(v:pkh(@2/**),older(1008))))",
            tree_keys,
        ),
    ] {
        let text = format!("{template}\n{keys}");
        assert_eq!(
            WalletPolicy::parse_any(&c, &text),
            Err(Error::Template),
            "{template}"
        );
    }
    assert!(WalletPolicy::parse_any(&c, LIANA).is_ok());
    assert!(WalletPolicy::parse_any(&c, TREE).is_ok());
}

/// A threshold with a recovery leaf: every combination of keys that
/// satisfies the threshold is one line, and the recovery path is another.
#[test]
fn a_threshold_lists_every_combination_that_satisfies_it() {
    let c = Compute::unchecked();
    let mut keys: Vec<String> = WalletPolicy::parse_any(&c, TREE)
        .expect("the fixture wallet")
        .keys()
        .iter()
        .map(|k| String::from(&*k.key_text()))
        .collect();
    // The recovery key is a fourth key: a miniscript that names one key
    // twice is not sane, and is refused.
    keys.push(
        WalletPolicy::parse_any(&c, LIANA)
            .expect("the fixture wallet")
            .keys()[1]
            .key_text()
            .as_str()
            .into(),
    );
    let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    let policy = WalletPolicy::from_parts(
        &c,
        "wsh(or_d(multi(2,@0/**,@1/**,@2/**),and_v(v:pkh(@3/**),older(1008))))",
        &refs,
    )
    .expect("a 2-of-3 with a recovery leaf");
    assert_eq!(
        policy.spend_paths(),
        vec![
            path(&[0, 1], &[]),
            path(&[0, 2], &[]),
            path(&[1, 2], &[]),
            path(&[3], &[Lock::Blocks(1_008)]),
        ]
    );
}

/// `after()` above 500 000 000 is a time, below it a height.
#[test]
fn an_absolute_locktime_is_a_height_or_a_time() {
    let c = Compute::unchecked();
    let policy = WalletPolicy::parse_any(&c, LIANA).expect("the fixture wallet");
    let keys: Vec<String> = policy
        .keys()
        .iter()
        .map(|k| String::from(&*k.key_text()))
        .collect();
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
