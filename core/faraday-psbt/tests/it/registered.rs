//! An input spent from a script of several keys is signed only for a
//! registered wallet, and a PSBT that carries its cosigners' extended
//! keys (BIP 174's global xpubs) registers that wallet itself, once the
//! wallet built from them gives every input's and change output's
//! script.

use bitcoin::bip32::{ChildNumber, DerivationPath, Xpub};
use faraday_bip::keys::{Fingerprint, MasterKey, Network, ScriptType};
use faraday_crypto::work::Compute;
use faraday_psbt::{
    Aux, Context, Error, KeyRef, Level, Nonce, OutputKind, OwnWallet, Psbt, RegisterRefusal,
    WarningKind, Wrapper, inspect, register, sign,
};

use crate::common::builder::{
    Build, bip48_path, multisig_policy, single_sig, sorted_multisig, sorted_multisig_change,
};
use crate::common::{ABANDON, LEGAL, ZOO, master};

const NET: Network = Network::Regtest;

/// What a device holding `masters` answers the register's question
/// with: the extended public key a loaded key gives at a path.
fn yours<'a>(
    masters: &'a [&'a MasterKey],
) -> impl Fn(Fingerprint, &DerivationPath) -> Option<Xpub> + 'a {
    move |fp, path| {
        let c = Compute::unchecked();
        masters
            .iter()
            .find(|m| m.fingerprint() == fp)
            .map(|m| m.derive(&c, path).to_xpub(&c))
    }
}

fn sign_now(
    c: &Compute,
    psbt: &mut Psbt,
    keys: &[&MasterKey],
    ctx: &Context,
    accepted: &[WarningKind],
) -> Result<faraday_psbt::SignResult, Error> {
    let selection: Vec<_> = keys.iter().map(|k| k.fingerprint()).collect();
    sign(
        c,
        psbt,
        keys,
        &selection,
        ctx,
        accepted,
        Nonce::LowR,
        Aux::Deterministic,
        &mut None,
        Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
    )
}

/// The three keys' BIP-48 p2wsh account xpubs, written into the PSBT's
/// global map with their origins, the way Sparrow and Bitcoin Core fill
/// a multisig PSBT in.
fn with_global_xpubs(mut psbt: Psbt, masters: &[&MasterKey]) -> Psbt {
    let c = Compute::unchecked();
    let path = bip48_path(NET);
    for m in masters {
        let xpub = m.derive(&c, &path).to_xpub(&c);
        psbt.inner_mut()
            .xpub
            .insert(xpub, (m.fingerprint().into(), path.clone()));
    }
    psbt
}

/// A 2-of-3 spend of the three test keys, `recipient` paid and change
/// back to the wallet's `…/1/0`.
fn two_of_three() -> (MasterKey, MasterKey, MasterKey, Psbt) {
    let c = Compute::unchecked();
    let (abandon, zoo, legal) = (master(ABANDON, NET), master(ZOO, NET), master(LEGAL, NET));
    let recipient = legal
        .account_xpub(&c, ScriptType::NativeSegwit, 0)
        .unwrap()
        .address(false, 3)
        .unwrap()
        .script_pubkey();
    let psbt = sorted_multisig_change(
        &[&abandon, &zoo, &legal],
        2,
        NET,
        100_000,
        &[(recipient, 60_000)],
        39_000,
    );
    (abandon, zoo, legal, psbt)
}

/// Invariant: An input of a several-key script with no registered wallet blocks signing whatever is held, and nothing is written.
/// Regression: The registration check becomes holdable, or the signer writes signatures before refusing.
/// Owner: domain
/// With no wallet registered, the 2-of-3 input is Blocked by the new
/// kind and nothing is signed, whatever is held.
#[test]
fn an_unregistered_two_of_three_input_is_blocked_held_or_not() {
    let c = Compute::unchecked();
    let (abandon, zoo, _, psbt) = two_of_three();
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    let blocked: Vec<_> = insp
        .warnings
        .iter()
        .filter(|w| w.level == Level::Blocked)
        .collect();
    assert_eq!(blocked.len(), 1, "{:?}", insp.warnings);
    assert_eq!(blocked[0].kind, WarningKind::WalletNotRegistered);
    assert_eq!(
        blocked[0].detail,
        faraday_psbt::Detail::WalletNotRegistered { input: 0 }
    );
    for accepted in [Vec::new(), vec![WarningKind::AbsurdFeeRate]] {
        let mut attempt = psbt.clone();
        let r = sign_now(&c, &mut attempt, &[&abandon], &ctx, &accepted);
        assert!(
            matches!(&r, Err(Error::Blocked(kinds)) if kinds == &[WarningKind::WalletNotRegistered]),
            "{r:?}"
        );
        assert_eq!(attempt, psbt, "nothing is written");
    }
    let _ = zoo;
}

/// Invariant: A PSBT's global xpubs offer the wallet they define, whose registration gives the descriptor's addresses, and the spend then signs with its change verified.
/// Regression: The offered wallet takes the wrong threshold, order or paths, so the registered wallet's addresses are not the descriptor's.
/// Owner: domain
/// A PSBT carrying the three cosigners' extended keys offers its wallet:
/// 2 of 3, P2WSH, sorted, every cosigner by fingerprint and path, the
/// loaded one marked. Registering it gives the wallet whose addresses
/// are the descriptor's, and the spend then signs with its change
/// verified.
#[test]
fn a_psbt_with_global_xpubs_registers_its_wallet_and_then_signs() {
    let c = Compute::unchecked();
    let (abandon, zoo, legal, psbt) = two_of_three();
    let mut psbt = with_global_xpubs(psbt, &[&abandon, &zoo, &legal]);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert_eq!(insp.blocked(), vec![WarningKind::WalletNotRegistered]);
    let offer = insp.register.as_ref().expect("the PSBT defines its wallet");
    assert_eq!(offer.threshold, 2);
    assert_eq!(offer.cosigners.len(), 3);
    assert_eq!(offer.wrapper, Wrapper::P2wsh);
    assert!(offer.readings[0].sorted);
    let mut fps: Vec<_> = offer.cosigners.iter().map(|k| k.fingerprint).collect();
    fps.sort_by_key(|f| f.0);
    let mut expected = vec![
        abandon.fingerprint(),
        zoo.fingerprint(),
        legal.fingerprint(),
    ];
    expected.sort_by_key(|f| f.0);
    assert_eq!(fps, expected);
    assert!(offer.cosigners.iter().all(|k| k.path == bip48_path(NET)));
    let ours: Vec<_> = offer
        .cosigners
        .iter()
        .filter(|k| k.ours)
        .map(|k| k.fingerprint)
        .collect();
    assert_eq!(ours, vec![abandon.fingerprint()]);

    let policy =
        register(&c, &psbt, offer, 0, &yours(&[&abandon])).expect("the wallet gives every script");
    let reference = multisig_policy(&[&abandon, &zoo, &legal], 2, NET);
    for change in [false, true] {
        for index in 0..4 {
            assert_eq!(
                policy.script_at(&c, change, index).unwrap(),
                reference.script_at(&c, change, index).unwrap(),
                "the registered wallet's address {change}/{index} is the descriptor's"
            );
        }
    }

    let wallets = [policy];
    let ctx = Context {
        wallets: &wallets,
        ..ctx
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(!insp.has_blocked(), "{:?}", insp.warnings);
    assert_eq!(
        insp.outputs[1].kind,
        OutputKind::WalletChange {
            wallet: 0,
            change: true,
            index: 0
        }
    );
    let r = sign_now(&c, &mut psbt, &[&abandon], &ctx, &[]).expect("now registered");
    assert_eq!(r.signed_inputs.len(), 1);
}

/// Invariant: Global xpubs that do not derive an input's script, or a change output claiming the wallet but paying elsewhere, refuse registration by naming that input or output.
/// Regression: Registration checks the origins' fingerprints only, or skips the change outputs.
/// Owner: domain
/// Global xpubs whose origins name the input's keys but whose keys do
/// not derive them: the register refuses by naming the input. A change
/// output that claims the wallet and pays elsewhere is refused by name
/// too.
#[test]
fn global_xpubs_that_do_not_give_the_scripts_are_refused_by_name() {
    let c = Compute::unchecked();
    let (abandon, zoo, legal, psbt) = two_of_three();
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };

    // Legal's entry carries the xpub of another account under the
    // origin of the one the input uses.
    let mut wrong = with_global_xpubs(psbt.clone(), &[&abandon, &zoo]);
    let h = |i| ChildNumber::from_hardened_idx(i).unwrap();
    let other: DerivationPath = vec![h(48), h(NET.coin_type()), h(1), h(2)].into();
    wrong.inner_mut().xpub.insert(
        legal.derive(&c, &other).to_xpub(&c),
        (legal.fingerprint().into(), bip48_path(NET)),
    );
    let insp = inspect(&c, &wrong, &ctx);
    let offer = insp.register.as_ref().expect("the origins name every key");
    assert_eq!(
        register(&c, &wrong, offer, 0, &yours(&[&abandon])),
        Err(RegisterRefusal::Input(0))
    );

    // The right keys, and change that claims the wallet but pays to the
    // wallet's next address instead.
    let mut moved = with_global_xpubs(psbt, &[&abandon, &zoo, &legal]);
    let reference = multisig_policy(&[&abandon, &zoo, &legal], 2, NET);
    moved.inner_mut().unsigned_tx.output[1].script_pubkey =
        reference.script_at(&c, true, 1).unwrap();
    let insp = inspect(&c, &moved, &ctx);
    let offer = insp
        .register
        .as_ref()
        .expect("the inputs define the wallet");
    assert_eq!(
        register(&c, &moved, offer, 0, &yours(&[&abandon])),
        Err(RegisterRefusal::Output(1))
    );
}

/// Invariant: Without global xpubs for every key of the script no wallet is offered.
/// Regression: A wallet is offered from the input's keys alone, or from part of the cosigners.
/// Owner: domain
/// Without global xpubs nothing defines the wallet: no offer, and the
/// spend stays Blocked.
#[test]
fn without_global_xpubs_no_wallet_is_offered() {
    let c = Compute::unchecked();
    let (abandon, _, _, psbt) = two_of_three();
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(insp.has_blocked());
    assert!(insp.register.is_none());

    // Global xpubs for two of the three keys are not enough either.
    let partial = with_global_xpubs(psbt, &[&abandon, &master(ZOO, NET)]);
    let insp = inspect(&c, &partial, &ctx);
    assert!(insp.register.is_none());
}

/// Invariant: A several-key input naming no loaded key does not block the spend for registration.
/// Regression: Every several-key input is held to registration whether or not a loaded key is in it.
/// Owner: domain
/// An input none of whose keys is loaded here is not this device's to
/// sign, so it does not hold the spend up; the device signs nothing in
/// it either way.
#[test]
fn a_several_key_input_naming_no_loaded_key_is_not_held_to_it() {
    let c = Compute::unchecked();
    let (abandon, zoo, legal) = (master(ABANDON, NET), master(ZOO, NET), master(LEGAL, NET));
    let psbt = sorted_multisig(&[&zoo, &legal, &abandon], 2, NET, 100_000, &[]);
    let other = master(
        "bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon",
        NET,
    );
    let keys = [KeyRef::from_master(&c, &other, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(
        !insp.blocked().contains(&WarningKind::WalletNotRegistered),
        "{:?}",
        insp.warnings
    );
}

/// A key not the person's, under the person's fingerprint: every entry
/// of the PSBT that names `fake`'s fingerprint names `as_fp` instead.
fn relabel(psbt: &mut Psbt, fake: Fingerprint, as_fp: Fingerprint) {
    let (from, to): (bitcoin::bip32::Fingerprint, bitcoin::bip32::Fingerprint) =
        (fake.into(), as_fp.into());
    let inner = psbt.inner_mut();
    for (_, (fp, _)) in inner
        .inputs
        .iter_mut()
        .flat_map(|i| i.bip32_derivation.iter_mut())
        .chain(
            inner
                .outputs
                .iter_mut()
                .flat_map(|o| o.bip32_derivation.iter_mut()),
        )
    {
        if *fp == from {
            *fp = to;
        }
    }
    for (fp, _) in inner.xpub.values_mut() {
        if *fp == from {
            *fp = to;
        }
    }
}

/// The 2-of-3 policy over `keys` at BIP-48 account 0, each key written
/// under the fingerprint given beside it.
fn policy_as(keys: &[(&MasterKey, Fingerprint)]) -> faraday_bip::policy::WalletPolicy {
    let c = Compute::unchecked();
    let path = bip48_path(NET);
    let mut text = String::from("wsh(sortedmulti(2,@0/**,@1/**,@2/**))");
    for (m, fp) in keys {
        let xpub = m.derive(&c, &path).to_xpub(&c);
        text.push_str(&format!("\n[{fp}/{path:#}]{xpub}"));
    }
    faraday_bip::policy::WalletPolicy::parse(&c, &text).unwrap()
}

const OTHER: &str =
    "letter advice cage absurd amount doctor acoustic avoid letter advice cage above";

/// Invariant: A wallet whose key under the person's fingerprint is not theirs is refused, a person holding none of its keys is not its owner, and loaded another way it vouches for no change.
/// Regression: Registration and change trust the fingerprint without deriving the person's key.
/// Owner: domain
/// A coordinator writes its own key under the person's fingerprint: the
/// wallet gives every script of the spend, but none of its keys is the
/// person's, so it is not registered; and the same wallet loaded some
/// other way vouches for no change and signs nothing.
#[test]
fn a_wallet_none_of_whose_keys_is_yours_is_not_registered_and_counts_no_change() {
    let c = Compute::unchecked();
    let (abandon, zoo, legal) = (master(ABANDON, NET), master(ZOO, NET), master(LEGAL, NET));
    let fake = master(OTHER, NET);
    let recipient = legal
        .account_xpub(&c, ScriptType::NativeSegwit, 0)
        .unwrap()
        .address(false, 3)
        .unwrap()
        .script_pubkey();
    let mut psbt = with_global_xpubs(
        sorted_multisig_change(
            &[&fake, &zoo, &legal],
            2,
            NET,
            100_000,
            &[(recipient, 60_000)],
            39_000,
        ),
        &[&fake, &zoo, &legal],
    );
    relabel(&mut psbt, fake.fingerprint(), abandon.fingerprint());
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    let offer = insp.register.as_ref().expect("the origins name every key");
    // The coordinator's key is under the person's fingerprint, so it is
    // refused as a key that claims to be theirs.
    assert!(matches!(
        register(&c, &psbt, offer, 0, &yours(&[&abandon])),
        Err(RegisterRefusal::NotYourKey(_))
    ));
    // And a person who holds none of its fingerprints is not its owner.
    assert_eq!(
        register(&c, &psbt, offer, 0, &yours(&[])),
        Err(RegisterRefusal::NotYours)
    );

    // Loaded as a wallet file instead: its change is not this device's.
    let wallets = [policy_as(&[
        (&fake, abandon.fingerprint()),
        (&zoo, zoo.fingerprint()),
        (&legal, legal.fingerprint()),
    ])];
    let ctx = Context {
        wallets: &wallets,
        ..ctx
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(
        !insp.outputs[1].is_ours(),
        "a wallet without the person's key vouches for no change"
    );
    assert!(insp.blocked().contains(&WarningKind::WalletNotRegistered));
}

/// Invariant: A spend from the second of two registered wallets sharing a key is matched to that wallet and signs.
/// Regression: Wallet matching stops at the first wallet that holds the key.
/// Owner: domain
/// Two wallets on one BIP-48 key, as two multisigs on one device are:
/// a spend from the second is signed with both registered.
#[test]
fn a_spend_from_the_second_of_two_wallets_sharing_a_key_signs() {
    let c = Compute::unchecked();
    let (abandon, zoo, legal) = (master(ABANDON, NET), master(ZOO, NET), master(LEGAL, NET));
    let recipient = legal
        .account_xpub(&c, ScriptType::NativeSegwit, 0)
        .unwrap()
        .address(false, 3)
        .unwrap()
        .script_pubkey();
    let mut psbt = sorted_multisig(&[&abandon, &zoo], 2, NET, 100_000, &[(recipient, 99_000)]);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let wallets = [
        multisig_policy(&[&abandon, &zoo, &legal], 2, NET),
        multisig_policy(&[&abandon, &zoo], 2, NET),
    ];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(!insp.has_blocked(), "{:?}", insp.warnings);
    assert_eq!(insp.multisig.as_ref().unwrap().wallet, Some(1));
    let r = sign_now(&c, &mut psbt, &[&abandon], &ctx, &[]).expect("the second wallet");
    assert_eq!(r.signed_inputs.len(), 1);
}

/// The three keys in an order where their keys at `0/0` sort as they
/// stand and their keys at `1/index` do not: a `multi` wallet whose first
/// address reads as a `sortedmulti` one.
fn sorted_by_chance() -> (Vec<MasterKey>, u32) {
    let c = Compute::unchecked();
    let secp = bitcoin::secp256k1::Secp256k1::verification_only();
    let at = |m: &MasterKey, change: u32, index: u32| {
        m.derive(&c, &bip48_path(NET))
            .to_xpub(&c)
            .derive_pub(
                &secp,
                &[
                    ChildNumber::from_normal_idx(change).unwrap(),
                    ChildNumber::from_normal_idx(index).unwrap(),
                ],
            )
            .unwrap()
            .public_key
            .serialize()
    };
    let words = [ABANDON, ZOO, LEGAL];
    for p in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let ms: Vec<MasterKey> = p.iter().map(|&i| master(words[i], NET)).collect();
        let sorted = |change, index| {
            let k: Vec<_> = ms.iter().map(|m| at(m, change, index)).collect();
            k.windows(2).all(|w| w[0] <= w[1])
        };
        if !sorted(0, 0) {
            continue;
        }
        if let Some(index) = (0..40).find(|&i| !sorted(1, i)) {
            return (ms, index);
        }
    }
    panic!("no order of the three keys sorts at 0/0 alone");
}

/// A spend of the `multi` wallet over `ms` in that order, from its `0/0`,
/// with change to its `1/index` when given.
fn multi_spend(ms: &[MasterKey], change: Option<u32>) -> (faraday_bip::policy::WalletPolicy, Psbt) {
    use faraday_bip::miniscript::descriptor::{Descriptor, DescriptorPublicKey};
    use faraday_bip::miniscript::psbt::PsbtExt;
    let c = Compute::unchecked();
    let path = bip48_path(NET);
    let keys: Vec<String> = ms
        .iter()
        .map(|m| {
            format!(
                "[{}/{path:#}]{}/<0;1>/*",
                m.fingerprint(),
                m.derive(&c, &path).to_xpub(&c)
            )
        })
        .collect();
    let policy = faraday_bip::policy::WalletPolicy::parse_any(
        &c,
        &format!("wsh(multi(2,{}))", keys.join(",")),
    )
    .unwrap();
    let d: Descriptor<DescriptorPublicKey> = policy.to_descriptor().parse().unwrap();
    let chains = d.into_single_descriptors().unwrap();
    let input = chains[0].clone().at_derivation_index(0).unwrap();
    let funding = crate::common::builder::funding_tx(input.script_pubkey(), 100_000);
    let mut output = vec![bitcoin::TxOut {
        value: bitcoin::Amount::from_sat(60_000),
        script_pubkey: bitcoin::ScriptBuf::new_op_return(b"x"),
    }];
    let back = change.map(|i| chains[1].clone().at_derivation_index(i).unwrap());
    if let Some(b) = &back {
        output.push(bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(39_000),
            script_pubkey: b.script_pubkey(),
        });
    }
    let tx = bitcoin::Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: bitcoin::absolute::LockTime::ZERO,
        input: vec![bitcoin::TxIn {
            previous_output: bitcoin::OutPoint::new(funding.compute_txid(), 0),
            script_sig: bitcoin::ScriptBuf::new(),
            sequence: bitcoin::Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: bitcoin::Witness::new(),
        }],
        output,
    };
    let mut psbt = bitcoin::Psbt::from_unsigned_tx(tx).unwrap();
    psbt.inputs[0].witness_utxo = Some(funding.output[0].clone());
    psbt.inputs[0].non_witness_utxo = Some(funding);
    psbt.update_input_with_descriptor(0, &input).unwrap();
    if let Some(b) = &back {
        psbt.update_output_with_descriptor(1, b).unwrap();
    }
    let refs: Vec<&MasterKey> = ms.iter().collect();
    (policy, with_global_xpubs(Psbt::from(psbt), &refs))
}

/// The registration a spend of `ms` offers, with the key of `ms[0]`
/// loaded.
fn offered(ms: &[MasterKey], psbt: &Psbt) -> faraday_psbt::Registration {
    let c = Compute::unchecked();
    let keys = [KeyRef::from_master(&c, &ms[0], 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    inspect(&c, psbt, &ctx)
        .register
        .expect("the PSBT defines its wallet")
}

/// Invariant: Of a multi wallet whose keys sort by chance at the address spent, only the reading that gives the change is offered and registered.
/// Regression: The sorted reading is offered first without checking it gives the change outputs.
/// Owner: domain
/// A `multi` wallet whose keys sort by chance at the address spent, with
/// change at an address where they do not: only the `multi` reading
/// gives the change, so it is the one offered and registered.
#[test]
fn keys_sorted_by_chance_read_as_the_reading_that_gives_the_change() {
    let c = Compute::unchecked();
    let (ms, index) = sorted_by_chance();
    let (policy, psbt) = multi_spend(&ms, Some(index));
    let offer = offered(&ms, &psbt);
    assert_eq!(offer.readings.len(), 1, "{:?}", offer.readings);
    assert!(!offer.readings[0].sorted);
    let refs: Vec<&MasterKey> = ms.iter().collect();
    let registered = register(&c, &psbt, &offer, 0, &yours(&refs)).expect("the multi wallet");
    for i in 0..4 {
        assert_eq!(
            registered.script_at(&c, true, i).unwrap(),
            policy.script_at(&c, true, i).unwrap()
        );
    }
}

/// Invariant: With nothing to tell multi from sortedmulti, both readings are offered, sortedmulti first, and each registers as itself.
/// Regression: One reading is chosen silently, or the chosen index registers the other reading.
/// Owner: domain
/// The same wallet spent with no change: both readings give the spend,
/// so both are offered, `sortedmulti` first, and each registers as
/// itself.
#[test]
fn keys_sorted_by_chance_with_nothing_to_tell_offer_both_readings() {
    let c = Compute::unchecked();
    let (ms, index) = sorted_by_chance();
    let (policy, psbt) = multi_spend(&ms, None);
    let offer = offered(&ms, &psbt);
    assert_eq!(offer.readings.len(), 2);
    assert!(offer.readings[0].sorted && !offer.readings[1].sorted);
    let refs: Vec<&MasterKey> = ms.iter().collect();
    let chosen = register(&c, &psbt, &offer, 1, &yours(&refs)).expect("the multi reading");
    assert_eq!(
        chosen.script_at(&c, true, index).unwrap(),
        policy.script_at(&c, true, index).unwrap()
    );
    let other = register(&c, &psbt, &offer, 0, &yours(&refs)).expect("the sorted reading");
    assert_ne!(
        other.script_at(&c, true, index).unwrap(),
        policy.script_at(&c, true, index).unwrap()
    );
}

/// Invariant: A cosigner whose origin is the master itself names no account and no wallet is offered.
/// Regression: An empty origin path is taken as an account.
/// Owner: domain
/// A key whose origin is the master itself names no account: nothing is
/// offered.
#[test]
fn a_key_at_the_master_is_not_offered() {
    let c = Compute::unchecked();
    let (abandon, zoo, legal, psbt) = two_of_three();
    let mut psbt = with_global_xpubs(psbt, &[&zoo, &legal]);
    let root = DerivationPath::master();
    psbt.inner_mut().xpub.insert(
        abandon.derive(&c, &root).to_xpub(&c),
        (abandon.fingerprint().into(), root),
    );
    let fp: bitcoin::bip32::Fingerprint = abandon.fingerprint().into();
    let leaf: DerivationPath = vec![
        ChildNumber::from_normal_idx(0).unwrap(),
        ChildNumber::from_normal_idx(0).unwrap(),
    ]
    .into();
    for (f, path) in psbt.inner_mut().inputs[0].bip32_derivation.values_mut() {
        if *f == fp {
            *path = leaf.clone();
        }
    }
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(insp.blocked().contains(&WarningKind::WalletNotRegistered));
    assert!(insp.register.is_none());
}

/// BIP-48 p2wsh account `account` on the test network.
fn bip48_account(account: u32) -> DerivationPath {
    let h = |i| ChildNumber::from_hardened_idx(i).unwrap();
    DerivationPath::from(vec![h(48), h(NET.coin_type()), h(account), h(2)])
}

/// A 2-of-3 spend whose PSBT lists the person's real key at account 0
/// and, beside it, a key of someone else's written under the person's
/// fingerprint at account 1: what the person would take for two keys of
/// their own.
fn with_an_impostor() -> (MasterKey, Psbt, bitcoin::secp256k1::PublicKey) {
    let c = Compute::unchecked();
    let (abandon, legal) = (master(ABANDON, NET), master(LEGAL, NET));
    let fake = master(OTHER, NET);
    let mut psbt = with_global_xpubs(
        sorted_multisig(&[&abandon, &fake, &legal], 2, NET, 100_000, &[]),
        &[&abandon, &fake, &legal],
    );
    let leaf = [
        ChildNumber::from_normal_idx(0).unwrap(),
        ChildNumber::from_normal_idx(0).unwrap(),
    ];
    let fake_xpub = fake.derive(&c, &bip48_path(NET)).to_xpub(&c);
    let fake_key = fake_xpub
        .derive_pub(&bitcoin::secp256k1::Secp256k1::verification_only(), &leaf)
        .unwrap()
        .public_key;
    let inner = psbt.inner_mut();
    let as_fp: bitcoin::bip32::Fingerprint = abandon.fingerprint().into();
    inner.inputs[0]
        .bip32_derivation
        .insert(fake_key, (as_fp, bip48_account(1).extend(leaf)));
    inner.xpub.insert(fake_xpub, (as_fp, bip48_account(1)));
    (abandon, psbt, fake_key)
}

/// The keys of the first input's script, in script order.
fn sorted_keys(psbt: &Psbt) -> Vec<bitcoin::secp256k1::PublicKey> {
    let ws = psbt.inner().inputs[0].witness_script.clone().unwrap();
    faraday_psbt::Multisig::parse(&ws)
        .unwrap()
        .keys
        .iter()
        .map(|k| k.inner)
        .collect()
}

/// Invariant: A key under the person's fingerprint that their key does not give is refused by name and never counted as theirs, beside their real key.
/// Regression: Ownership is decided per fingerprint, so the impostor beside the real key passes.
/// Owner: domain
/// A key under the person's fingerprint that the person's key does not
/// give is refused by name, though the person's real key is in the
/// wallet too; and loaded some other way, it is never the person's.
#[test]
fn a_key_under_your_fingerprint_that_is_not_yours_is_refused_and_never_yours() {
    let c = Compute::unchecked();
    let (abandon, psbt, fake_key) = with_an_impostor();
    let script_keys = sorted_keys(&psbt);
    let account1 = abandon.derive(&c, &bip48_account(1)).to_xpub(&c);
    let keys = [KeyRef::from_master(&c, &abandon, 0)
        .unwrap()
        .with_extra(vec![(bip48_account(1), account1)])];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    let offer = insp.register.as_ref().expect("the origins name every key");
    let at = offer
        .cosigners
        .iter()
        .position(|k| k.path == bip48_account(1))
        .unwrap();
    assert_eq!(
        register(&c, &psbt, offer, 0, &yours(&[&abandon])),
        Err(RegisterRefusal::NotYourKey(at))
    );
    let ms = insp.multisig.as_ref().unwrap();
    assert_eq!(
        ms.cosigners.iter().filter(|k| k.ours).count(),
        1,
        "only the real key is the person's"
    );

    // The same wallet loaded from a file: it holds nothing, and the
    // impostor is not the person's.
    let text = format!(
        "wsh(sortedmulti(2,@0/**,@1/**,@2/**))\n[{fp}/{p0:#}]{x0}\n[{fp}/{p1:#}]{x1}\n[{lfp}/{p0:#}]{x2}",
        fp = abandon.fingerprint(),
        p0 = bip48_path(NET),
        p1 = bip48_account(1),
        x0 = abandon.derive(&c, &bip48_path(NET)).to_xpub(&c),
        x1 = master(OTHER, NET).derive(&c, &bip48_path(NET)).to_xpub(&c),
        lfp = master(LEGAL, NET).fingerprint(),
        x2 = master(LEGAL, NET).derive(&c, &bip48_path(NET)).to_xpub(&c),
    );
    let wallets = [faraday_bip::policy::WalletPolicy::parse(&c, &text).unwrap()];
    let ctx = Context {
        wallets: &wallets,
        ..ctx
    };
    assert!(!ctx.holds(&wallets[0]));
    let insp = inspect(&c, &psbt, &ctx);
    assert!(insp.blocked().contains(&WarningKind::WalletNotRegistered));
    let ms = insp.multisig.as_ref().unwrap();
    for (key, cosigner) in script_keys.iter().zip(&ms.cosigners) {
        if *key == fake_key {
            assert!(!cosigner.ours, "the impostor is never the person's");
        }
    }
}

/// Invariant: A key origin of more than sixteen steps is refused in a PSBT and in a wallet, and sixteen is read.
/// Regression: The bound moves by one or one of the PSBT's origin maps is not checked.
/// Owner: domain
/// A key origin of more than sixteen steps is refused, in a PSBT and in
/// a wallet, rather than derived along.
#[test]
fn an_origin_of_more_than_sixteen_steps_is_refused() {
    let c = Compute::unchecked();
    let (abandon, _, _, psbt) = two_of_three();
    let long: DerivationPath = (0..17)
        .map(|i| ChildNumber::from_normal_idx(i).unwrap())
        .collect::<Vec<_>>()
        .into();
    let mut inner = psbt.inner().clone();
    let first = *inner.inputs[0].bip32_derivation.keys().next().unwrap();
    inner.inputs[0]
        .bip32_derivation
        .insert(first, (abandon.fingerprint().into(), long.clone()));
    assert!(matches!(
        Psbt::parse_bytes(&c, &inner.serialize()),
        Err(Error::Parse(_))
    ));
    let sixteen: DerivationPath = (0..16)
        .map(|i| ChildNumber::from_normal_idx(i).unwrap())
        .collect::<Vec<_>>()
        .into();
    inner.inputs[0]
        .bip32_derivation
        .insert(first, (abandon.fingerprint().into(), sixteen));
    assert!(Psbt::parse_bytes(&c, &inner.serialize()).is_ok());

    let xpub = abandon.derive(&c, &long).to_xpub(&c);
    let text = format!("wpkh([{}/{long:#}]{xpub}/<0;1>/*)", abandon.fingerprint());
    assert!(faraday_bip::policy::WalletPolicy::parse_any(&c, &text).is_err());
}

/// Invariant: A taproot leaf of the person's key under another's internal key is a wallet of two keys, and under BIP-341's unspendable point the key alone.
/// Regression: The internal key is ignored, or the unspendable point is counted as a cosigner.
/// Owner: domain
/// A taproot leaf of the person's key under an internal key of someone
/// else's is a wallet of two keys; under BIP 341's unspendable point it
/// is the person's key alone.
#[test]
fn a_taproot_internal_key_counts_unless_it_is_unspendable() {
    use faraday_bip::miniscript::descriptor::{DefiniteDescriptorKey, Descriptor};
    use faraday_bip::miniscript::psbt::PsbtExt;
    let c = Compute::unchecked();
    let (abandon, zoo) = (master(ABANDON, NET), master(ZOO, NET));
    let h = |i| ChildNumber::from_hardened_idx(i).unwrap();
    let n = |i| ChildNumber::from_normal_idx(i).unwrap();
    let path = DerivationPath::from(vec![h(86), h(NET.coin_type()), h(0), n(0), n(0)]);
    let key = |m: &MasterKey| {
        format!(
            "[{}/{path:#}]{}",
            m.fingerprint(),
            crate::common::hex(
                &m.derive(&c, &path)
                    .to_xpub(&c)
                    .public_key
                    .x_only_public_key()
                    .0
                    .serialize()
            )
        )
    };
    let spend = |internal: &str| {
        let d: Descriptor<DefiniteDescriptorKey> = format!("tr({internal},pk({}))", key(&abandon))
            .parse()
            .unwrap();
        let funding = crate::common::builder::funding_tx(d.script_pubkey(), 100_000);
        let tx = bitcoin::Transaction {
            version: bitcoin::transaction::Version::TWO,
            lock_time: bitcoin::absolute::LockTime::ZERO,
            input: vec![bitcoin::TxIn {
                previous_output: bitcoin::OutPoint::new(funding.compute_txid(), 0),
                script_sig: bitcoin::ScriptBuf::new(),
                sequence: bitcoin::Sequence::ENABLE_RBF_NO_LOCKTIME,
                witness: bitcoin::Witness::new(),
            }],
            output: vec![bitcoin::TxOut {
                value: bitcoin::Amount::from_sat(90_000),
                script_pubkey: bitcoin::ScriptBuf::new_op_return(b"x"),
            }],
        };
        let mut p = bitcoin::Psbt::from_unsigned_tx(tx).unwrap();
        p.inputs[0].witness_utxo = Some(funding.output[0].clone());
        p.update_input_with_descriptor(0, &d).unwrap();
        Psbt::from(p)
    };
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    let held = |psbt: &Psbt| {
        inspect(&c, psbt, &ctx)
            .blocked()
            .contains(&WarningKind::WalletNotRegistered)
    };
    assert!(
        held(&spend(&key(&zoo))),
        "someone else's internal key is a second key"
    );
    assert!(
        !held(&spend(
            "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0"
        )),
        "the unspendable point is no key"
    );
}

/// The person's BIP-84 single-key account, `m/84'/coin'/account'`: the
/// extended key every watch-only coordinator of theirs already holds.
fn bip84_path(account: u32) -> DerivationPath {
    let h = |i| ChildNumber::from_hardened_idx(i).unwrap();
    DerivationPath::from(vec![h(84), h(NET.coin_type()), h(account)])
}

/// A 1-of-2 a coordinator writes over the person's BIP-84 account key
/// (account 0; [`planted_text_at`] names another) and a BIP-48 key of its
/// own, each key ending in `tail` (`<0;1>/*`, or one chain and index).
fn planted_text(abandon: &MasterKey, attacker: &MasterKey, tail: &str) -> String {
    planted_text_at(abandon, attacker, tail, 0)
}

fn planted_text_at(abandon: &MasterKey, attacker: &MasterKey, tail: &str, account: u32) -> String {
    let c = Compute::unchecked();
    format!(
        "wsh(sortedmulti(1,[{}/{:#}]{}/{tail},[{}/{:#}]{}/{tail}))",
        abandon.fingerprint(),
        bip84_path(account),
        abandon.derive(&c, &bip84_path(account)).to_xpub(&c),
        attacker.fingerprint(),
        bip48_path(NET),
        attacker.derive(&c, &bip48_path(NET)).to_xpub(&c),
    )
}

fn planted(abandon: &MasterKey, attacker: &MasterKey) -> faraday_bip::policy::WalletPolicy {
    let c = Compute::unchecked();
    faraday_bip::policy::WalletPolicy::parse_any(&c, &planted_text(abandon, attacker, "<0;1>/*"))
        .expect("nothing refuses a multisig over a single-key account")
}

/// The planted wallet at `chain/index`, as rust-miniscript writes it.
fn planted_at(
    abandon: &MasterKey,
    attacker: &MasterKey,
    chain: u32,
    index: u32,
) -> faraday_bip::miniscript::descriptor::Descriptor<
    faraday_bip::miniscript::descriptor::DefiniteDescriptorKey,
> {
    planted_text(abandon, attacker, &format!("{chain}/{index}"))
        .parse()
        .unwrap()
}

/// `psbt` with an output of `value` to the planted wallet's `1/0`, its
/// key origins filled in by rust-miniscript.
fn pay_planted(psbt: Psbt, abandon: &MasterKey, attacker: &MasterKey, value: u64) -> Psbt {
    use faraday_bip::miniscript::psbt::PsbtExt;
    let d = planted_at(abandon, attacker, 1, 0);
    let mut inner = psbt.inner().clone();
    inner.unsigned_tx.output.push(bitcoin::TxOut {
        value: bitcoin::Amount::from_sat(value),
        script_pubkey: d.script_pubkey(),
    });
    inner.outputs.push(bitcoin::psbt::Output::default());
    let last = inner.outputs.len() - 1;
    inner.update_output_with_descriptor(last, &d).unwrap();
    Psbt::from(inner)
}

/// Invariant: An output to a loaded wallet that mixes the person's account key with another's is a transfer counted as sent with a caution, not change.
/// Regression: A wallet holding the person's account key is taken as that account, so the output reads as change.
/// Owner: domain
/// A wallet description a coordinator planted, a 1-of-2 over the
/// person's own BIP-84 account key and a key of its own, arrives by file
/// (here, already among the loaded wallets). A spend of the person's
/// single-key coins that sends the rest to that wallet pays someone
/// else: the output is not change, and the amount sent counts it.
#[test]
fn an_output_to_a_planted_wallet_over_your_single_key_account_is_not_change() {
    let c = Compute::unchecked();
    let (abandon, attacker) = (master(ABANDON, NET), master(OTHER, NET));
    let wallets = [planted(&abandon, &attacker)];
    let recipient = master(ZOO, NET)
        .account_xpub(&c, ScriptType::NativeSegwit, 0)
        .unwrap()
        .address(false, 0)
        .unwrap()
        .script_pubkey();
    let mut b = Build::new(ScriptType::NativeSegwit, NET);
    b.recipients.push((recipient, 60_000));
    let psbt = pay_planted(single_sig(&abandon, &b), &abandon, &attacker, 39_000);
    assert_eq!(
        psbt.inner().unsigned_tx.output[1].script_pubkey,
        wallets[0].script_at(&c, true, 0).unwrap(),
        "Faraday and rust-miniscript write the planted wallet's script alike"
    );
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(
        !insp.outputs[1].is_ours(),
        "the planted wallet's output reads as {:?}; warnings {:?}",
        insp.outputs[1].kind,
        insp.warnings
    );
    assert_eq!(insp.change_total.to_sat(), 0);
    assert_eq!(
        insp.amount_to_others.to_sat(),
        99_000,
        "the amount sent counts the 39,000 to the planted wallet"
    );
    // It reads as a payment into another wallet, said with a Caution,
    // and the spend is not stopped for it.
    assert!(
        matches!(
            insp.outputs[1].kind,
            OutputKind::Transfer {
                to: OwnWallet::Registered(0),
                change: true,
                index: 0
            }
        ),
        "{:?}",
        insp.outputs[1].kind
    );
    assert_eq!(insp.outputs[1].own, Some(OwnWallet::Registered(0)));
    assert!(
        insp.warnings
            .iter()
            .any(|w| w.kind == WarningKind::TransferToOwnWallet && w.level == Level::Caution)
    );
    assert!(
        insp.warnings.iter().all(|w| w.level < Level::Danger),
        "{:?}",
        insp.warnings
    );
}

/// Invariant: A planted wallet registered from the PSBT does not make the person's single-key coins sent to it change.
/// Regression: Change is any output of a registered wallet, whatever the spent coins came from.
/// Owner: domain
/// The same wallet brought by the PSBT itself: a dust coin of the
/// planted wallet is added as a second input and the PSBT carries both
/// keys as global xpubs, so the wallet is offered for registration. Once
/// registered, the person's single-key coins sent to it are still not
/// change: the planted wallet is not what those coins were spent from.
#[test]
fn a_planted_wallet_registered_from_the_psbt_does_not_make_your_coins_its_change() {
    use faraday_bip::miniscript::psbt::PsbtExt;
    let c = Compute::unchecked();
    let (abandon, attacker) = (master(ABANDON, NET), master(OTHER, NET));
    let recipient = master(ZOO, NET)
        .account_xpub(&c, ScriptType::NativeSegwit, 0)
        .unwrap()
        .address(false, 0)
        .unwrap()
        .script_pubkey();
    let mut b = Build::new(ScriptType::NativeSegwit, NET);
    b.recipients.push((recipient, 60_000));
    let psbt = pay_planted(single_sig(&abandon, &b), &abandon, &attacker, 40_000);
    // The output states the coordinator's own key's origin only: the
    // person's would be a single-key change claim the device refuses
    // before any wallet is offered.
    let mut inner = psbt.inner().clone();
    let theirs: bitcoin::bip32::Fingerprint = attacker.fingerprint().into();
    inner.outputs[1]
        .bip32_derivation
        .retain(|_, (fp, _)| *fp == theirs);
    let psbt = Psbt::from(inner);

    // The dust coin at the planted wallet's 0/0.
    let d = planted_at(&abandon, &attacker, 0, 0);
    let funding = crate::common::builder::funding_tx(d.script_pubkey(), 1_000);
    let mut inner = psbt.inner().clone();
    inner.unsigned_tx.input.push(bitcoin::TxIn {
        previous_output: bitcoin::OutPoint::new(funding.compute_txid(), 0),
        script_sig: bitcoin::ScriptBuf::new(),
        sequence: bitcoin::Sequence::ENABLE_RBF_NO_LOCKTIME,
        witness: bitcoin::Witness::new(),
    });
    inner.inputs.push(bitcoin::psbt::Input {
        witness_utxo: Some(funding.output[0].clone()),
        non_witness_utxo: Some(funding.clone()),
        ..Default::default()
    });
    inner.update_input_with_descriptor(1, &d).unwrap();
    for (m, path) in [(&abandon, bip84_path(0)), (&attacker, bip48_path(NET))] {
        let xpub = m.derive(&c, &path).to_xpub(&c);
        inner.xpub.insert(xpub, (m.fingerprint().into(), path));
    }
    let psbt = Psbt::from(inner);

    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    let offer = insp
        .register
        .as_ref()
        .unwrap_or_else(|| panic!("no wallet offered; warnings {:?}", insp.warnings));
    let wallet = register(&c, &psbt, offer, 0, &yours(&[&abandon]))
        .expect("the planted wallet gives the spend's scripts");
    let wallets = [wallet];
    let ctx = Context {
        wallets: &wallets,
        ..ctx
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(
        !insp.outputs[1].is_ours(),
        "the planted wallet's output reads as {:?}; warnings {:?}",
        insp.outputs[1].kind,
        insp.warnings
    );
    assert_eq!(
        insp.amount_to_others.to_sat(),
        100_000,
        "the 40,000 of the person's coins sent to the planted wallet count as sent"
    );
}

/// Invariant: A replacement moving the person's change into a planted wallet is not judged only a fee raise.
/// Regression: The bump judge compares outputs by ownership flag alone, so change moved to a wallet of the person's key still counts as the same change.
/// Owner: domain
/// A replacement that moves the person's change into the planted wallet
/// and takes 1,000 more fee is not "only the fee is raised": the change
/// left the person's own wallet.
#[test]
fn a_replacement_moving_change_into_a_planted_wallet_is_more_than_a_fee_bump() {
    use faraday_psbt::bump::{self, Outcome};
    use faraday_psbt::diff::Side;
    let c = Compute::unchecked();
    let (abandon, attacker) = (master(ABANDON, NET), master(OTHER, NET));
    // Over the person's second BIP-84 account, so that the original's
    // change, at the first, is theirs on both sides.
    let at_1 = |tail: &str| planted_text_at(&abandon, &attacker, tail, 1);
    let wallets = [faraday_bip::policy::WalletPolicy::parse_any(&c, &at_1("<0;1>/*")).unwrap()];
    let recipient = master(ZOO, NET)
        .account_xpub(&c, ScriptType::NativeSegwit, 0)
        .unwrap()
        .address(false, 0)
        .unwrap()
        .script_pubkey();
    let mut b = Build::new(ScriptType::NativeSegwit, NET);
    b.recipients.push((recipient, 50_000));
    b.change = Some(49_000);
    let original = single_sig(&abandon, &b);
    b.change = None;
    let replacement = {
        use faraday_bip::miniscript::psbt::PsbtExt;
        let d: faraday_bip::miniscript::descriptor::Descriptor<
            faraday_bip::miniscript::descriptor::DefiniteDescriptorKey,
        > = at_1("1/0").parse().unwrap();
        let mut inner = single_sig(&abandon, &b).inner().clone();
        inner.unsigned_tx.output.push(bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(48_000),
            script_pubkey: d.script_pubkey(),
        });
        inner.outputs.push(bitcoin::psbt::Output::default());
        inner.update_output_with_descriptor(1, &d).unwrap();
        Psbt::from(inner)
    };

    let keys = [KeyRef::from_master(&c, &abandon, 0)
        .unwrap()
        .with_extra(vec![(
            bip84_path(1),
            abandon.derive(&c, &bip84_path(1)).to_xpub(&c),
        )])];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let (io, ir) = (
        inspect(&c, &original, &ctx),
        inspect(&c, &replacement, &ctx),
    );
    assert!(io.outputs[1].is_ours(), "{:?}", io.outputs[1].kind);
    let side = |psbt, inspection| Side {
        psbt,
        inspection,
        psbt_version: Some(0),
    };
    let judged = bump::judge(
        side(&original, &io),
        side(&replacement, &ir),
        &[abandon.fingerprint()],
    )
    .expect("one input in common: a replacement");
    assert!(
        matches!(ir.outputs[1].kind, OutputKind::Transfer { .. }),
        "{:?}",
        ir.outputs[1].kind
    );
    assert_ne!(
        judged.result,
        Outcome::OnlyFee,
        "the replacement's change went to the planted wallet; lines {:?}",
        judged.lines
    );
}

/// Invariant: The person's own change stays change, named as their account, beside a planted wallet over that account.
/// Regression: Any wallet over the account captures its change as a transfer.
/// Owner: domain
/// A planted wallet over the person's BIP-84 account does not take away
/// their own change: a single-key payment with change to the account's
/// `1/0` still reads that output as the person's change.
#[test]
fn your_own_change_stays_change_beside_a_planted_wallet_over_its_account() {
    let c = Compute::unchecked();
    let (abandon, attacker) = (master(ABANDON, NET), master(OTHER, NET));
    let wallets = [planted(&abandon, &attacker)];
    let recipient = master(ZOO, NET)
        .account_xpub(&c, ScriptType::NativeSegwit, 0)
        .unwrap()
        .address(false, 0)
        .unwrap()
        .script_pubkey();
    let mut b = Build::new(ScriptType::NativeSegwit, NET);
    b.recipients.push((recipient, 60_000));
    b.change = Some(39_000);
    let psbt = single_sig(&abandon, &b);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(
        matches!(
            insp.outputs[1].kind,
            OutputKind::Change {
                change: true,
                index: 0,
                ..
            }
        ),
        "the person's own change reads as {:?}; warnings {:?}",
        insp.outputs[1].kind,
        insp.warnings
    );
    assert_eq!(
        insp.outputs[1].own,
        Some(OwnWallet::Account {
            key: abandon.fingerprint(),
            path: account_path(84),
        })
    );
    assert_eq!(insp.outputs[0].own, None, "a recipient names no wallet");
    assert_eq!(insp.amount_to_others.to_sat(), 60_000);
}

fn recipient_zoo() -> bitcoin::ScriptBuf {
    let c = Compute::unchecked();
    master(ZOO, NET)
        .account_xpub(&c, ScriptType::NativeSegwit, 0)
        .unwrap()
        .address(false, 0)
        .unwrap()
        .script_pubkey()
}

/// Invariant: Single-key coins sent to a registered multisig of the person's are a transfer counted as sent, with a caution and nothing blocked.
/// Regression: The output is taken as change, or the transfer is blocked.
/// Owner: domain
/// Coins of the person's single-key account sent on to a registered
/// multisig of theirs are a payment into another wallet: it counts as
/// sent and carries a Caution, and nothing is blocked.
#[test]
fn a_consolidation_into_your_registered_multisig_is_a_transfer_with_a_caution() {
    use crate::common::builder::with_multisig_output;
    let c = Compute::unchecked();
    let (abandon, zoo) = (master(ABANDON, NET), master(ZOO, NET));
    let wallets = [multisig_policy(&[&abandon, &zoo], 2, NET)];
    let mut b = Build::new(ScriptType::NativeSegwit, NET);
    b.recipients.push((recipient_zoo(), 60_000));
    let psbt = with_multisig_output(single_sig(&abandon, &b), &[&abandon, &zoo], 2, NET, 39_000);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(
        matches!(
            insp.outputs[1].kind,
            OutputKind::Transfer {
                to: OwnWallet::Registered(0),
                ..
            }
        ),
        "{:?}; warnings {:?}",
        insp.outputs[1].kind,
        insp.warnings
    );
    assert_eq!(insp.outputs[1].own, Some(OwnWallet::Registered(0)));
    assert_eq!(insp.amount_to_others.to_sat(), 99_000);
    assert!(
        insp.warnings
            .iter()
            .any(|w| w.kind == WarningKind::TransferToOwnWallet && w.level == Level::Caution)
    );
    assert!(
        insp.warnings.iter().all(|w| w.level < Level::Danger),
        "{:?}",
        insp.warnings
    );
    assert!(!insp.has_blocked());
}

/// Invariant: A multisig spending only to its own change is a self-transfer with nothing sent.
/// Regression: Wallet change is counted as sent.
/// Owner: domain
/// A multisig spending to itself is still a transfer between the
/// person's own addresses: every output is theirs and nothing is sent.
#[test]
fn a_multisig_spending_to_itself_is_still_a_self_transfer() {
    let c = Compute::unchecked();
    let (abandon, zoo, legal) = (master(ABANDON, NET), master(ZOO, NET), master(LEGAL, NET));
    let masters = [&abandon, &zoo, &legal];
    let wallets = [multisig_policy(&masters, 2, NET)];
    let psbt = sorted_multisig_change(&masters, 2, NET, 100_000, &[], 99_000);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(insp.is_self_transfer, "{:?}", insp.outputs);
    assert_eq!(insp.amount_to_others.to_sat(), 0);
}

/// Invariant: Change written to the other of two multisigs on one account is a transfer to that wallet and counts as sent.
/// Regression: Any registered wallet's output counts as change of the spend.
/// Owner: domain
/// Two registered multisigs sharing one BIP-48 account: spending one
/// with change written to the other pays another wallet of the person's.
#[test]
fn change_to_the_other_of_two_multisigs_on_one_account_is_a_transfer() {
    use crate::common::builder::with_multisig_output;
    let c = Compute::unchecked();
    let (abandon, zoo, legal) = (master(ABANDON, NET), master(ZOO, NET), master(LEGAL, NET));
    let three = [&abandon, &zoo, &legal];
    let two = [&abandon, &zoo];
    let wallets = [
        multisig_policy(&three, 2, NET),
        multisig_policy(&two, 2, NET),
    ];
    let spent = sorted_multisig(&three, 2, NET, 100_000, &[(recipient_zoo(), 60_000)]);
    let psbt = with_multisig_output(spent, &two, 2, NET, 39_000);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(
        matches!(
            insp.outputs[1].kind,
            OutputKind::Transfer {
                to: OwnWallet::Registered(1),
                ..
            }
        ),
        "{:?}; warnings {:?}",
        insp.outputs[1].kind,
        insp.warnings
    );
    assert_eq!(insp.amount_to_others.to_sat(), 99_000);
}

/// `psbt` with an output of `value` to the definite descriptor `text`, its
/// key origins filled in by rust-miniscript.
fn pay_descriptor(psbt: Psbt, text: &str, value: u64) -> Psbt {
    use faraday_bip::miniscript::psbt::PsbtExt;
    let d: faraday_bip::miniscript::descriptor::Descriptor<
        faraday_bip::miniscript::descriptor::DefiniteDescriptorKey,
    > = text.parse().unwrap();
    let mut inner = psbt.inner().clone();
    inner.unsigned_tx.output.push(bitcoin::TxOut {
        value: bitcoin::Amount::from_sat(value),
        script_pubkey: d.script_pubkey(),
    });
    inner.outputs.push(bitcoin::psbt::Output::default());
    let last = inner.outputs.len() - 1;
    inner.update_output_with_descriptor(last, &d).unwrap();
    Psbt::from(inner)
}

fn account_path(purpose: u32) -> DerivationPath {
    let h = |i| ChildNumber::from_hardened_idx(i).unwrap();
    DerivationPath::from(vec![h(purpose), h(NET.coin_type()), h(0)])
}

/// Spends the person's single-key coin of `script_type` and sends the
/// rest to the one-key wallet `template` (`KEY` is the person's account
/// key) at its `1/0`, with that wallet registered; the output's reading
/// and the amount sent.
fn rest_to_one_key_wallet(
    script_type: ScriptType,
    purpose: u32,
    template: &str,
) -> (OutputKind, u64) {
    let c = Compute::unchecked();
    let abandon = master(ABANDON, NET);
    let origin = |tail: &str| {
        format!(
            "[{}/{:#}]{}/{tail}",
            abandon.fingerprint(),
            account_path(purpose),
            abandon.derive(&c, &account_path(purpose)).to_xpub(&c)
        )
    };
    let key = |tail: &str| template.replace("KEY", &origin(tail));
    let wallets =
        [faraday_bip::policy::WalletPolicy::parse_any(&c, &key("<0;1>/*")).expect("a wallet")];
    let mut b = Build::new(script_type, NET);
    b.recipients.push((recipient_zoo(), 60_000));
    let psbt = pay_descriptor(single_sig(&abandon, &b), &key("1/0"), 39_000);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    (insp.outputs[1].kind.clone(), insp.amount_to_others.to_sat())
}

/// Invariant: A taproot wallet over the person's account key with another's internal key is not that account: its output is sent.
/// Regression: The account match ignores the internal key.
/// Owner: domain
/// A taproot wallet over the person's BIP-86 account key with another
/// key of the coordinator's as its internal key is not that account:
/// change to it is a transfer and counts as sent.
#[test]
fn change_to_a_taproot_wallet_with_another_internal_key_is_not_change() {
    let g = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";
    let (kind, sent) = rest_to_one_key_wallet(ScriptType::Taproot, 86, &format!("tr({g},pk(KEY))"));
    assert!(matches!(kind, OutputKind::Transfer { .. }), "{kind:?}");
    assert_eq!(sent, 99_000);
}

/// Invariant: A one-key wallet over the account with a timelock is not that account: its output is sent.
/// Regression: The account match looks at the key and not the script.
/// Owner: domain
/// A one-key wallet over the person's BIP-84 account whose coins are
/// locked until a far height is not that account either.
#[test]
fn change_to_a_timelocked_one_key_wallet_over_your_account_is_not_change() {
    let (kind, sent) = rest_to_one_key_wallet(
        ScriptType::NativeSegwit,
        84,
        "wsh(and_v(v:pk(KEY),after(900000)))",
    );
    assert!(matches!(kind, OutputKind::Transfer { .. }), "{kind:?}");
    assert_eq!(sent, 99_000);
}

/// Invariant: A one-key wallet over the account whose script is not the one its purpose names is not that account.
/// Regression: The account match ignores the script type its purpose names.
/// Owner: domain
/// A one-key wallet whose script is not the one its key's purpose names
/// is a wallet of its own: the rest of a BIP-84 spend sent to a taproot
/// wallet over the BIP-84 key is sent, not change.
#[test]
fn change_to_a_wallet_of_another_script_type_over_your_account_is_not_change() {
    for template in ["tr(KEY)", "pkh(KEY)", "sh(wpkh(KEY))"] {
        let (kind, sent) = rest_to_one_key_wallet(ScriptType::NativeSegwit, 84, template);
        assert!(
            matches!(kind, OutputKind::Transfer { .. }),
            "{template}: {kind:?}"
        );
        assert_eq!(sent, 99_000, "{template}");
    }
    let (kind, sent) = rest_to_one_key_wallet(ScriptType::Taproot, 86, "wpkh(KEY)");
    assert!(matches!(kind, OutputKind::Transfer { .. }), "{kind:?}");
    assert_eq!(sent, 99_000);
}

/// Invariant: An unsigned one-key script input beside the person's account does not turn the account's change into a transfer.
/// Regression: Any input not of the account makes its change unverified.
/// Owner: domain
/// A one-key miniscript coin the signer leaves unsigned, spent beside the
/// person's account, does not turn the account's own change into a
/// payment to another of their wallets.
#[test]
fn an_unsigned_one_key_script_input_beside_your_account_leaves_its_change_verified() {
    use faraday_bip::miniscript::psbt::PsbtExt;
    let c = Compute::unchecked();
    let abandon = master(ABANDON, NET);
    let mut b = Build::new(ScriptType::NativeSegwit, NET);
    b.recipients.push((recipient_zoo(), 60_000));
    b.change = Some(39_000);
    let mine = single_sig(&abandon, &b);
    let d: faraday_bip::miniscript::descriptor::Descriptor<
        faraday_bip::miniscript::descriptor::DefiniteDescriptorKey,
    > = format!(
        "wsh(and_v(v:pk([{}/{:#}]{}/0/7),after(900000)))",
        abandon.fingerprint(),
        bip84_path(5),
        abandon.derive(&c, &bip84_path(5)).to_xpub(&c)
    )
    .parse()
    .unwrap();
    let funding = crate::common::builder::funding_tx(d.script_pubkey(), 50_000);
    let mut inner = mine.inner().clone();
    inner.unsigned_tx.input.push(bitcoin::TxIn {
        previous_output: bitcoin::OutPoint::new(funding.compute_txid(), 0),
        script_sig: bitcoin::ScriptBuf::new(),
        sequence: bitcoin::Sequence::ENABLE_RBF_NO_LOCKTIME,
        witness: bitcoin::Witness::new(),
    });
    inner.inputs.push(bitcoin::psbt::Input {
        witness_utxo: Some(funding.output[0].clone()),
        non_witness_utxo: Some(funding),
        ..Default::default()
    });
    inner.update_input_with_descriptor(1, &d).unwrap();
    let psbt = Psbt::from(inner);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(
        matches!(insp.outputs[1].kind, OutputKind::Change { .. }),
        "{:?}; warnings {:?}",
        insp.outputs[1].kind,
        insp.warnings
    );
}

/// Invariant: With no input the person's, an output to another loaded account reads as that account's own, not a transfer, and nothing is signed.
/// Regression: The transfer rule runs when no input is the person's.
/// Owner: domain
/// Two keys are loaded and the only input carries no coin data, so none
/// of it is the person's and nothing is signed: an output to the second
/// key's account reads as before, as that account's own output, not as a
/// payment to another wallet.
#[test]
fn an_output_to_your_other_account_reads_as_before_when_no_input_is_yours() {
    let c = Compute::unchecked();
    let (abandon, other) = (master(ABANDON, NET), master(OTHER, NET));
    let mut b = Build::new(ScriptType::NativeSegwit, NET);
    b.recipients.push((recipient_zoo(), 60_000));
    let mut inner = single_sig(&abandon, &b).inner().clone();
    inner.inputs[0] = bitcoin::psbt::Input::default();
    let to = format!(
        "wpkh([{}/{:#}]{}/0/1)",
        other.fingerprint(),
        account_path(84),
        other.derive(&c, &account_path(84)).to_xpub(&c)
    );
    let mut psbt = pay_descriptor(Psbt::from(inner), &to, 39_000);
    let keys = [
        KeyRef::from_master(&c, &abandon, 0).unwrap(),
        KeyRef::from_master(&c, &other, 0).unwrap(),
    ];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(
        matches!(
            insp.outputs[1].kind,
            OutputKind::Change { .. } | OutputKind::WalletChange { .. }
        ),
        "{:?}; warnings {:?}",
        insp.outputs[1].kind,
        insp.warnings
    );
    assert!(
        insp.warnings
            .iter()
            .all(|w| w.kind != WarningKind::TransferToOwnWallet),
        "{:?}",
        insp.warnings
    );
    let signed = sign_now(&c, &mut psbt, &[&abandon, &other], &ctx, &[]);
    assert!(
        signed.map_or(true, |r| r.signed_inputs.is_empty()),
        "something was signed"
    );
}

/// Invariant: A signed one-key multi coin of the person's with the rest sent to a planted wallet is a transfer counted as sent.
/// Regression: Inputs outside the account are skipped when deciding what the spend comes from.
/// Owner: domain
/// An unregistered one-key `multi` coin at a loaded key is signed, so with
/// the rest sent to a registered wallet over the person's account it is a
/// payment to another wallet and counts as sent.
#[test]
fn a_one_of_one_multi_coin_of_yours_makes_a_planted_wallet_no_change() {
    use faraday_bip::miniscript::psbt::PsbtExt;
    let c = Compute::unchecked();
    let (abandon, attacker) = (master(ABANDON, NET), master(OTHER, NET));
    let wallets = [planted(&abandon, &attacker)];
    let d: faraday_bip::miniscript::descriptor::Descriptor<
        faraday_bip::miniscript::descriptor::DefiniteDescriptorKey,
    > = format!(
        "wsh(multi(1,[{}/{:#}]{}/0/7))",
        abandon.fingerprint(),
        bip84_path(5),
        abandon.derive(&c, &bip84_path(5)).to_xpub(&c)
    )
    .parse()
    .unwrap();
    let funding = crate::common::builder::funding_tx(d.script_pubkey(), 100_000);
    let tx = bitcoin::Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: bitcoin::absolute::LockTime::ZERO,
        input: vec![bitcoin::TxIn {
            previous_output: bitcoin::OutPoint::new(funding.compute_txid(), 0),
            script_sig: bitcoin::ScriptBuf::new(),
            sequence: bitcoin::Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: bitcoin::Witness::new(),
        }],
        output: vec![bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(60_000),
            script_pubkey: recipient_zoo(),
        }],
    };
    let mut inner = bitcoin::Psbt::from_unsigned_tx(tx).unwrap();
    inner.inputs[0].witness_utxo = Some(funding.output[0].clone());
    inner.inputs[0].non_witness_utxo = Some(funding);
    inner.update_input_with_descriptor(0, &d).unwrap();
    let psbt = pay_planted(Psbt::from(inner), &abandon, &attacker, 39_000);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(
        matches!(insp.outputs[1].kind, OutputKind::Transfer { .. }),
        "{:?}; warnings {:?}",
        insp.outputs[1].kind,
        insp.warnings
    );
    assert_eq!(insp.amount_to_others.to_sat(), 99_000);
}

/// Invariant: A registered one-key wallet matching its account's purpose and script stays change, for BIP-44, 49 and 86.
/// Regression: The purpose-to-script table drops or swaps a purpose.
/// Owner: domain
/// Matching one-key wallets at the account's own script type, of each
/// purpose, still read as change.
#[test]
fn change_to_your_own_registered_wallets_of_every_purpose_stays_change() {
    for (script_type, purpose, template) in [
        (ScriptType::Legacy, 44, "pkh(KEY)"),
        (ScriptType::NestedSegwit, 49, "sh(wpkh(KEY))"),
        (ScriptType::Taproot, 86, "tr(KEY)"),
    ] {
        let (kind, sent) = rest_to_one_key_wallet(script_type, purpose, template);
        assert!(
            matches!(
                kind,
                OutputKind::Change { .. } | OutputKind::WalletChange { .. }
            ),
            "{template}: {kind:?}"
        );
        assert_eq!(sent, 60_000, "{template}");
    }
}

/// Invariant: Coins signed from outside the loaded accounts, with the rest sent to a planted wallet, make that output a transfer.
/// Regression: Coins outside the accounts are not counted as what the spend comes from.
/// Owner: domain
/// A coin of the person's at a path outside the loaded accounts is one
/// the signer signs. With the rest sent to a planted wallet, nothing
/// verifies it as the wallet spent, so the output counts as sent.
#[test]
fn coins_signed_from_outside_the_loaded_accounts_make_a_planted_wallet_no_change() {
    let c = Compute::unchecked();
    let (abandon, attacker) = (master(ABANDON, NET), master(OTHER, NET));
    let wallets = [planted(&abandon, &attacker)];
    let path = bip84_path(5).extend([
        ChildNumber::from_normal_idx(0).unwrap(),
        ChildNumber::from_normal_idx(0).unwrap(),
    ]);
    let pk = abandon.derive(&c, &path).to_xpub(&c).public_key;
    let script = bitcoin::ScriptBuf::new_p2wpkh(
        &bitcoin::PublicKey::new(pk)
            .wpubkey_hash()
            .expect("compressed"),
    );
    let funding = crate::common::builder::funding_tx(script, 100_000);
    let tx = bitcoin::Transaction {
        version: bitcoin::transaction::Version::TWO,
        lock_time: bitcoin::absolute::LockTime::ZERO,
        input: vec![bitcoin::TxIn {
            previous_output: bitcoin::OutPoint::new(funding.compute_txid(), 0),
            script_sig: bitcoin::ScriptBuf::new(),
            sequence: bitcoin::Sequence::ENABLE_RBF_NO_LOCKTIME,
            witness: bitcoin::Witness::new(),
        }],
        output: vec![bitcoin::TxOut {
            value: bitcoin::Amount::from_sat(60_000),
            script_pubkey: recipient_zoo(),
        }],
    };
    let mut inner = bitcoin::Psbt::from_unsigned_tx(tx).unwrap();
    inner.inputs[0].witness_utxo = Some(funding.output[0].clone());
    inner.inputs[0].non_witness_utxo = Some(funding);
    inner.inputs[0]
        .bip32_derivation
        .insert(pk, (abandon.fingerprint().into(), path));
    let psbt = pay_planted(Psbt::from(inner), &abandon, &attacker, 39_000);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    assert!(
        matches!(insp.outputs[1].kind, OutputKind::Transfer { .. }),
        "{:?}; warnings {:?}",
        insp.outputs[1].kind,
        insp.warnings
    );
    assert_eq!(insp.amount_to_others.to_sat(), 99_000);
}

/// Invariant: A replacement adding the person's coin and paying it all to the wallet of the original's change is not only a fee raise.
/// Regression: The bump judge keeps an output's original reading as change after a coin of the person's is added.
/// Owner: domain
/// A replacement that adds a coin of the person's and sends everything to
/// the planted wallet the original took its change at is not "only the
/// fee is raised": the output is a payment now, not the original's change.
#[test]
fn a_replacement_adding_your_coin_and_paying_it_all_to_the_wallet_is_not_a_fee_bump() {
    use faraday_bip::miniscript::psbt::PsbtExt;
    use faraday_psbt::bump::{self, Outcome};
    use faraday_psbt::diff::Side;
    let c = Compute::unchecked();
    let (abandon, attacker) = (master(ABANDON, NET), master(OTHER, NET));
    let wallets = [planted(&abandon, &attacker)];
    let w_coin = planted_at(&abandon, &attacker, 0, 0);
    let w_out = planted_at(&abandon, &attacker, 1, 0);
    let funding = crate::common::builder::funding_tx(w_coin.script_pubkey(), 100_000);
    let spend_of_w = |value: u64| {
        let tx = bitcoin::Transaction {
            version: bitcoin::transaction::Version::TWO,
            lock_time: bitcoin::absolute::LockTime::ZERO,
            input: vec![bitcoin::TxIn {
                previous_output: bitcoin::OutPoint::new(funding.compute_txid(), 0),
                script_sig: bitcoin::ScriptBuf::new(),
                sequence: bitcoin::Sequence::ENABLE_RBF_NO_LOCKTIME,
                witness: bitcoin::Witness::new(),
            }],
            output: vec![bitcoin::TxOut {
                value: bitcoin::Amount::from_sat(value),
                script_pubkey: w_out.script_pubkey(),
            }],
        };
        let mut inner = bitcoin::Psbt::from_unsigned_tx(tx).unwrap();
        inner.inputs[0].witness_utxo = Some(funding.output[0].clone());
        inner.inputs[0].non_witness_utxo = Some(funding.clone());
        inner.update_input_with_descriptor(0, &w_coin).unwrap();
        inner.update_output_with_descriptor(0, &w_out).unwrap();
        inner
    };
    let original = Psbt::from(spend_of_w(99_000));
    let replacement = {
        let mut inner = spend_of_w(198_000);
        let mine = single_sig(&abandon, &Build::new(ScriptType::NativeSegwit, NET));
        inner
            .unsigned_tx
            .input
            .push(mine.inner().unsigned_tx.input[0].clone());
        inner.inputs.push(mine.inner().inputs[0].clone());
        Psbt::from(inner)
    };
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &wallets,
        musig_session: None,
    };
    let (io, ir) = (
        inspect(&c, &original, &ctx),
        inspect(&c, &replacement, &ctx),
    );
    assert!(io.outputs[0].is_ours(), "{:?}", io.outputs[0].kind);
    assert!(
        matches!(ir.outputs[0].kind, OutputKind::Transfer { .. }),
        "{:?}",
        ir.outputs[0].kind
    );
    let side = |psbt, inspection| Side {
        psbt,
        inspection,
        psbt_version: Some(0),
    };
    let judged = bump::judge(
        side(&original, &io),
        side(&replacement, &ir),
        &[abandon.fingerprint()],
    )
    .expect("one input in common: a replacement");
    assert_ne!(judged.result, Outcome::OnlyFee, "lines {:?}", judged.lines);
}

/// Invariant: The wallet a PSBT's global xpubs offer for registration is written with each cosigner's origin as before, hardened steps marked `'`.
/// Regression: The one origin writer writes `h`, so the descriptor the register sheet shows and registers changes.
/// Owner: domain
#[test]
fn the_offered_wallet_writes_its_cosigners_origins_as_it_did() {
    let c = Compute::unchecked();
    let (abandon, zoo, legal, psbt) = two_of_three();
    let psbt = with_global_xpubs(psbt, &[&abandon, &zoo, &legal]);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    let insp = inspect(&c, &psbt, &ctx);
    let offer = insp.register.as_ref().expect("the PSBT defines its wallet");
    let written: Vec<&str> = offer
        .readings
        .iter()
        .map(|r| r.descriptor.as_str())
        .collect();
    assert_eq!(written, OFFERED_BEFORE);
}

const OFFERED_BEFORE: &[&str] = &[
    "wsh(sortedmulti(2,[73c5da0a/48'/1'/0'/2']tpubDFH9dgzveyD8zTbPUFuLrGmCydNvxehyNdUXKJAQN8x4aZ4j6UZqGfnqFrD4NqyaTVGKbvEW54tsvPTK2UoSbCC1PJY8iCNiwTL3RWZEheQ/<0;1>/*,[3f635a63/48'/1'/0'/2']tpubDFPtPArj4GzBEFHohegg1Xatrc1Fi9oSox5LzuSRX91miwQxuUrEpBxpvDRsmZYJKYFhgdK3UStsjC8JKXfUbMinjFqiEM4uNwzVaCaHpys/<0;1>/*,[b8688df1/48'/1'/0'/2']tpubDEfobrrtptRTbKf4gysDhoabneABDTAcdj3Vbn4XwPsLE2pmqpizSPRG6zHsbAMuiSgWmWPsYCLHTKTPpyrGJ5rAoTpKoQNZcxodiPf2tSJ/<0;1>/*))",
];
