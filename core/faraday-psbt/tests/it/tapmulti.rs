//! A taproot multisig by script path: `tr(NUMS, sortedmulti_a(2,…))`,
//! the wallet Nunchuk and Coldcard build. The device loads it, verifies
//! its change, signs with two of its three keys and finalizes.

use bitcoin::absolute::LockTime;
use bitcoin::bip32::ChildNumber;
use bitcoin::secp256k1::{Secp256k1, XOnlyPublicKey};
use bitcoin::transaction::Version;
use bitcoin::{Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Witness};
use faraday_bip::keys::{MasterKey, Network};
use faraday_bip::miniscript::descriptor::{DefiniteDescriptorKey, Descriptor};
use faraday_bip::miniscript::psbt::PsbtExt;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_psbt::{
    Aux, Context, KeyRef, Nonce, OutputKind, Psbt, SigKind, finalize, inspect, sign,
};

use crate::common::builder::funding_tx;
use crate::common::{ABANDON, LEGAL, ZOO, master};

#[path = "../../examples/tapmulti.rs"]
mod example;

const NET: Network = Network::Regtest;
/// The first receive address of the committed wallet, which is the
/// address Bitcoin Core 31.1 funded on 2026-10-29.
const FUNDED: &str = "bcrt1pqh24wx2tfxedcq9tmj7r2e424n59zfqw54rehz4rh3kqws7kgqasqyjafg";
/// The checksum Core's `getdescriptorinfo` gave that wallet.
const CHECKSUM: &str = "zxsxv8n3";
/// The transaction `testmempoolaccept` allowed in that run.
const ACCEPTED: &str = "9fbda3301acc0935c2718dfc8e28e7484b3857e34496dcbe5c2640d3612e29e5";

/// Where the committed fixtures live.
fn vectors() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/vectors/psbt")
}

/// One key's x-only public key at the first receive address, which is
/// what a signature under the leaf is keyed by.
fn derived_key(m: &MasterKey) -> XOnlyPublicKey {
    let c = Compute::unchecked();
    let secp = Secp256k1::verification_only();
    m.derive(&c, &example::account_path())
        .to_xpub(&c)
        .derive_pub(
            &secp,
            &[
                ChildNumber::from_normal_idx(0).expect("a chain"),
                ChildNumber::from_normal_idx(0).expect("an index"),
            ],
        )
        .expect("normal child")
        .public_key
        .x_only_public_key()
        .0
}
/// BIP 341's NUMS point, the internal key of a script-only wallet.
const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// One key of the wallet as a descriptor writes it: its origin and its
/// account extended public key, at the BIP-48 account the field writes
/// script multisig keys at.
fn key_text(m: &MasterKey) -> String {
    let c = Compute::unchecked();
    let path = example::account_path();
    format!(
        "[{}/{path:#}]{}",
        m.fingerprint(),
        m.derive(&c, &path).to_xpub(&c)
    )
}

/// The 2-of-3 taproot multisig over the three test keys.
fn policy() -> WalletPolicy {
    let c = Compute::unchecked();
    let keys: Vec<String> = [ABANDON, ZOO, LEGAL]
        .iter()
        .map(|w| key_text(&master(w, NET)))
        .collect();
    let text = format!(
        "tr({NUMS},sortedmulti_a(2,{}/<0;1>/*,{}/<0;1>/*,{}/<0;1>/*))",
        keys[0], keys[1], keys[2]
    );
    WalletPolicy::parse_any(&c, &text).expect("a taproot multisig wallet")
}

/// The wallet at one address, as a coordinator fills a PSBT in from it:
/// the `multi_a` over the same keys, written in the order the sorted
/// script puts them at this index.
fn definite(policy: &WalletPolicy, change: bool, index: u32) -> Descriptor<DefiniteDescriptorKey> {
    let secp = Secp256k1::verification_only();
    let steps = [
        ChildNumber::from_normal_idx(u32::from(change)).expect("0 or 1"),
        ChildNumber::from_normal_idx(index).expect("an index"),
    ];
    let mut keys: Vec<(XOnlyPublicKey, String)> = policy
        .keys()
        .iter()
        .map(|key| {
            let derived = key
                .xpub()
                .derive_pub(&secp, &steps)
                .expect("normal child")
                .public_key
                .x_only_public_key()
                .0;
            (
                derived,
                format!("{}/{}/{index}", &*key.key_text(), u32::from(change)),
            )
        })
        .collect();
    keys.sort_by_key(|(derived, _)| derived.serialize());
    let text = format!(
        "tr({NUMS},multi_a(2,{},{},{}))",
        keys[0].1, keys[1].1, keys[2].1
    );
    text.parse().expect("a definite descriptor")
}

/// A spend of that wallet: 100 000 sat in at its first receive address,
/// 60 000 out, 39 000 back to its own first change address.
fn spend() -> (WalletPolicy, Psbt) {
    let c = Compute::unchecked();
    let policy = policy();
    let input = definite(&policy, false, 0);
    let back = definite(&policy, true, 0);
    let funding = funding_tx(input.script_pubkey(), 100_000);
    let elsewhere = master(ZOO, NET)
        .account_xpub(&c, faraday_bip::keys::ScriptType::NativeSegwit, 0)
        .expect("account")
        .address(false, 0)
        .expect("address")
        .script_pubkey();
    let tx = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::new(funding.compute_txid(), 0),
            script_sig: ScriptBuf::new(),
            sequence: Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: Witness::new(),
        }],
        output: vec![
            TxOut {
                value: Amount::from_sat(60_000),
                script_pubkey: elsewhere,
            },
            TxOut {
                value: Amount::from_sat(39_000),
                script_pubkey: back.script_pubkey(),
            },
        ],
    };
    let mut psbt = bitcoin::Psbt::from_unsigned_tx(tx).expect("unsigned");
    psbt.inputs[0].witness_utxo = Some(funding.output[0].clone());
    psbt.inputs[0].non_witness_utxo = Some(funding);
    psbt.update_input_with_descriptor(0, &input)
        .expect("the input is that address");
    psbt.update_output_with_descriptor(1, &back)
        .expect("the change is that address");
    (policy, Psbt::from(psbt))
}

/// Invariant: Two of a taproot 2-of-3 wallet's keys each sign the leaf once, the change is the wallet's own, and the input finalizes with an empty push for the third key.
/// Regression: The finalizer leaves out the empty push for a key that did not sign, or the change is not matched to the wallet's change path.
/// Owner: domain
/// The change of the transaction is the wallet's own change address, and
/// signing with two of the three keys finishes the input: one Schnorr
/// signature per key, and a witness that holds an empty vector where the
/// third key's signature would be.
#[test]
fn two_of_the_three_keys_sign_and_the_input_finalizes() {
    let c = Compute::unchecked();
    let (policy, mut psbt) = spend();
    let (abandon, zoo) = (master(ABANDON, NET), master(ZOO, NET));
    let at_wallet = |m: &MasterKey, account| {
        KeyRef::from_master(&c, m, account)
            .expect("accounts")
            .with_extra(vec![(
                example::account_path(),
                m.derive(&c, &example::account_path()).to_xpub(&c),
            )])
    };
    let keys = [at_wallet(&abandon, 0), at_wallet(&zoo, 1)];
    let wallets = [policy];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };

    let insp = inspect(&c, &psbt, &ctx);
    assert_eq!(
        insp.outputs[1].kind,
        OutputKind::WalletChange {
            wallet: 0,
            change: true,
            index: 0,
        }
    );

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
    .expect("two of the wallet's keys are ours");
    assert_eq!(result.signed_inputs.len(), 2, "one signature per key");
    assert!(
        result
            .signed_inputs
            .iter()
            .all(|s| s.kind == SigKind::Schnorr)
    );
    assert!(result.complete);

    let tx = finalize(&mut psbt)
        .expect("a satisfied script")
        .expect("every input final");
    assert_eq!(
        tx.input[0].witness.len(),
        5,
        "three key slots, the leaf script and the control block"
    );
    assert!(
        tx.input[0]
            .witness
            .iter()
            .filter(|item| item.is_empty())
            .count()
            == 1,
        "the key that did not sign leaves an empty vector"
    );
}

/// Invariant: The committed taproot multisig policy is the wallet Bitcoin Core funded, its first receive address the one Core paid into.
/// Regression: The wallet builder's keys or script change and the committed policy no longer pays where Core's spend comes from.
/// Owner: domain
/// The wallet Bitcoin Core funded is the wallet this tree builds: the
/// committed policy over the same three keys, and the first receive
/// address is the one Core paid into.
#[test]
fn the_committed_policy_is_the_wallet_core_imported() {
    let c = Compute::unchecked();
    let committed = WalletPolicy::parse_any(
        &c,
        &std::fs::read_to_string(vectors().join(example::POLICY_NAME)).expect("the fixture"),
    )
    .expect("a taproot multisig wallet");
    assert_eq!(committed.to_descriptor(), policy().to_descriptor());
    assert_eq!(
        committed
            .address_at(&c, NET, false, 0)
            .expect("an address")
            .to_string(),
        FUNDED,
        "the address Core funded"
    );
    // Core was given the descriptor as the policy file writes it, its
    // hardened steps as `h`; its checksum holds over that text.
    let as_core_had_it = committed.to_descriptor();
    assert_eq!(
        WalletPolicy::parse_any(&c, &format!("{}#{CHECKSUM}", &*as_core_had_it))
            .expect("the checksum Bitcoin Core computed for the same descriptor"),
        committed
    );
}

/// Invariant: Two keys signing Bitcoin Core's taproot multisig spend write one Schnorr signature each under the leaf's hash, byte for byte the committed file Core finished.
/// Regression: The device signs the leaf under the key-path hash or writes the signatures under another leaf hash than Core's.
/// Owner: domain
/// What the device wrote from Core's spend: one Schnorr signature per
/// key under the leaf's hash, the input left unfinalized for whoever
/// collects it, and the same bytes every time.
#[test]
fn two_keys_sign_cores_spend_and_the_fixture_is_what_they_wrote() {
    let dir = vectors();
    let committed = std::fs::read_to_string(dir.join(example::SIGNED_NAME)).expect("the fixture");
    let (psbt, result) = example::signed_by(&dir, &[example::SEEDS[0], example::SEEDS[1]]);
    assert_eq!(committed, psbt.to_base64(), "byte for byte");
    assert_eq!(result.signed_inputs.len(), 2, "one signature per key");
    assert!(result.complete, "two of three satisfies the leaf");

    let input = &psbt.inner().inputs[0];
    assert!(
        input.final_script_witness.is_none(),
        "signing finalizes nothing"
    );
    let leaf = input
        .tap_scripts
        .values()
        .map(|(script, version)| bitcoin::taproot::TapLeafHash::from_script(script, *version))
        .next()
        .expect("the one leaf Core wrote");
    assert_eq!(input.tap_script_sigs.len(), 2);
    assert!(
        input.tap_script_sigs.keys().all(|(_, hash)| *hash == leaf),
        "both signatures are for that leaf"
    );
    let signers: Vec<XOnlyPublicKey> = input.tap_script_sigs.keys().map(|(key, _)| *key).collect();
    for (words, signed) in [
        (example::SEEDS[0], true),
        (example::SEEDS[1], true),
        (example::SEEDS[2], false),
    ] {
        let key = derived_key(&example::master(words));
        assert_eq!(
            signers.contains(&key),
            signed,
            "the third key of a 2-of-3 signs nothing here"
        );
    }
}

/// Invariant: One key of a taproot 2-of-3 leaf leaves the spend partly signed and not complete.
/// Regression: Completeness of a leaf counts its keys that signed against the number of keys instead of the threshold.
/// Owner: domain
/// One key of the three leaves the transaction partly signed: the leaf
/// wants two, so nothing can be finalized from it yet.
#[test]
fn one_key_leaves_the_transaction_partly_signed() {
    let (psbt, result) = example::signed_by(&vectors(), &[example::SEEDS[0]]);
    assert_eq!(result.signed_inputs.len(), 1);
    assert!(!result.complete, "one signature of the two the leaf wants");
    assert_eq!(psbt.inner().inputs[0].tap_script_sigs.len(), 1);
}

/// Invariant: When all three keys sign a taproot 2-of-3 leaf, the finalizer keeps two signatures and an empty push.
/// Regression: The finalizer writes every signature it holds, so the witness fails the leaf's numequal check.
/// Owner: domain
/// All three keys on one device sign all three ways: the leaf takes what
/// it needs and the finalizer drops the rest, so the transaction is the
/// same one Core accepted.
#[test]
fn a_third_key_signs_too_and_the_witness_still_holds_two() {
    let (mut psbt, result) = example::signed_by(
        &vectors(),
        &[example::SEEDS[0], example::SEEDS[1], example::SEEDS[2]],
    );
    assert_eq!(result.signed_inputs.len(), 3);
    let tx = finalize(&mut psbt)
        .expect("a satisfied leaf")
        .expect("every input final");
    assert_eq!(tx.input[0].witness.len(), 5);
    assert_eq!(
        tx.compute_txid().to_string(),
        ACCEPTED,
        "the transaction Bitcoin Core accepted"
    );
}

/// Invariant: A taproot multisig leaf is blocked from signing while its wallet is not registered, held or not, and nothing is written.
/// Regression: A leaf naming a loaded key is signed without a registered wallet whose script it is.
/// Owner: domain
/// The leaf of a taproot multisig names three keys, so its input is
/// signed only while the wallet is registered: with none, the spend is
/// Blocked, held or not.
#[test]
fn a_taproot_multisig_input_is_not_signed_without_its_wallet() {
    let c = Compute::unchecked();
    let (_, psbt) = spend();
    let abandon = master(ABANDON, NET);
    let keys = [KeyRef::from_master(&c, &abandon, 0).expect("accounts")];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(
        insp.blocked()
            .contains(&faraday_psbt::WarningKind::WalletNotRegistered),
        "{:?}",
        insp.warnings
    );
    for accepted in [Vec::new(), vec![faraday_psbt::WarningKind::AbsurdFeeRate]] {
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
            matches!(&result, Err(faraday_psbt::Error::Blocked(_))),
            "{result:?}"
        );
        assert_eq!(attempt, psbt);
    }
}
