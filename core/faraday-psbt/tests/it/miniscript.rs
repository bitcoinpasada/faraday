//! A spend of a miniscript wallet: whose the change is, and what the
//! device will and will not do with the input.

use faraday_bip::keys::{MasterKey, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_bip::spend::{Lock, SpendPath};
use faraday_crypto::work::Compute;
use faraday_psbt::{
    Aux, Context, KeyRef, Nonce, OutputKind, Psbt, ScriptKind, SigKind, SpendRoute, WarningKind,
    Wrapper, finalize, inspect, sign,
};

const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const ZOO: &str = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
const LEGAL: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const NET: Network = Network::Regtest;

const LIANA_POLICY: &str = include_str!("../../../../tools/vectors/psbt/wallet-liana.policy");
const LIANA_PSBT: &str = include_str!("../../../../tools/vectors/psbt/wallet-liana.psbt");
const LIANA_RECOVERY_PSBT: &str =
    include_str!("../../../../tools/vectors/psbt/wallet-liana-recovery.psbt");
const TREE_POLICY: &str = include_str!("../../../../tools/vectors/psbt/wallet-tree.policy");
const TREE_PSBT: &str = include_str!("../../../../tools/vectors/psbt/wallet-tree.psbt");
const TREE_KEYPATH_PSBT: &str =
    include_str!("../../../../tools/vectors/psbt/wallet-tree-keypath.psbt");

fn path(keys: &[usize], locks: &[Lock]) -> SpendPath {
    SpendPath {
        keys: keys.to_vec(),
        locks: locks.to_vec(),
    }
}

fn master(words: &str) -> MasterKey {
    let c = Compute::unchecked();
    let m = faraday_bip::bip39::Mnemonic::parse(&c, faraday_bip::bip39::Language::English, words)
        .expect("fixed mnemonic");
    MasterKey::from_seed(&c, &m.to_seed(&c, b"").expect("empty passphrase"), NET)
}

/// Invariant: A miniscript wallet's change is verified by deriving the wallet's own script at the index its origins name, and is only claimed while the wallet is not in use.
/// Regression: Miniscript change is accepted from the origins the coordinator states without deriving the wallet's script.
/// Owner: domain
/// The change of a miniscript wallet is verified the same way a
/// multisig wallet's is: by re-deriving the wallet's own script at the
/// index the key origins name. With the wallet not in use there is
/// nothing to re-derive from, so the same output is only claimed.
#[test]
fn the_change_of_a_miniscript_wallet_is_verified_while_it_is_in_use() {
    let c = Compute::unchecked();
    let psbt = Psbt::parse_base64(&c, LIANA_PSBT.trim()).expect("the fixture transaction");
    let policy = WalletPolicy::parse_any(&c, LIANA_POLICY).expect("the fixture wallet");
    let keys = [KeyRef::from_master(&c, &master(ABANDON), 0).expect("accounts")];

    let wallets = [policy];
    let insp = inspect(
        &c,
        &psbt,
        &Context {
            network: NET,
            keys: &keys,
            wallets: &wallets,
            musig_session: None,
        },
    );
    assert_eq!(
        insp.outputs[1].kind,
        OutputKind::WalletChange {
            wallet: 0,
            change: true,
            index: 0,
        }
    );
    assert_eq!(insp.change_total.to_sat(), 39_000);

    let insp = inspect(
        &c,
        &psbt,
        &Context {
            network: NET,
            keys: &keys,
            wallets: &[],
            musig_session: None,
        },
    );
    assert!(
        !insp.outputs[1].is_ours(),
        "with no wallet in use the change is a claim, not a fact"
    );
}

/// Invariant: A Liana spend down the primary key's way is signed by that key alone and comes out whole.
/// Regression: Completeness of a miniscript input asks for every key it names instead of one satisfied way.
/// Owner: domain
/// A Liana spend the first key can make on its own: `pk(A)` is one of
/// the script's two ways, the device signs it, and nothing else is
/// waited for, so the transaction comes out whole.
#[test]
fn the_liana_spend_completes_with_the_first_key_alone() {
    let c = Compute::unchecked();
    let mut psbt = Psbt::parse_base64(&c, LIANA_PSBT.trim()).expect("the fixture transaction");
    let policy = WalletPolicy::parse_any(&c, LIANA_POLICY).expect("the fixture wallet");
    let abandon = master(ABANDON);
    let keys = [KeyRef::from_master(&c, &abandon, 0).expect("accounts")];
    let wallets = [policy];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };

    let insp = inspect(&c, &psbt, &ctx);
    assert_eq!(
        insp.inputs[0].script_type,
        ScriptKind::Miniscript {
            wrapper: Wrapper::P2wsh
        }
    );
    assert_eq!(
        insp.inputs[0].spend_route,
        Some(SpendRoute::Script(path(&[0], &[]))),
        "the sequence arms no wait, so the first key's path is the one it takes"
    );

    let result = sign(
        &c,
        &mut psbt,
        &[&abandon],
        &[abandon.fingerprint()],
        &ctx,
        &[],
        Nonce::LowR,
        Aux::Deterministic,
        &mut None,
        Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
    )
    .expect("the input is ours to sign");
    assert_eq!(result.signed_inputs.len(), 1);
    assert_eq!(result.signed_inputs[0].kind, SigKind::Ecdsa);
    assert!(result.complete);

    let tx = finalize(&mut psbt)
        .expect("a satisfied script")
        .expect("every input final");
    assert_eq!(tx.input[0].witness.len(), 2, "the signature and the script");
}

/// Invariant: A Liana recovery spend naming only the recovery key's origin is not signed by the primary key and stays partial until the recovery key signs.
/// Regression: The primary key signs an input whose origins name only the recovery key, or the spend is reported whole without the recovery signature.
/// Owner: domain
/// The recovery spend is the same wallet down its other path. The
/// coordinator states only the recovery key's origin, so the first key
/// has nothing to sign and the transaction stays partial until the
/// recovery key is loaded.
#[test]
fn the_liana_recovery_spend_waits_for_the_recovery_key() {
    let c = Compute::unchecked();
    let policy = WalletPolicy::parse_any(&c, LIANA_POLICY).expect("the fixture wallet");
    let (abandon, zoo) = (master(ABANDON), master(ZOO));
    let wallets = [policy];

    let mut psbt =
        Psbt::parse_base64(&c, LIANA_RECOVERY_PSBT.trim()).expect("the fixture transaction");
    let alone = [KeyRef::from_master(&c, &abandon, 0).expect("accounts")];
    let ctx = Context {
        network: NET,
        keys: &alone,
        wallets: &wallets,
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert_eq!(
        insp.inputs[0].spend_route,
        Some(SpendRoute::Script(path(&[1], &[Lock::Blocks(52_560)]))),
        "the only key the transaction names is the recovery key"
    );
    assert!(
        insp.warnings
            .iter()
            .all(|w| !matches!(w.kind, WarningKind::TimelockNotMet { .. })),
        "the sequence is the one the path wants: {:?}",
        insp.warnings
    );
    // No key of ours is in the path, which is the danger the review
    // raises; no hold passes it, and the PSBT is left whole.
    let before = psbt.to_bytes();
    let err = sign(
        &c,
        &mut psbt,
        &[&abandon],
        &[abandon.fingerprint()],
        &ctx,
        &[],
        Nonce::LowR,
        Aux::Deterministic,
        &mut None,
        Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
    )
    .unwrap_err();
    assert_eq!(
        err,
        faraday_psbt::Error::Danger(vec![WarningKind::NoParticipatingKey])
    );
    assert_eq!(psbt.to_bytes(), before);

    let both = [
        KeyRef::from_master(&c, &abandon, 0).expect("accounts"),
        KeyRef::from_master(&c, &zoo, 0).expect("accounts"),
    ];
    let ctx = Context {
        network: NET,
        keys: &both,
        wallets: &wallets,
        musig_session: None,
    };
    let result = sign(
        &c,
        &mut psbt,
        &[&abandon, &zoo],
        &[abandon.fingerprint(), zoo.fingerprint()],
        &ctx,
        &[],
        Nonce::LowR,
        Aux::Deterministic,
        &mut None,
        Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
    )
    .expect("the recovery key is ours");
    assert_eq!(result.signed_inputs.len(), 1);
    assert!(result.complete);
    let tx = finalize(&mut psbt)
        .expect("a satisfied script")
        .expect("every input final");
    assert_eq!(tx.input[0].sequence.to_consensus_u32(), 52_560);
}

/// Invariant: A recovery spend whose sequence is below the path's wait, held by the recovery key alone, is blocked and nothing is signed.
/// Regression: The review reads the recovery path as open without comparing the sequence with the path's older.
/// Owner: domain
/// The same recovery spend with a sequence below the wait the path
/// imposes, held by the recovery key alone: no way it takes part in is
/// open, the chain would refuse whatever it signs, so the review blocks
/// it and nothing is signed (F136).
#[test]
fn a_recovery_spend_below_its_timelock_is_refused() {
    let c = Compute::unchecked();
    let policy = WalletPolicy::parse_any(&c, LIANA_POLICY).expect("the fixture wallet");
    let zoo = master(ZOO);
    let wallets = [policy];
    let mut psbt =
        Psbt::parse_base64(&c, LIANA_RECOVERY_PSBT.trim()).expect("the fixture transaction");
    psbt.inner_mut().unsigned_tx.input[0].sequence = bitcoin::Sequence::from_height(52_559);

    let keys = [KeyRef::from_master(&c, &zoo, 0).expect("accounts")];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(
        insp.warnings.iter().any(|w| w.kind
            == WarningKind::TimelockNotMet {
                path: path(&[1], &[Lock::Blocks(52_560)]),
                lock: Lock::Blocks(52_560),
            }),
        "{:?}",
        insp.warnings
    );
    assert!(insp.refuses());

    let err = sign(
        &c,
        &mut psbt,
        &[&zoo],
        &[zoo.fingerprint()],
        &ctx,
        &[],
        Nonce::LowR,
        Aux::Deterministic,
        &mut None,
        Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
    )
    .unwrap_err();
    assert!(
        matches!(&err, faraday_psbt::Error::Blocked(k)
            if k.iter().all(|k| matches!(k, WarningKind::TimelockNotMet { .. }))),
        "{err:?}"
    );
    assert!(psbt.inner().inputs[0].partial_sigs.is_empty());
}

/// Invariant: A timelocked path read from the PSBT is not refused while another way of the person's, with no wait, is open, and the recovery signature alone does not finish the spend.
/// Regression: The wait check refuses a spend as soon as one path's timelock is unmet, though another way the person holds is open.
/// Owner: domain
/// The same spend with the primary key loaded too: the PSBT names only
/// the recovery key, but the primary key's way, which waits for nothing,
/// is open, so the timelocked path read from the PSBT is not refused.
/// The recovery key signs, and its signature does not finish the spend.
#[test]
fn a_timelocked_path_is_not_refused_while_the_persons_other_way_is_open() {
    let c = Compute::unchecked();
    let policy = WalletPolicy::parse_any(&c, LIANA_POLICY).expect("the fixture wallet");
    let (abandon, zoo) = (master(ABANDON), master(ZOO));
    let wallets = [policy];
    let mut psbt =
        Psbt::parse_base64(&c, LIANA_RECOVERY_PSBT.trim()).expect("the fixture transaction");
    psbt.inner_mut().unsigned_tx.input[0].sequence = bitcoin::Sequence::from_height(52_559);
    let keys = [
        KeyRef::from_master(&c, &abandon, 0).expect("accounts"),
        KeyRef::from_master(&c, &zoo, 0).expect("accounts"),
    ];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(
        insp.warnings
            .iter()
            .all(|w| !matches!(w.kind, WarningKind::TimelockNotMet { .. })),
        "{:?}",
        insp.warnings
    );
    assert!(!insp.refuses(), "{:?}", insp.warnings);
    let result = sign(
        &c,
        &mut psbt,
        &[&abandon, &zoo],
        &[abandon.fingerprint(), zoo.fingerprint()],
        &ctx,
        &[],
        Nonce::LowR,
        Aux::Deterministic,
        &mut None,
        Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
    )
    .expect("the recovery key is ours");
    assert_eq!(result.signed_inputs.len(), 1);
    assert!(!result.complete, "the wait is not over");
}

/// Invariant: A taproot tree wallet spent by its key path gets one Schnorr signature by the internal key tweaked with the tree, in tap_key_sig.
/// Regression: The key-path signature is made with the untweaked internal key or tweaked without the tree's root.
/// Owner: domain
/// The tree wallet spent by its key path: one Schnorr signature over the
/// internal key tweaked by the tree, in `tap_key_sig`.
#[test]
fn the_tree_key_path_spend_signs_with_the_internal_key() {
    let c = Compute::unchecked();
    let mut psbt =
        Psbt::parse_base64(&c, TREE_KEYPATH_PSBT.trim()).expect("the fixture transaction");
    let policy = WalletPolicy::parse_any(&c, TREE_POLICY).expect("the fixture wallet");
    let abandon = master(ABANDON);
    let keys = [KeyRef::from_master(&c, &abandon, 0).expect("accounts")];
    let wallets = [policy];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };

    let insp = inspect(&c, &psbt, &ctx);
    assert_eq!(insp.inputs[0].script_type, ScriptKind::P2trScript);
    assert_eq!(insp.inputs[0].spend_route, Some(SpendRoute::KeyPath));

    let result = sign(
        &c,
        &mut psbt,
        &[&abandon],
        &[abandon.fingerprint()],
        &ctx,
        &[],
        Nonce::LowR,
        Aux::Deterministic,
        &mut None,
        Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
    )
    .expect("the internal key is ours");
    assert_eq!(result.signed_inputs.len(), 1);
    assert_eq!(result.signed_inputs[0].kind, SigKind::Schnorr);
    assert!(psbt.inner().inputs[0].tap_key_sig.is_some());
    assert!(psbt.inner().inputs[0].tap_script_sigs.is_empty());
    assert!(result.complete);

    let tx = finalize(&mut psbt)
        .expect("a satisfied script")
        .expect("every input final");
    assert_eq!(
        tx.input[0].witness.len(),
        1,
        "one signature and nothing else"
    );
}

/// Invariant: A taproot tree wallet spent through a leaf is signed under that leaf's hash, and the review names the path the leaf is.
/// Regression: A leaf spend is signed under the key-path hash, or the review names another leaf's path.
/// Owner: domain
/// The tree wallet spent through the leaf that wants the third key: the
/// signature goes under that leaf's hash, and the review names the path
/// the leaf is.
#[test]
fn the_tree_leaf_spend_signs_under_the_leaf_hash() {
    let c = Compute::unchecked();
    let mut psbt = Psbt::parse_base64(&c, TREE_PSBT.trim()).expect("the fixture transaction");
    let policy = WalletPolicy::parse_any(&c, TREE_POLICY).expect("the fixture wallet");
    let legal = master(LEGAL);
    let keys = [KeyRef::from_master(&c, &legal, 0).expect("accounts")];
    let wallets = [policy];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };

    let insp = inspect(&c, &psbt, &ctx);
    assert_eq!(insp.inputs[0].script_type, ScriptKind::P2trScript);
    assert_eq!(
        insp.inputs[0].spend_route,
        Some(SpendRoute::Script(path(&[2], &[])))
    );

    let leaf = psbt.inner().inputs[0]
        .tap_scripts
        .values()
        .map(|(script, version)| bitcoin::taproot::TapLeafHash::from_script(script, *version))
        .next()
        .expect("the leaf the coordinator chose");

    let result = sign(
        &c,
        &mut psbt,
        &[&legal],
        &[legal.fingerprint()],
        &ctx,
        &[],
        Nonce::LowR,
        Aux::Deterministic,
        &mut None,
        Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
    )
    .expect("the leaf key is ours");
    assert_eq!(result.signed_inputs.len(), 1);
    assert_eq!(result.signed_inputs[0].kind, SigKind::Schnorr);
    assert!(psbt.inner().inputs[0].tap_key_sig.is_none());
    assert_eq!(
        psbt.inner().inputs[0]
            .tap_script_sigs
            .keys()
            .map(|(_, l)| *l)
            .collect::<Vec<_>>(),
        vec![leaf]
    );
    assert!(result.complete);

    let tx = finalize(&mut psbt)
        .expect("a satisfied script")
        .expect("every input final");
    assert_eq!(
        tx.input[0].witness.len(),
        3,
        "signature, leaf script and control block"
    );
}

/// Invariant: A taproot leaf that checks its key by hash is signed by the device holding the key and left for the coordinator to finalize.
/// Regression: The signer stops on a taproot pkh leaf, as miniscript's finalizer cannot write one (main 683e73f9e).
/// Owner: domain
/// A taproot leaf that checks its key by hash, `and_v(v:pkh(K),older(N))`,
/// with the delay waited out and the device holding `K`: the device signs
/// the leaf and leaves the input for the coordinator to finalize, since
/// `miniscript`'s finalizer cannot write a taproot `pkh` (it looks for the
/// key among the ECDSA origins and stops the program when it finds none).
#[test]
fn a_taproot_pkh_leaf_is_signed_and_left_to_finalize() {
    use bitcoin::bip32::DerivationPath;
    use bitcoin::hashes::Hash;
    use bitcoin::secp256k1::{Secp256k1, XOnlyPublicKey};
    use bitcoin::taproot::{LeafVersion, TapLeafHash, TaprootBuilder};
    use bitcoin::{Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut, absolute};
    use faraday_bip::miniscript::{Miniscript, Tap};
    use std::str::FromStr;

    let c = Compute::unchecked();
    let abandon = master(ABANDON);
    let path = DerivationPath::from_str("m/86'/1'/0'/0/0").unwrap();
    let x = abandon
        .derive(&c, &path)
        .to_xpub(&c)
        .public_key
        .x_only_public_key()
        .0;
    let leaf = Miniscript::<XOnlyPublicKey, Tap>::from_str(&format!("and_v(v:pkh({x}),older(10))"))
        .unwrap()
        .encode();
    let secp = Secp256k1::verification_only();
    let internal = XOnlyPublicKey::from_slice(&faraday_bip::tapmulti::NUMS).unwrap();
    let info = TaprootBuilder::new()
        .add_leaf(0, leaf.clone())
        .unwrap()
        .finalize(&secp, internal)
        .unwrap();
    let control = info
        .control_block(&(leaf.clone(), LeafVersion::TapScript))
        .unwrap();
    let tx = Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: absolute::LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::new(bitcoin::Txid::from_byte_array([7; 32]), 0),
            sequence: Sequence::from_height(10),
            ..TxIn::default()
        }],
        output: vec![TxOut {
            value: Amount::from_sat(90_000),
            script_pubkey: ScriptBuf::new_p2wpkh(&bitcoin::WPubkeyHash::from_byte_array([1; 20])),
        }],
    };
    let mut inner = bitcoin::Psbt::from_unsigned_tx(tx).unwrap();
    let leaf_hash = TapLeafHash::from_script(&leaf, LeafVersion::TapScript);
    let input = &mut inner.inputs[0];
    input.witness_utxo = Some(TxOut {
        value: Amount::from_sat(100_000),
        script_pubkey: ScriptBuf::new_p2tr_tweaked(info.output_key()),
    });
    input.tap_internal_key = Some(internal);
    input.tap_merkle_root = info.merkle_root();
    input
        .tap_scripts
        .insert(control, (leaf.clone(), LeafVersion::TapScript));
    input
        .tap_key_origins
        .insert(x, (vec![leaf_hash], (abandon.fingerprint().into(), path)));
    let mut psbt = Psbt::parse_bytes(&c, &inner.serialize()).unwrap();
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    // Without its wallet no loaded key is known to sign the leaf, and the
    // danger has no hold past it.
    let alone = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    assert_eq!(
        sign(
            &c,
            &mut psbt,
            &[&abandon],
            &[abandon.fingerprint()],
            &alone,
            &[],
            Nonce::LowR,
            Aux::Deterministic,
            &mut None,
            Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
        ),
        Err(faraday_psbt::Error::Danger(vec![
            WarningKind::NoParticipatingKey
        ]))
    );
    // With the wallet the leaf is its own, at the index the origin names.
    let account = DerivationPath::from_str("m/86'/1'/0'").unwrap();
    let xpub = abandon.derive(&c, &account).to_xpub(&c);
    let nums = internal.to_string();
    let fp = abandon.fingerprint();
    let wallets = [WalletPolicy::parse_any(
        &c,
        &format!("tr({nums},and_v(v:pkh([{fp}/86'/1'/0']{xpub}/<0;1>/*),older(10)))"),
    )
    .expect("the leaf's wallet")];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let result = sign(
        &c,
        &mut psbt,
        &[&abandon],
        &[abandon.fingerprint()],
        &ctx,
        &[],
        Nonce::LowR,
        Aux::Deterministic,
        &mut None,
        Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
    )
    .expect("the leaf is signed");
    assert_eq!(result.signed_inputs.len(), 1);
    assert_eq!(result.signed_inputs[0].kind, SigKind::Schnorr);
    assert!(!result.complete);
    assert!(
        psbt.inner().inputs[0]
            .tap_script_sigs
            .contains_key(&(x, leaf_hash))
    );
    assert_eq!(finalize(&mut psbt).expect("nothing wrong"), None);
    assert!(psbt.inner().inputs[0].final_script_witness.is_none());
}

/// The Liana recovery spend's review with the given transaction
/// version and the recovery key alone loaded.
fn recovery_review(version: i32) -> faraday_psbt::Inspection {
    let c = Compute::unchecked();
    let policy = WalletPolicy::parse_any(&c, LIANA_POLICY).expect("the fixture wallet");
    let keys = [KeyRef::from_master(&c, &master(ZOO), 0).expect("accounts")];
    let wallets = [policy];
    let mut psbt =
        Psbt::parse_base64(&c, LIANA_RECOVERY_PSBT.trim()).expect("the fixture transaction");
    psbt.inner_mut().unsigned_tx.version = bitcoin::transaction::Version(version);
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    inspect(&c, &psbt, &ctx)
}

/// Invariant: A relative wait is not met by a version 1 transaction, whatever its sequence says.
/// Regression: The wait check reads the sequence for older without checking the transaction is version 2 (BIP 68).
/// Owner: domain
/// A relative wait is a rule of version 2 transactions (BIP 68): at
/// version 1 the chain reads no wait from the sequence, so the
/// recovery path's `older` is not met whatever the sequence says.
#[test]
fn a_relative_wait_is_not_met_by_a_version_one_transaction() {
    let not_met = |insp: &faraday_psbt::Inspection| {
        insp.warnings.iter().any(|w| {
            w.kind
                == WarningKind::TimelockNotMet {
                    path: path(&[1], &[Lock::Blocks(52_560)]),
                    lock: Lock::Blocks(52_560),
                }
        })
    };
    let one = recovery_review(1);
    assert!(not_met(&one), "{:?}", one.warnings);
    let two = recovery_review(2);
    assert!(!not_met(&two), "{:?}", two.warnings);

    // The version 1 spend is refused: the chain would refuse it.
    let c = Compute::unchecked();
    let policy = WalletPolicy::parse_any(&c, LIANA_POLICY).expect("the fixture wallet");
    let zoo = master(ZOO);
    let keys = [KeyRef::from_master(&c, &zoo, 0).expect("accounts")];
    let wallets = [policy];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let mut psbt =
        Psbt::parse_base64(&c, LIANA_RECOVERY_PSBT.trim()).expect("the fixture transaction");
    psbt.inner_mut().unsigned_tx.version = bitcoin::transaction::Version::ONE;
    let err = sign(
        &c,
        &mut psbt,
        &[&zoo],
        &[zoo.fingerprint()],
        &ctx,
        &[],
        Nonce::LowR,
        Aux::Deterministic,
        &mut None,
        Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
    )
    .unwrap_err();
    assert!(
        matches!(&err, faraday_psbt::Error::Blocked(k)
            if k.iter().all(|k| matches!(k, WarningKind::TimelockNotMet { .. }))),
        "version 1 arms no relative wait: {err:?}"
    );
}

/// The Liana wallet with its recovery path behind `after(height)`
/// rather than `older`, and its recovery spend: the fixture's input
/// with the script that policy derives at the same index, the
/// locktime `height`, and `sequence` on the input.
fn absolute_recovery(height: u32, sequence: u32) -> (WalletPolicy, Psbt) {
    use miniscript::descriptor::{Descriptor, DescriptorPublicKey};
    let c = Compute::unchecked();
    let secp = bitcoin::secp256k1::Secp256k1::verification_only();
    let text = LIANA_POLICY.replace("older(52560)", &format!("after({height})"));
    let policy = WalletPolicy::parse_any(&c, &text).expect("the wallet with an absolute wait");
    let mut psbt =
        Psbt::parse_base64(&c, LIANA_RECOVERY_PSBT.trim()).expect("the fixture transaction");
    let inner = psbt.inner_mut();
    let (fp, origin) = inner.inputs[0]
        .bip32_derivation
        .values()
        .next()
        .cloned()
        .expect("the recovery key's origin");
    let (change, index) = policy
        .leaf_of(fp.into(), &origin)
        .expect("the origin is the wallet's");
    let descriptor: Descriptor<DescriptorPublicKey> = policy
        .to_descriptor()
        .parse()
        .expect("the wallet's descriptor");
    let chain = descriptor
        .into_single_descriptors()
        .expect("two chains")
        .remove(usize::from(change));
    let witness_script = chain
        .at_derivation_index(index)
        .expect("an unhardened index")
        .derived_descriptor(&secp)
        .expect("derived keys")
        .explicit_script()
        .expect("a wsh script");
    let script_pubkey = witness_script.to_p2wsh();
    assert_eq!(
        policy
            .script_at(&c, change, index)
            .expect("the wallet's script"),
        script_pubkey
    );
    inner.inputs[0].witness_script = Some(witness_script);
    inner.inputs[0].non_witness_utxo = None;
    inner.inputs[0]
        .witness_utxo
        .as_mut()
        .expect("the spent output")
        .script_pubkey = script_pubkey;
    inner.unsigned_tx.version = bitcoin::transaction::Version::TWO;
    inner.unsigned_tx.lock_time =
        bitcoin::absolute::LockTime::from_height(height).expect("a height");
    inner.unsigned_tx.input[0].sequence = bitcoin::Sequence(sequence);
    (policy, psbt)
}

/// Invariant: An absolute wait is not met when the input's sequence is final, however late the lock time.
/// Regression: The after check compares the lock time alone, without the final sequence turning it off.
/// Owner: domain
/// An absolute wait is met only when the input's sequence leaves the
/// locktime in force: with the final sequence, 0xFFFFFFFF, the chain
/// ignores the locktime and `after` fails, however late the locktime.
/// The recovery key alone is loaded, so no other way of its is open.
#[test]
fn an_absolute_wait_is_not_met_with_a_final_sequence() {
    let c = Compute::unchecked();
    let keys = [KeyRef::from_master(&c, &master(ZOO), 0).expect("accounts")];
    let height = 900_000;
    let not_met = |sequence: u32| {
        let (policy, psbt) = absolute_recovery(height, sequence);
        let wallets = [policy];
        let ctx = Context {
            network: NET,
            keys: &keys,
            wallets: &wallets,
            musig_session: None,
        };
        let insp = inspect(&c, &psbt, &ctx);
        assert_eq!(
            insp.inputs[0].spend_route,
            Some(SpendRoute::Script(path(&[1], &[Lock::Height(height)]))),
            "{:?}",
            insp.warnings
        );
        insp.warnings.iter().any(|w| {
            w.kind
                == WarningKind::TimelockNotMet {
                    path: path(&[1], &[Lock::Height(height)]),
                    lock: Lock::Height(height),
                }
        })
    };
    assert!(
        not_met(0xFFFF_FFFF),
        "the final sequence disables the locktime"
    );
    assert!(!not_met(0xFFFF_FFFE), "a sequence below final keeps it");
}

/// Invariant: A version 1 spend that could take either path is reviewed as the path with no wait, never the relative wait it cannot meet.
/// Regression: The path named in the review is the first satisfiable one by sequence alone, ignoring the transaction's version.
/// Owner: domain
/// Where a spend could take either path, a version 1 transaction arms
/// no relative wait, so the review names the path with no wait as the
/// one it spends, not the recovery path that version cannot meet.
#[test]
fn a_version_one_spend_does_not_take_a_path_its_version_cannot_meet() {
    let c = Compute::unchecked();
    let policy = WalletPolicy::parse_any(&c, LIANA_POLICY).expect("the fixture wallet");
    let keys = [
        KeyRef::from_master(&c, &master(ABANDON), 0).expect("accounts"),
        KeyRef::from_master(&c, &master(ZOO), 0).expect("accounts"),
    ];
    let wallets = [policy];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let route = |version: i32| {
        let mut psbt = Psbt::parse_base64(&c, LIANA_PSBT.trim()).expect("the fixture transaction");
        let inner = psbt.inner_mut();
        inner.unsigned_tx.version = bitcoin::transaction::Version(version);
        inner.unsigned_tx.input[0].sequence = bitcoin::Sequence::from_height(52_560);
        inspect(&c, &psbt, &ctx).inputs[0].spend_route.clone()
    };
    assert_eq!(
        route(2),
        Some(SpendRoute::Script(path(&[1], &[Lock::Blocks(52_560)]))),
        "at version 2 the sequence arms the recovery path"
    );
    assert_eq!(
        route(1),
        Some(SpendRoute::Script(path(&[0], &[]))),
        "at version 1 it arms nothing"
    );
}

/// Invariant: A miniscript input naming two keys is blocked from signing without its registered wallet, held or not, and nothing is written.
/// Regression: A wsh miniscript input with a loaded key is signed without a registered wallet whose script it is.
/// Owner: domain
/// A miniscript input names two keys, so it is signed only while its
/// wallet is registered: with none, the spend is Blocked and nothing is
/// written, held or not.
#[test]
fn a_miniscript_input_is_not_signed_without_its_wallet() {
    let c = Compute::unchecked();
    let psbt = Psbt::parse_base64(&c, LIANA_PSBT.trim()).expect("the fixture transaction");
    let abandon = master(ABANDON);
    let keys = [KeyRef::from_master(&c, &abandon, 0).expect("accounts")];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(
        insp.blocked().contains(&WarningKind::WalletNotRegistered),
        "{:?}",
        insp.warnings
    );
    assert!(
        insp.register.is_none(),
        "only a multisig is registered from a PSBT"
    );
    for accepted in [Vec::new(), vec![WarningKind::AbsurdFeeRate]] {
        let mut attempt = psbt.clone();
        let result = sign(
            &c,
            &mut attempt,
            &[&abandon],
            &[abandon.fingerprint()],
            &ctx,
            &accepted,
            Nonce::LowR,
            Aux::Deterministic,
            &mut None,
            Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
        );
        assert!(
            matches!(&result, Err(faraday_psbt::Error::Blocked(k)) if k.contains(&WarningKind::WalletNotRegistered)),
            "{result:?}"
        );
        assert_eq!(attempt, psbt);
    }
}

/// Whether the review of `psbt`, with `words`' key loaded and no wallet,
/// holds it for want of a registered wallet.
fn held_without_wallet(psbt: &Psbt, words: &str) -> bool {
    let c = Compute::unchecked();
    let keys = [KeyRef::from_master(&c, &master(words), 0).expect("accounts")];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    inspect(&c, psbt, &ctx)
        .blocked()
        .contains(&WarningKind::WalletNotRegistered)
}

/// Invariant: A taproot tree spent by its key path by the person's own internal key is not held for a registered wallet.
/// Regression: Every input carrying a tree's root is held for a wallet, though the key path is the person's key alone.
/// Owner: domain
/// A taproot tree spent by its key path carries the tree's root and no
/// leaf: the person's own internal key spends it alone, so it is not
/// held for a registered wallet.
#[test]
fn a_tree_key_path_spend_by_the_internal_key_is_not_held() {
    let c = Compute::unchecked();
    let psbt = Psbt::parse_base64(&c, TREE_KEYPATH_PSBT.trim()).expect("the fixture transaction");
    assert!(psbt.inner().inputs[0].tap_scripts.is_empty());
    assert!(!held_without_wallet(&psbt, ABANDON));
}

/// Invariant: A tree of two single-key leaves, carried whole, is held without its wallet as a wallet of two keys.
/// Regression: Each single-key leaf is judged alone, so a tree of two keys' leaves passes as single-key.
/// Owner: domain
/// Two leaves of one key each are a wallet of two keys between them:
/// the tree's spend with both leaves carried, as `miniscript` fills a
/// PSBT in from the wallet, is held without the wallet.
#[test]
fn a_tree_of_single_key_leaves_is_held_without_its_wallet() {
    use faraday_bip::miniscript::descriptor::{Descriptor, DescriptorPublicKey};
    use faraday_bip::miniscript::psbt::PsbtExt;
    let c = Compute::unchecked();
    let psbt = Psbt::parse_base64(&c, TREE_PSBT.trim()).expect("the fixture transaction");
    let policy = WalletPolicy::parse_any(&c, TREE_POLICY).expect("the fixture wallet");
    let d: Descriptor<DescriptorPublicKey> = policy.to_descriptor().parse().expect("a descriptor");
    let input = d.into_single_descriptors().expect("two chains")[0]
        .clone()
        .at_derivation_index(0)
        .expect("an address");
    let mut inner = psbt.inner().clone();
    inner.inputs[0].tap_scripts.clear();
    inner
        .update_input_with_descriptor(0, &input)
        .expect("the input is the wallet's first address");
    assert_eq!(inner.inputs[0].tap_scripts.len(), 2);
    let both = Psbt::from(inner);
    assert!(held_without_wallet(&both, LEGAL));
}

/// Invariant: A tree spend carrying only the one leaf it spends, of one key, is held without its wallet all the same.
/// Regression: Holding is decided from the leaves the PSBT carries, so leaving the other leaf out makes the spend single-key.
/// Owner: domain
/// The tree's spend as the fixture carries it: the one leaf it spends,
/// of one key, and not the other, so not the whole tree. Held all the
/// same.
#[test]
fn a_tree_with_a_leaf_left_out_is_held_without_its_wallet() {
    let c = Compute::unchecked();
    let psbt = Psbt::parse_base64(&c, TREE_PSBT.trim()).expect("the fixture transaction");
    assert_eq!(psbt.inner().inputs[0].tap_scripts.len(), 1);
    assert!(held_without_wallet(&psbt, LEGAL));
}
