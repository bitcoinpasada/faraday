//! The spends of the test wallets, as serialized PSBTs: the unsigned spend of each, the Savings
//! spend with its cosigner's copy, and the MuSig2 wallet's policy and unsigned spend. Over the
//! domain crates only (the data half of `main`'s `testkit`).
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the test kit builds keys and seeds directly and stays out of every shipped binary (docs/KEYS.md)"
)]

use std::collections::BTreeMap;

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_bip::bitcoin::absolute::LockTime;
use faraday_bip::bitcoin::bip32::{ChildNumber, DerivationPath, Xpub};
use faraday_bip::bitcoin::hashes::{Hash, sha256};
use faraday_bip::bitcoin::secp256k1::{Secp256k1, XOnlyPublicKey};
use faraday_bip::bitcoin::transaction::Version;
use faraday_bip::bitcoin::{
    Address, Amount, OutPoint, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Txid, Witness,
};
use faraday_bip::keys::{MasterKey, Network};
use faraday_bip::miniscript::psbt::PsbtExt;
use faraday_bip::policy::WalletPolicy;
use faraday_psbt::Psbt;
use faraday_text::{Text, text};

use crate::{TestWallet, compute, test_seeds};

/// Every test wallet is on testnet.
pub(crate) const NET: Network = Network::Testnet;

/// Where every spend pays 0.015 tBTC: the testnet address of BIP-84's first test key.
const RECIPIENT: &str = "tb1qcr8te4kr609gcawutmrza0j4xv80jy8zmfp6l0";

/// BIP-341's unspendable internal key, for a wallet that spends only by script.
pub(crate) const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

pub(crate) fn master(n: usize) -> Result<MasterKey, Text> {
    master_on(n, NET)
}

/// Test seed `n`'s master key on `network`: the same key, its extended keys written for that
/// network.
pub(crate) fn master_on(n: usize, network: Network) -> Result<MasterKey, Text> {
    let c = compute();
    let words = Text::of(test_seeds()[n].words);
    let m = Mnemonic::parse(&c, Language::English, &words).map_err(|e| text!("{e:?}"))?;
    let seed = m.to_seed(&c, b"").map_err(|e| text!("{e:?}"))?;
    Ok(MasterKey::from_seed(&c, &seed, network))
}

/// `[fingerprint/path]xpub` for test seed `n` at `path`.
pub(crate) fn key(n: usize, path: &str) -> Result<Text, Text> {
    key_on(n, path, NET)
}

/// `[fingerprint/path]xpub` for test seed `n` at `path`, the extended key written for `network`.
pub(crate) fn key_on(n: usize, path: &str, network: Network) -> Result<Text, Text> {
    let c = compute();
    let m = master_on(n, network)?;
    let p: DerivationPath = path.parse().map_err(|e| text!("{e}"))?;
    let shown = Text::replaced(path.trim_start_matches("m/"), "'", "h");
    let shown = shown.as_str();
    Ok(text!(
        "[{}/{shown}]{}",
        m.fingerprint(),
        m.derive(&c, &p).to_xpub(&c)
    ))
}

/// The unsigned spend of the mainnet single-sig wallet over `words` whose first receive address
/// is `address`: the native SegWit account of BIP-84 that makes it, looked for among the first
/// `ACCOUNTS`, as a PSBT. `None` where no account makes it.
pub(crate) fn unsigned_for_address(words: &str, address: &str) -> Result<Option<Psbt>, Text> {
    /// How many accounts are tried.
    const ACCOUNTS: u32 = 4096;
    let c = compute();
    let mnemonic =
        Mnemonic::parse(&c, Language::English, &Text::of(words)).map_err(|e| text!("{e:?}"))?;
    let seed = mnemonic.to_seed(&c, b"").map_err(|e| text!("{e:?}"))?;
    let master = MasterKey::from_seed(&c, &seed, Network::Mainnet);
    for account in 0..ACCOUNTS {
        let path = format!("m/84'/0'/{account}'");
        let p: DerivationPath = path.parse().map_err(|e| text!("{e}"))?;
        let shown = Text::replaced(path.trim_start_matches("m/"), "'", "h");
        let key = text!(
            "[{}/{}]{}",
            master.fingerprint(),
            shown.as_str(),
            master.derive(&c, &p).to_xpub(&c)
        );
        let descriptor = format!("wpkh({}/<0;1>/*)", key.as_str());
        let policy = WalletPolicy::parse_any(&c, &descriptor).map_err(|e| text!("{e:?}"))?;
        let first = definite(&policy, false, 0)?;
        let here = first
            .address(faraday_bip::bitcoin::Network::Bitcoin)
            .map_err(|e| text!("{e}"))?;
        if here.to_string() == address {
            let kit = TestWallet {
                id: "single",
                name: "Single",
                descriptor,
                cosigner: None,
                fee: 1_410,
            };
            return unsigned_psbt(&kit).map(Some);
        }
    }
    Ok(None)
}

/// The wallet at one address, as a coordinator fills a PSBT from it. A
/// `sortedmulti_a` is written as the `multi_a` over its keys in the order
/// the sorted script puts them at this index, since `miniscript` has no
/// sorted form of it.
fn definite(
    policy: &WalletPolicy,
    change: bool,
    index: u32,
) -> Result<
    faraday_bip::miniscript::Descriptor<faraday_bip::miniscript::descriptor::DefiniteDescriptorKey>,
    Text,
> {
    use faraday_bip::miniscript::descriptor::{Descriptor, DescriptorPublicKey};
    let text = policy.to_descriptor();
    if text.contains("sortedmulti_a(") {
        let secp = Secp256k1::verification_only();
        let steps = [
            ChildNumber::from_normal_idx(u32::from(change)).map_err(|e| text!("{e}"))?,
            ChildNumber::from_normal_idx(index).map_err(|e| text!("{e}"))?,
        ];
        let mut keys: Vec<(XOnlyPublicKey, Text)> = policy
            .keys()
            .iter()
            .map(|k| {
                let derived = k
                    .xpub()
                    .derive_pub(&secp, &steps)
                    .expect("normal child")
                    .public_key
                    .x_only_public_key()
                    .0;
                (
                    derived,
                    text!("{}/{}/{index}", &*k.key_text(), u32::from(change)),
                )
            })
            .collect();
        keys.sort_by_key(|(d, _)| d.serialize());
        let (m, _) = policy
            .tapscript_quorum()
            .ok_or_else(|| Text::of("no quorum"))?;
        let list: Vec<Text> = keys.into_iter().map(|(_, t)| t).collect();
        return text!("tr({NUMS},multi_a({m},{}))", &*Text::joined(&list, ","))
            .parse()
            .map_err(|e| text!("{e}"));
    }
    let d: Descriptor<DescriptorPublicKey> = text.parse().map_err(|e| text!("{e}"))?;
    let chains = d.into_single_descriptors().map_err(|e| text!("{e}"))?;
    chains[usize::from(change)]
        .clone()
        .at_derivation_index(index)
        .map_err(|e| text!("{e}"))
}

fn funding(script_pubkey: ScriptBuf) -> Transaction {
    // The prototype's script read the digest as a txid in display order.
    // The phrase keeps the project's old name: examples/wallet_2of3_demo.rs
    // hashes the same bytes, and the txids depend on them.
    let mut b = sha256::Hash::hash(b"openfaraday prototype funding").to_byte_array();
    b.reverse();
    Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint {
                txid: Txid::from_byte_array(b),
                vout: 0,
            },
            script_sig: ScriptBuf::new(),
            sequence: Sequence(0xffff_fffd),
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(10_000_000),
            script_pubkey,
        }],
    }
}

/// The unsigned spend of a multisig test wallet with its cosigners' account keys written into the
/// PSBT's global map with their origins (BIP 174), the way a coordinator fills one in: the PSBT
/// that offers to register its wallet.
pub(crate) fn registrable_psbt(kit: &TestWallet) -> Result<Psbt, Text> {
    let c = compute();
    let policy =
        WalletPolicy::parse_any(&c, &kit.descriptor).map_err(|e| text!("{}: {e:?}", kit.id))?;
    let mut psbt = unsigned_psbt(kit)?;
    for key in policy.keys() {
        let (Some(fp), Some(path)) = (key.fingerprint(), key.path()) else {
            return Err(text!("{}: a key with no origin", kit.id));
        };
        psbt.inner_mut()
            .xpub
            .insert(*key.xpub(), (fp.into(), path.clone()));
    }
    Ok(psbt)
}

/// [`registrable_psbt`] of the Mainnet 2-of-3 native SegWit multisig over the key of `words` and
/// test seeds 2 and 3, each at BIP-48 account 0: a wallet that holds a key a test loads from its
/// words, under `passphrase` ("" for none), which no standard and no sample publishes.
pub(crate) fn registrable_with(words: &str, passphrase: &str) -> Result<Psbt, Text> {
    registrable_psbt(&shared_over(words, passphrase)?)
}

/// [`registrable_with`] as test seed 2 signs it: another signer's copy of the same transaction.
pub(crate) fn registrable_signed(words: &str) -> Result<Psbt, Text> {
    let kit = shared_over(words, "")?;
    sign_by(&kit, 1, Network::Mainnet, registrable_psbt(&kit)?)
}

/// The wallet of [`registrable_with`].
fn shared_over(words: &str, passphrase: &str) -> Result<TestWallet, Text> {
    let c = compute();
    let path = "m/48'/0'/0'/2'";
    let p: DerivationPath = path.parse().map_err(|e| text!("{e}"))?;
    let mnemonic =
        Mnemonic::parse(&c, Language::English, &Text::of(words)).map_err(|e| text!("{e:?}"))?;
    let seed = mnemonic
        .to_seed(&c, passphrase.as_bytes())
        .map_err(|e| text!("{e:?}"))?;
    let master = MasterKey::from_seed(&c, &seed, Network::Mainnet);
    let own = text!(
        "[{}/48h/0h/0h/2h]{}",
        master.fingerprint(),
        master.derive(&c, &p).to_xpub(&c)
    );
    let descriptor = format!(
        "wsh(sortedmulti(2,{}/<0;1>/*,{}/<0;1>/*,{}/<0;1>/*))",
        own.as_str(),
        key_on(1, path, Network::Mainnet)?.as_str(),
        key_on(2, path, Network::Mainnet)?.as_str()
    );
    Ok(TestWallet {
        id: "shared",
        name: "Shared",
        descriptor,
        cosigner: None,
        fee: 1_410,
    })
}

/// The unsigned spend of a test wallet, as a `Psbt`.
pub(crate) fn unsigned_psbt(kit: &TestWallet) -> Result<Psbt, Text> {
    let c = compute();
    let policy =
        WalletPolicy::parse_any(&c, &kit.descriptor).map_err(|e| text!("{}: {e:?}", kit.id))?;
    let input = definite(&policy, false, 0)?;
    let back = definite(&policy, true, 0)?;
    let fund = funding(input.script_pubkey());
    let recipient: Address = RECIPIENT
        .parse::<Address<_>>()
        .map_err(|e| text!("{e}"))?
        .assume_checked();
    let tx = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint {
                txid: fund.compute_txid(),
                vout: 0,
            },
            script_sig: ScriptBuf::new(),
            sequence: Sequence(0xffff_fffd),
            witness: Witness::new(),
        }],
        output: vec![
            TxOut {
                value: Amount::from_sat(1_500_000),
                script_pubkey: recipient.script_pubkey(),
            },
            TxOut {
                value: Amount::from_sat(10_000_000 - 1_500_000 - kit.fee),
                script_pubkey: back.script_pubkey(),
            },
        ],
    };
    let mut psbt = faraday_bip::bitcoin::Psbt::from_unsigned_tx(tx).map_err(|e| text!("{e}"))?;
    let segwit =
        !kit.descriptor.starts_with("pkh(") && !kit.descriptor.starts_with("sh(sortedmulti");
    if segwit {
        psbt.inputs[0].witness_utxo = Some(fund.output[0].clone());
    }
    psbt.inputs[0].non_witness_utxo = Some(fund);
    psbt.update_input_with_descriptor(0, &input)
        .map_err(|e| text!("{}: input: {e:?}", kit.id))?;
    psbt.update_output_with_descriptor(1, &back)
        .map_err(|e| text!("{}: change: {e:?}", kit.id))?;
    Ok(Psbt::from(psbt))
}

/// The wallet's spend signed by test seed `n` alone.
pub(crate) fn cosigned(kit: &TestWallet, n: usize) -> Result<Psbt, Text> {
    cosigned_on(kit, n, NET)
}

/// [`cosigned`] for a wallet made on `network` ([`crate::kits_on`]).
pub(crate) fn cosigned_on(kit: &TestWallet, n: usize, network: Network) -> Result<Psbt, Text> {
    cosigned_edited(kit, n, network, |_| {})
}

/// [`cosigned_on`] with `edit` applied to the unsigned spend before the cosigner signs it.
pub(crate) fn cosigned_edited(
    kit: &TestWallet,
    n: usize,
    network: Network,
    edit: impl FnOnce(&mut faraday_bip::bitcoin::Psbt),
) -> Result<Psbt, Text> {
    let mut signed = unsigned_psbt(kit)?;
    edit(signed.inner_mut());
    sign_by(kit, n, network, signed)
}

/// `psbt`, a spend of `kit`, with test seed `n`'s signatures added.
pub(crate) fn sign_by(
    kit: &TestWallet,
    n: usize,
    network: Network,
    mut signed: Psbt,
) -> Result<Psbt, Text> {
    let c = compute();
    let policy =
        WalletPolicy::parse_any(&c, &kit.descriptor).map_err(|e| text!("{}: {e:?}", kit.id))?;
    let master = master_on(n, network)?;
    // The multisig accounts the test wallets use (BIP-45, and BIP-48 script types 1 to 3): the
    // device works out the keys of a registered wallet's own paths (`KeyRef::extra`), and a script
    // of several keys is signed only for a registered wallet whose script it is.
    let coin = network.coin_type();
    let mut extra = Vec::new();
    for path in [
        format!("m/45'/{coin}'/0'"),
        format!("m/48'/{coin}'/0'/1'"),
        format!("m/48'/{coin}'/0'/2'"),
        format!("m/48'/{coin}'/0'/3'"),
    ] {
        let path: DerivationPath = path.parse().map_err(|e| text!("{e}"))?;
        let xpub = master.derive(&c, &path).to_xpub(&c);
        extra.push((path, xpub));
    }
    let refs: Vec<_> = faraday_keys::psbt::key_refs(&c, &[&master])
        .into_iter()
        .map(|r| r.with_extra(extra.clone()))
        .collect();
    let policies = [policy];
    let context = faraday_psbt::Context {
        network,
        keys: &refs,
        wallets: &policies,
        musig_session: None,
    };
    let done = faraday_keys::psbt::sign(
        &c,
        &mut signed,
        &[&master],
        &[master.fingerprint()],
        (&context, &[]),
        &mut None,
        None,
    )
    .map_err(|e| text!("{}: {e:?}", kit.id))?;
    if done.signed_inputs.is_empty() {
        return Err(text!("{}: the cosigner did not sign", kit.id));
    }
    Ok(signed)
}

/// The MuSig2 test wallet: one aggregate key over the three test seeds' Taproot account keys,
/// every participant signs (BIP-390).
pub(crate) fn musig_policy() -> Result<WalletPolicy, Text> {
    let c = compute();
    let texts = (0..3)
        .map(|n| key(n, "m/86'/1'/0'"))
        .collect::<Result<Vec<Text>, Text>>()?;
    let refs: Vec<&str> = texts.iter().map(|t| t.as_str()).collect();
    WalletPolicy::from_parts(&c, "tr(musig(@0,@1,@2)/**)", &refs).map_err(|e| text!("{e:?}"))
}

fn taproot_account(n: usize) -> Result<Xpub, Text> {
    let c = compute();
    let account = master(n)?
        .account_xpub(&c, faraday_bip::keys::ScriptType::Taproot, 0)
        .map_err(|e| text!("{e:?}"))?;
    Ok(*account.xpub())
}

/// The tweaks from the root aggregate to the output key at chain/index, and the internal key on
/// the way.
fn musig_internal(
    participants: &[faraday_bip::bitcoin::secp256k1::PublicKey],
    index: u32,
) -> Result<faraday_bip::bitcoin::secp256k1::PublicKey, Text> {
    let secp = Secp256k1::verification_only();
    let mut xpub =
        faraday_bip::musig::aggregate_xpub(participants, NET).map_err(|e| text!("{e:?}"))?;
    for step in [0, index] {
        let child = ChildNumber::from_normal_idx(step).map_err(|e| text!("{e}"))?;
        xpub = xpub.ckd_pub(&secp, child).map_err(|e| text!("{e}"))?;
    }
    Ok(xpub.public_key)
}

/// An unsigned spend of the MuSig2 wallet: 0.1 BTC in at its first address, everything less the
/// fee out to the recipient, with the fields a coordinator that speaks BIP-373 fills in.
pub(crate) fn musig_unsigned_psbt() -> Result<Psbt, Text> {
    let c = compute();
    let policy = musig_policy()?;
    let spk = policy.script_at(&c, false, 0).map_err(|e| text!("{e:?}"))?;
    let fund = funding(spk);
    let recipient: Address = RECIPIENT
        .parse::<Address<_>>()
        .map_err(|e| text!("{e}"))?
        .assume_checked();
    let tx = Transaction {
        version: Version::TWO,
        lock_time: LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint {
                txid: fund.compute_txid(),
                vout: 0,
            },
            script_sig: ScriptBuf::new(),
            sequence: Sequence(0xffff_fffd),
            witness: Witness::new(),
        }],
        output: vec![TxOut {
            value: Amount::from_sat(10_000_000 - 1_200),
            script_pubkey: recipient.script_pubkey(),
        }],
    };
    let mut inner = faraday_bip::bitcoin::Psbt::from_unsigned_tx(tx).map_err(|e| text!("{e}"))?;
    inner.inputs[0].witness_utxo = Some(fund.output[0].clone());
    let mut keys = Vec::new();
    for n in 0..3 {
        keys.push(taproot_account(n)?.public_key);
    }
    let participants = faraday_bip::musig::sort_keys(&keys);
    let internal = musig_internal(&participants, 0)?.x_only_public_key().0;
    inner.inputs[0].tap_internal_key = Some(internal);
    let aggregate =
        faraday_bip::musig::aggregate_xpub(&participants, NET).map_err(|e| text!("{e:?}"))?;
    let mut origins = BTreeMap::new();
    origins.insert(
        internal,
        (
            Vec::new(),
            (
                aggregate.fingerprint(),
                DerivationPath::from(vec![
                    ChildNumber::from_normal_idx(0).map_err(|e| text!("{e}"))?,
                    ChildNumber::from_normal_idx(0).map_err(|e| text!("{e}"))?,
                ]),
            ),
        ),
    );
    for n in 0..3 {
        let path: DerivationPath = "m/86'/1'/0'".parse().map_err(|e| text!("{e}"))?;
        origins.insert(
            taproot_account(n)?.public_key.x_only_public_key().0,
            (
                Vec::new(),
                (
                    faraday_bip::bitcoin::bip32::Fingerprint::from(master(n)?.fingerprint().0),
                    path,
                ),
            ),
        );
    }
    inner.inputs[0].tap_key_origins = origins;
    let secp = Secp256k1::verification_only();
    let root =
        faraday_bip::musig::key_agg_with(&secp, &participants).map_err(|e| text!("{e:?}"))?;
    faraday_psbt::musig::write_input_participants(
        &mut inner.inputs[0],
        &faraday_psbt::musig::Participants {
            aggregate: root.public_key(),
            keys: participants,
        },
    );
    Ok(Psbt::from(inner))
}

/// Test seed `n`'s pass over `psbt`, a spend of the MuSig2 wallet, as a cosigner's own device
/// makes it: with no nonce of its in the file, round 1 shares one and keeps its secret in
/// `round`; once every nonce is in, round 2 writes its partial signature with what `round` kept.
/// `seed` is where the round draws its nonces from.
pub(crate) fn musig_pass(
    n: usize,
    mut psbt: Psbt,
    round: &mut Option<faraday_psbt::MusigSession>,
    seed: [u8; 32],
) -> Result<Psbt, Text> {
    let c = compute();
    let master = master(n)?;
    let refs = faraday_keys::psbt::key_refs(&c, &[&master]);
    let policies = [musig_policy()?];
    let view = round.as_ref().map(faraday_psbt::MusigSession::view);
    let context = faraday_psbt::Context {
        network: NET,
        keys: &refs,
        wallets: &policies,
        musig_session: view.as_ref(),
    };
    let seed = zeroize::Zeroizing::new(seed);
    faraday_keys::psbt::sign(
        &c,
        &mut psbt,
        &[&master],
        &[master.fingerprint()],
        (&context, &[]),
        round,
        Some(&seed),
    )
    .map_err(|e| text!("musig pass of seed {n}: {e:?}"))?;
    Ok(psbt)
}
