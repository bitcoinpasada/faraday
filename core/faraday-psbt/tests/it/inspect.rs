//! Change detection and the policy warnings, each built from a hostile or
//! unusual PSBT.

use crate::common::builder::{
    Build, multisig_policy, single_sig, sorted_multisig, sorted_multisig_change_at,
};
use crate::common::{ABANDON, LEGAL, ZOO, master};
use bitcoin::psbt::PsbtSighashType;
use bitcoin::secp256k1::{Message, Secp256k1, XOnlyPublicKey};
use bitcoin::sighash::{EcdsaSighashType, Prevouts, SighashCache, TapSighashType};
use bitcoin::{Amount, ScriptBuf};
use faraday_bip::keys::{Network, ScriptType};
use faraday_crypto::work::Compute;
use faraday_psbt::{
    Aux, Context, Error, HIGH_FEE_CAUTION_PCT, HIGH_FEE_DANGER_ABS, Inspection, KeyRef, Level,
    LocktimeKind, Nonce, OutputKind, Psbt, RelativeLock, Warning, WarningKind, inspect, sign,
};

const NET: Network = Network::Regtest;

fn foreign_script() -> ScriptBuf {
    let c = Compute::unchecked();
    master(ZOO, NET)
        .account_xpub(&c, ScriptType::NativeSegwit, 0)
        .unwrap()
        .address(false, 0)
        .unwrap()
        .script_pubkey()
}

fn find<'a>(insp: &'a Inspection, kind: &WarningKind) -> Option<&'a Warning> {
    insp.warnings.iter().find(|w| &w.kind == kind)
}

fn has(insp: &Inspection, level: Level, kind: &WarningKind) -> bool {
    insp.warnings
        .iter()
        .any(|w| w.level == level && &w.kind == kind)
}

fn inspect_with_abandon(psbt: &Psbt) -> Inspection {
    let c = Compute::unchecked();
    let abandon = master(ABANDON, NET);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    inspect(
        &c,
        psbt,
        &Context {
            network: NET,
            keys: &keys,
            wallets: &[],
            musig_session: None,
        },
    )
}

fn basic(script_type: ScriptType) -> Psbt {
    let mut b = Build::new(script_type, NET);
    b.recipients.push((foreign_script(), 60_000));
    b.change = Some(39_000);
    single_sig(&master(ABANDON, NET), &b)
}

/// [`basic`] with a second input of the same script type and the same
/// key, spending a different funding output, and the recipient paid the
/// extra so the fee stays ordinary.
fn two_inputs(script_type: ScriptType) -> Psbt {
    let mut psbt = basic(script_type);
    let mut b = Build::new(script_type, NET);
    b.input_value = 50_000;
    b.recipients.push((foreign_script(), 49_000));
    let other = single_sig(&master(ABANDON, NET), &b);
    let inner = psbt.inner_mut();
    inner
        .unsigned_tx
        .input
        .push(other.unsigned_tx().input[0].clone());
    inner.inputs.push(other.inner().inputs[0].clone());
    inner.unsigned_tx.output[0].value += Amount::from_sat(49_000);
    psbt
}

/// Invariant: An output the loaded key derives at its stated change path is the person's change, with no caution, in every single-key script type.
/// Regression: Change is matched by fingerprint alone or for one script type only, so a true change output reads as a payment or a spoof.
/// Owner: domain
#[test]
fn verified_change_for_every_script_type() {
    let abandon = master(ABANDON, NET);
    for script_type in ScriptType::ALL {
        let insp = inspect_with_abandon(&basic(script_type));
        assert_eq!(
            insp.outputs[1].kind,
            OutputKind::Change {
                key: abandon.fingerprint(),
                change: true,
                index: 0
            },
            "{script_type}"
        );
        assert!(insp.outputs[1].is_ours());
        assert!(find(&insp, &WarningKind::UnverifiedChange).is_none());
        assert!(find(&insp, &WarningKind::ChangeSpoof).is_none());
        assert!(!insp.has_danger(), "{script_type}: {:?}", insp.warnings);
        assert!(
            insp.outputs[1].address.starts_with("bcrt1")
                || insp.outputs[1].address.starts_with('2')
                || insp.outputs[1].address.starts_with('m')
                || insp.outputs[1].address.starts_with('n')
        );
    }
}

/// Invariant: Change at index 10,000 or beyond stays change but carries a caution, and change below it carries none.
/// Regression: The far-index bound moves by one, or far change is refused as not change.
/// Owner: domain
#[test]
fn change_at_a_far_index_is_change_with_a_caution() {
    let abandon = master(ABANDON, NET);
    for (index, caution) in [(9_999, false), (10_000, true), (2_000_000_000, true)] {
        let mut b = Build::new(ScriptType::NativeSegwit, NET);
        b.recipients.push((foreign_script(), 60_000));
        b.change = Some(39_000);
        b.change_index = index;
        let insp = inspect_with_abandon(&single_sig(&abandon, &b));
        assert!(
            matches!(insp.outputs[1].kind, OutputKind::Change { index: i, .. } if i == index),
            "{index}: {:?}",
            insp.outputs[1].kind
        );
        assert_eq!(
            has(&insp, Level::Caution, &WarningKind::ChangeFarIndex),
            caution,
            "{index}"
        );
        assert!(!insp.has_danger(), "{index}: {:?}", insp.warnings);
    }
}

/// Invariant: A registered wallet's change at index 10,000 or beyond stays its change and carries the same caution as single-key change.
/// Regression: The far-index check is made only on the single-key path, so a multisig wallet's far change passes silently.
/// Owner: domain
#[test]
fn a_registered_wallets_change_at_a_far_index_is_change_with_a_caution() {
    let c = Compute::unchecked();
    let (abandon, zoo, legal) = (master(ABANDON, NET), master(ZOO, NET), master(LEGAL, NET));
    let keys = [
        KeyRef::from_master(&c, &abandon, 0).unwrap(),
        KeyRef::from_master(&c, &zoo, 0).unwrap(),
    ];
    let wallets = [multisig_policy(&[&abandon, &zoo, &legal], 2, NET)];
    for (index, caution) in [(9_999, false), (10_000, true), (2_000_000_000, true)] {
        let psbt = sorted_multisig_change_at(
            &[&abandon, &zoo, &legal],
            2,
            NET,
            100_000,
            &[(foreign_script(), 60_000)],
            39_000,
            index,
        );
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
        assert!(
            matches!(insp.outputs[1].kind, OutputKind::WalletChange { index: i, .. } if i == index),
            "{index}: {:?}",
            insp.outputs[1].kind
        );
        assert_eq!(
            has(&insp, Level::Caution, &WarningKind::ChangeFarIndex),
            caution,
            "{index}"
        );
    }
}

/// Invariant: An output that claims the person's change path but pays another script is blocked as a spoof, counted as paid to others, and no hold signs past it.
/// Regression: The change check trusts the stated origin without deriving the script, or the spoof becomes holdable.
/// Owner: domain
#[test]
fn spoofed_change_blocks_signing() {
    let c = Compute::unchecked();
    for script_type in ScriptType::ALL {
        let mut psbt = basic(script_type);
        // Keep the origin claim, redirect the script to someone else.
        psbt.inner_mut().unsigned_tx.output[1].script_pubkey = foreign_script();
        let insp = inspect_with_abandon(&psbt);
        let abandon_fp = master(ABANDON, NET).fingerprint();
        assert_eq!(
            insp.outputs[1].kind,
            OutputKind::UnverifiedChange { key: abandon_fp }
        );
        assert!(
            has(&insp, Level::Blocked, &WarningKind::ChangeSpoof),
            "{script_type}"
        );
        assert_eq!(insp.amount_to_others, Amount::from_sat(99_000));
        assert_eq!(insp.change_total, Amount::ZERO);
        // Signing is refused, and no override changes that.
        let abandon = master(ABANDON, NET);
        let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
        let ctx = Context {
            network: NET,
            keys: &keys,
            wallets: &[],
            musig_session: None,
        };
        for accepted in [Vec::new(), vec![WarningKind::AbsurdFeeRate]] {
            let err = sign(
                &c,
                &mut psbt,
                &[&abandon],
                &[abandon.fingerprint()],
                &ctx,
                &accepted,
                Nonce::LowR,
                Aux::Deterministic,
                &mut None,
                Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
            )
            .unwrap_err();
            assert!(
                matches!(&err, Error::Blocked(kinds) if kinds.contains(&WarningKind::ChangeSpoof)),
                "{script_type} accepted {accepted:?}: {err}"
            );
            assert!(psbt.inner().inputs[0].partial_sigs.is_empty());
            assert!(psbt.inner().inputs[0].tap_key_sig.is_none());
        }
    }
}

/// Invariant: An output whose origin names a master that is not loaded is unverified change with a caution, not a spoof.
/// Regression: Any origin not of a loaded key is called a spoof and blocks signing.
/// Owner: domain
#[test]
fn foreign_fingerprint_is_unverified_change() {
    let zoo_fp = master(ZOO, NET).fingerprint();
    for script_type in ScriptType::ALL {
        let mut psbt = basic(script_type);
        let out = &mut psbt.inner_mut().outputs[1];
        for (fp, _) in out.bip32_derivation.values_mut() {
            *fp = zoo_fp.into();
        }
        for (_, (fp, _)) in out.tap_key_origins.values_mut() {
            *fp = zoo_fp.into();
        }
        let insp = inspect_with_abandon(&psbt);
        assert_eq!(
            insp.outputs[1].kind,
            OutputKind::UnverifiedChange { key: zoo_fp }
        );
        assert!(
            has(&insp, Level::Caution, &WarningKind::UnverifiedChange),
            "{script_type}"
        );
        assert!(!has(&insp, Level::Danger, &WarningKind::ChangeSpoof));
        assert!(!insp.has_danger(), "{script_type}: {:?}", insp.warnings);
    }
}

/// Invariant: Change under an account of the loaded master that is not loaded is unverified, and the input still signs with the master's key.
/// Regression: The account check is dropped so change under another account is verified, or the signer refuses because the account is not loaded.
/// Owner: domain
#[test]
fn change_under_an_unloaded_account_is_unverified() {
    let c = Compute::unchecked();
    let abandon = master(ABANDON, NET);
    let mut psbt = basic(ScriptType::NativeSegwit);
    // Only account 1 loaded: the change path is under account 0.
    let keys = [KeyRef::from_master(&c, &abandon, 1).unwrap()];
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
    assert!(has(&insp, Level::Caution, &WarningKind::UnverifiedChange));
    assert!(has(&insp, Level::Caution, &WarningKind::UnknownDerivation));
    assert_eq!(insp.participating_keys, vec![abandon.fingerprint()]);
    // The signer still checks the key for real.
    let r = sign(
        &c,
        &mut psbt,
        &[&abandon],
        &[abandon.fingerprint()],
        &insp_ctx(&keys),
        &[],
        Nonce::LowR,
        Aux::Deterministic,
        &mut None,
        Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
    )
    .unwrap();
    assert_eq!(r.signed_inputs.len(), 1);
}

fn insp_ctx(keys: &[KeyRef]) -> Context<'_> {
    Context {
        network: NET,
        keys,
        wallets: &[],
        musig_session: None,
    }
}

/// Invariant: A spend whose only output is the person's change is a self-transfer with nothing paid to others and the fee the difference.
/// Regression: Change is counted as paid to others, or the fee is worked out from outputs to others only.
/// Owner: domain
#[test]
fn self_transfer() {
    let mut b = Build::new(ScriptType::NativeSegwit, NET);
    b.change = Some(99_000);
    let psbt = single_sig(&master(ABANDON, NET), &b);
    let insp = inspect_with_abandon(&psbt);
    assert!(insp.is_self_transfer);
    assert_eq!(insp.amount_to_others, Amount::ZERO);
    assert_eq!(insp.change_total, Amount::from_sat(99_000));
    assert_eq!(insp.fee, Amount::from_sat(1_000));
    assert!(!insp.has_danger());
}

/// Invariant: A fee is a caution from its share threshold, a danger at a quarter of what leaves the wallet or above the absolute limit, with change left out of the share.
/// Regression: The share is measured against all outputs, change included, or the absolute limit is not checked.
/// Owner: domain
#[test]
fn high_fee_thresholds() {
    let case = |recipient: u64, change: Option<u64>| {
        let mut b = Build::new(ScriptType::NativeSegwit, NET);
        b.recipients.push((foreign_script(), recipient));
        b.change = change;
        inspect_with_abandon(&single_sig(&master(ABANDON, NET), &b))
    };
    // 1 % fee: nothing.
    assert!(
        find(
            &case(99_000, None),
            &WarningKind::HighFee { pct_of_amount: 1 }
        )
        .is_none()
    );
    // Exactly the caution threshold.
    let insp = case(100_000 * 100 / (100 + HIGH_FEE_CAUTION_PCT), None);
    let w = insp
        .warnings
        .iter()
        .find(|w| matches!(w.kind, WarningKind::HighFee { .. }))
        .unwrap();
    assert_eq!(w.level, Level::Caution);
    assert!(matches!(w.kind, WarningKind::HighFee { pct_of_amount } if pct_of_amount >= 5));
    // Danger by share: 80 000 to others, 20 000 fee = 25 %.
    let insp = case(80_000, None);
    assert!(matches!(
        find(&insp, &WarningKind::HighFee { pct_of_amount: 25 }),
        Some(Warning {
            level: Level::Danger,
            ..
        })
    ));
    // Danger by absolute amount: 2 BTC in, 1.98 BTC out, fee 0.02 BTC = 1 %.
    let mut b = Build::new(ScriptType::NativeSegwit, NET);
    b.input_value = 200_000_000;
    b.recipients.push((foreign_script(), 198_000_000));
    let insp = inspect_with_abandon(&single_sig(&master(ABANDON, NET), &b));
    assert!(insp.fee > HIGH_FEE_DANGER_ABS);
    assert!(matches!(
        find(&insp, &WarningKind::HighFee { pct_of_amount: 1 }),
        Some(Warning {
            level: Level::Danger,
            ..
        })
    ));
    // The share is measured against what leaves the wallet, not change.
    let insp = case(10_000, Some(80_000));
    assert!(matches!(
        find(&insp, &WarningKind::HighFee { pct_of_amount: 100 }),
        Some(Warning {
            level: Level::Danger,
            ..
        })
    ));
}

/// Invariant: An output below the dust limit for its script is marked dust with a caution, and an ordinary output is not.
/// Regression: The dust limit is compared the wrong way, or worked out for another script type.
/// Owner: domain
#[test]
fn dust_output() {
    let mut b = Build::new(ScriptType::NativeSegwit, NET);
    b.recipients.push((foreign_script(), 200));
    b.change = Some(99_000);
    let insp = inspect_with_abandon(&single_sig(&master(ABANDON, NET), &b));
    assert!(insp.outputs[0].is_dust);
    assert!(!insp.outputs[1].is_dust);
    assert!(has(&insp, Level::Caution, &WarningKind::DustOutput));
}

/// Invariant: A sighash that does not commit to every output (NONE, an unknown type) is a danger, ANYONECANPAY with ALL a caution, ALL nothing.
/// Regression: A sighash type falls to the caution or no-warning arm, so a signature that leaves outputs open is made without a danger.
/// Owner: domain
#[test]
fn unusual_sighash() {
    let set = |t: EcdsaSighashType| {
        let mut psbt = basic(ScriptType::NativeSegwit);
        psbt.inner_mut().inputs[0].sighash_type = Some(PsbtSighashType::from(t));
        inspect_with_abandon(&psbt)
    };
    assert!(find(&set(EcdsaSighashType::All), &WarningKind::UnusualSighash).is_none());
    assert!(has(
        &set(EcdsaSighashType::None),
        Level::Danger,
        &WarningKind::UnusualSighash
    ));
    assert!(has(
        &set(EcdsaSighashType::NonePlusAnyoneCanPay),
        Level::Danger,
        &WarningKind::UnusualSighash
    ));
    assert!(has(
        &set(EcdsaSighashType::Single),
        Level::Danger,
        &WarningKind::UnusualSighash
    ));
    assert!(has(
        &set(EcdsaSighashType::AllPlusAnyoneCanPay),
        Level::Caution,
        &WarningKind::UnusualSighash
    ));
    let mut psbt = basic(ScriptType::NativeSegwit);
    psbt.inner_mut().inputs[0].sighash_type = Some(PsbtSighashType::from_u32(0x04));
    assert!(has(
        &inspect_with_abandon(&psbt),
        Level::Danger,
        &WarningKind::UnusualSighash
    ));
}

/// [`two_inputs`] with the change paid to the recipient instead, so the
/// transaction has two inputs and one output: input 1 has no output of
/// its own index.
fn two_inputs_one_output(script_type: ScriptType) -> Psbt {
    let mut psbt = two_inputs(script_type);
    let inner = psbt.inner_mut();
    let change = inner.unsigned_tx.output.pop().unwrap();
    inner.outputs.pop();
    inner.unsigned_tx.output[0].value += change.value;
    psbt
}

/// Signs every input naming the abandon key, past the `accepted` holds.
fn sign_abandon(
    psbt: &mut Psbt,
    accepted: &[WarningKind],
) -> Result<faraday_psbt::SignResult, Error> {
    let c = Compute::unchecked();
    let abandon = master(ABANDON, NET);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    sign(
        &c,
        psbt,
        &[&abandon],
        &[abandon.fingerprint()],
        &ctx,
        accepted,
        Nonce::LowR,
        Aux::Deterministic,
        &mut None,
        Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
    )
}

fn nothing_signed(psbt: &Psbt) -> bool {
    psbt.inner()
        .inputs
        .iter()
        .all(|i| i.partial_sigs.is_empty() && i.tap_key_sig.is_none())
}

fn single_types(script_type: ScriptType) -> [PsbtSighashType; 2] {
    if script_type == ScriptType::Taproot {
        [
            PsbtSighashType::from(TapSighashType::Single),
            PsbtSighashType::from(TapSighashType::SinglePlusAnyoneCanPay),
        ]
    } else {
        [
            PsbtSighashType::from(EcdsaSighashType::Single),
            PsbtSighashType::from(EcdsaSighashType::SinglePlusAnyoneCanPay),
        ]
    }
}

/// Invariant: SIGHASH_SINGLE on an input with no output of its index is blocked and no hold signs it, in every script type.
/// Regression: The missing output is treated like any SINGLE, a danger a hold passes, so the signature commits to the value one.
/// Owner: domain
#[test]
fn single_on_an_input_with_no_output_of_its_index_is_refused_even_held() {
    for script_type in ScriptType::ALL {
        for sighash in single_types(script_type) {
            let mut psbt = two_inputs_one_output(script_type);
            psbt.inner_mut().inputs[1].sighash_type = Some(sighash);
            let insp = inspect_with_abandon(&psbt);
            let w = insp
                .warnings
                .iter()
                .find(|w| w.kind == WarningKind::UnusualSighash)
                .unwrap_or_else(|| panic!("{script_type} {sighash}: {:?}", insp.warnings));
            assert_eq!(w.level, Level::Blocked, "{script_type} {sighash}");
            assert_eq!(w.detail, faraday_psbt::Detail::SingleNoOutput { input: 1 });
            for accepted in [Vec::new(), vec![WarningKind::AbsurdFeeRate]] {
                let err = sign_abandon(&mut psbt, &accepted).unwrap_err();
                assert!(
                    matches!(&err, Error::Blocked(k) if k.contains(&WarningKind::UnusualSighash)),
                    "{script_type} {sighash} accepted {accepted:?}: {err}"
                );
                assert!(nothing_signed(&psbt), "{script_type} {sighash}");
            }
        }
    }
}

/// Invariant: SIGHASH_SINGLE on an input with its own output is a danger that no hold accepts.
/// Regression: SIGHASH_SINGLE becomes holdable, so a signature leaving the other outputs open is made.
/// Owner: domain
/// SINGLE leaves every other output open to change after signing, and
/// no decision names a case for it, so no hold accepts it (F136).
#[test]
fn single_on_an_input_with_its_output_is_refused_even_held() {
    for script_type in ScriptType::ALL {
        for sighash in single_types(script_type) {
            let mut psbt = basic(script_type);
            psbt.inner_mut().inputs[0].sighash_type = Some(sighash);
            let insp = inspect_with_abandon(&psbt);
            let w = insp
                .warnings
                .iter()
                .find(|w| w.kind == WarningKind::UnusualSighash)
                .unwrap_or_else(|| panic!("{script_type} {sighash}: {:?}", insp.warnings));
            assert_eq!(w.level, Level::Danger, "{script_type} {sighash}");
            assert_eq!(w.detail, faraday_psbt::Detail::Single { input: 0 });
            let err = sign_abandon(&mut psbt, &[]).unwrap_err();
            assert!(
                matches!(&err, Error::Danger(k) if k.contains(&WarningKind::UnusualSighash)),
                "{script_type} {sighash}: {err}"
            );
            assert!(nothing_signed(&psbt));
            let err = sign_abandon(&mut psbt, &[WarningKind::UnusualSighash]).unwrap_err();
            assert_eq!(err, Error::NotHoldable(WarningKind::UnusualSighash));
            assert!(nothing_signed(&psbt));
        }
    }
}

/// Invariant: An input asking for ALL, DEFAULT or no sighash raises no sighash warning and signs with nothing held, in every script type.
/// Regression: DEFAULT or ALL on taproot is read as unusual, so an ordinary spend is refused.
/// Owner: domain
#[test]
fn all_and_default_still_sign_with_nothing_held() {
    for script_type in ScriptType::ALL {
        let asked: Vec<Option<PsbtSighashType>> = if script_type == ScriptType::Taproot {
            vec![
                None,
                Some(PsbtSighashType::from(TapSighashType::Default)),
                Some(PsbtSighashType::from(TapSighashType::All)),
            ]
        } else {
            vec![None, Some(PsbtSighashType::from(EcdsaSighashType::All))]
        };
        for sighash in asked {
            let mut psbt = basic(script_type);
            psbt.inner_mut().inputs[0].sighash_type = sighash;
            let insp = inspect_with_abandon(&psbt);
            assert!(
                find(&insp, &WarningKind::UnusualSighash).is_none(),
                "{script_type} {sighash:?}"
            );
            let signed = sign_abandon(&mut psbt, &[]).unwrap();
            assert_eq!(signed.signed_inputs.len(), 1, "{script_type} {sighash:?}");
        }
    }
}

/// Invariant: A PSBT or a key of another network than the one in use is a danger, and the same PSBT in its own network is clean.
/// Regression: The coin type of the paths or the key's network is not compared with the network in use.
/// Owner: domain
#[test]
fn network_mismatch() {
    let c = Compute::unchecked();
    // Keys and PSBT for mainnet, checked in a testnet context: the paths
    // say coin type 0 and the loaded accounts are mainnet.
    let mainnet = master(ABANDON, Network::Mainnet);
    let mut b = Build::new(ScriptType::NativeSegwit, Network::Mainnet);
    b.recipients.push((foreign_script(), 60_000));
    b.change = Some(39_000);
    let psbt = single_sig(&mainnet, &b);
    let keys = [KeyRef::from_master(&c, &mainnet, 0).unwrap()];
    let insp = inspect(
        &c,
        &psbt,
        &Context {
            network: Network::Testnet,
            keys: &keys,
            wallets: &[],
            musig_session: None,
        },
    );
    assert!(has(&insp, Level::Danger, &WarningKind::NetworkMismatch));
    // The same PSBT is clean in its own network.
    let insp = inspect(
        &c,
        &psbt,
        &Context {
            network: Network::Mainnet,
            keys: &keys,
            wallets: &[],
            musig_session: None,
        },
    );
    assert!(find(&insp, &WarningKind::NetworkMismatch).is_none());
    assert!(insp.outputs[1].address.starts_with("bc1q"));
    // A testnet key with a PSBT whose paths use coin type 0.
    let testnet = master(ABANDON, Network::Testnet);
    let keys = [KeyRef::from_master(&c, &testnet, 0).unwrap()];
    let insp = inspect(
        &c,
        &psbt,
        &Context {
            network: Network::Testnet,
            keys: &keys,
            wallets: &[],
            musig_session: None,
        },
    );
    assert!(has(&insp, Level::Danger, &WarningKind::NetworkMismatch));
}

/// Invariant: Two outputs to one address, or an output to an input's own address, are a caution, and an output without origin data is a recipient.
/// Regression: The reuse check compares only neighbouring outputs, or skips the inputs' scripts.
/// Owner: domain
#[test]
fn address_reuse() {
    let c = Compute::unchecked();
    let mut b = Build::new(ScriptType::NativeSegwit, NET);
    b.recipients.push((foreign_script(), 30_000));
    b.recipients.push((foreign_script(), 30_000));
    let insp = inspect_with_abandon(&single_sig(&master(ABANDON, NET), &b));
    let w = find(&insp, &WarningKind::AddressReuse).unwrap();
    assert_eq!(w.level, Level::Caution);
    assert_eq!(
        w.detail,
        faraday_psbt::Detail::SameAddress {
            first: 0,
            second: 1
        }
    );

    // Paying back to the input's own address.
    let abandon = master(ABANDON, NET);
    let receive = abandon
        .account_xpub(&c, ScriptType::NativeSegwit, 0)
        .unwrap()
        .address(false, 0)
        .unwrap()
        .script_pubkey();
    let mut b = Build::new(ScriptType::NativeSegwit, NET);
    b.recipients.push((receive, 99_000));
    let insp = inspect_with_abandon(&single_sig(&abandon, &b));
    let w = find(&insp, &WarningKind::AddressReuse).unwrap();
    assert!(matches!(
        w.detail,
        faraday_psbt::Detail::PaysToInput { input: 0, .. }
    ));
    // Without origin data the output is a recipient, not change.
    assert_eq!(insp.outputs[0].kind, OutputKind::Recipient);
}

/// Invariant: A PSBT no loaded key takes part in is a danger no hold passes, also with no keys loaded at all.
/// Regression: NoParticipatingKey becomes holdable, or is skipped when no key is loaded.
/// Owner: domain
#[test]
fn no_participating_key() {
    let c = Compute::unchecked();
    let zoo = master(ZOO, NET);
    let keys = [KeyRef::from_master(&c, &zoo, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    let mut psbt = basic(ScriptType::NativeSegwit);
    let insp = inspect(&c, &psbt, &ctx);
    assert!(insp.participating_keys.is_empty());
    assert!(!insp.inputs[0].is_ours);
    assert!(has(&insp, Level::Danger, &WarningKind::NoParticipatingKey));
    assert_eq!(
        sign(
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
        ),
        Err(Error::Danger(vec![WarningKind::NoParticipatingKey]))
    );
    // No hold accepts it.
    assert_eq!(
        sign(
            &c,
            &mut psbt,
            &[&zoo],
            &[zoo.fingerprint()],
            &ctx,
            &[WarningKind::NoParticipatingKey],
            Nonce::LowR,
            Aux::Deterministic,
            &mut None,
            Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
        ),
        Err(Error::NotHoldable(WarningKind::NoParticipatingKey))
    );
    // No keys loaded at all.
    let insp = inspect(
        &c,
        &psbt,
        &Context {
            network: NET,
            keys: &[],
            wallets: &[],
            musig_session: None,
        },
    );
    assert!(has(&insp, Level::Danger, &WarningKind::NoParticipatingKey));
}

/// Invariant: A locktime is read as a height or a time by its value, RBF by the sequences, and an OP_RETURN output is non-standard info with no address and no dust mark.
/// Regression: The height/time bound of the locktime moves, or an OP_RETURN output of zero value is called dust.
/// Owner: domain
#[test]
fn locktime_rbf_and_non_standard_output() {
    let mut b = Build::new(ScriptType::NativeSegwit, NET);
    b.recipients.push((foreign_script(), 60_000));
    b.recipients.push((ScriptBuf::new_op_return(b"hi"), 0));
    b.change = Some(39_000);
    b.locktime = 800_000;
    b.sequence = 0xffff_fffe;
    let insp = inspect_with_abandon(&single_sig(&master(ABANDON, NET), &b));
    assert_eq!(insp.locktime.kind, LocktimeKind::Height(800_000));
    assert!(!insp.rbf);
    assert!(
        !insp
            .warnings
            .iter()
            .any(|w| w.kind == WarningKind::LocktimeInFuture)
    );
    assert!(has(&insp, Level::Info, &WarningKind::NonStandardScript));
    assert!(insp.outputs[1].address.is_empty());
    assert!(!insp.outputs[1].is_dust);
    assert!(!insp.has_danger(), "{:?}", insp.warnings);

    let mut b = Build::new(ScriptType::NativeSegwit, NET);
    b.recipients.push((foreign_script(), 99_000));
    b.locktime = 1_700_000_000;
    let insp = inspect_with_abandon(&single_sig(&master(ABANDON, NET), &b));
    assert_eq!(insp.locktime.kind, LocktimeKind::Time(1_700_000_000));
    assert!(insp.rbf);
}

/// The relative lock `inspect` reads from one input's sequence at a version.
fn relative_lock(version: i32, sequence: u32) -> Option<RelativeLock> {
    let mut psbt = basic(ScriptType::NativeSegwit);
    let tx = &mut psbt.inner_mut().unsigned_tx;
    tx.version = bitcoin::transaction::Version(version);
    tx.input[0].sequence = bitcoin::Sequence::from_consensus(sequence);
    inspect_with_abandon(&psbt).inputs[0].relative_lock
}

/// Invariant: A relative lock is read from the sequence's low 16 bits and type flag, and none with the disable flag, a zero count or version 1.
/// Regression: The count takes more than 16 bits, or the version or disable flag is not checked.
/// Owner: domain
#[test]
fn relative_lock_reads_the_bits_of_the_sequence() {
    assert_eq!(relative_lock(2, 144), Some(RelativeLock::Blocks(144)));
    assert_eq!(
        relative_lock(2, (1 << 22) | 10),
        Some(RelativeLock::Intervals(10))
    );
    // Only the low 16 bits are the count.
    assert_eq!(relative_lock(2, 0x0001_0005), Some(RelativeLock::Blocks(5)));
    // Disable flag, count of zero, version 1: no lock.
    assert_eq!(relative_lock(2, (1 << 31) | 144), None);
    assert_eq!(relative_lock(2, 1 << 22), None);
    assert_eq!(relative_lock(1, 144), None);
    assert_eq!(relative_lock(3, 144), Some(RelativeLock::Blocks(144)));
}

/// Invariant: An input with no spent output is a danger with no amount or fee rate, and a previous transaction that does not match the outpoint blocks signing.
/// Regression: The previous transaction is used without checking its id against the outpoint.
/// Owner: domain
#[test]
fn missing_and_lying_utxo() {
    let c = Compute::unchecked();
    let mut psbt = basic(ScriptType::NativeSegwit);
    psbt.inner_mut().inputs[0].witness_utxo = None;
    psbt.inner_mut().inputs[0].non_witness_utxo = None;
    let insp = inspect_with_abandon(&psbt);
    assert!(has(&insp, Level::Danger, &WarningKind::MissingUtxo));
    assert_eq!(insp.inputs[0].amount, None);
    assert_eq!(insp.fee_rate_sat_vb, None);

    // A non_witness_utxo that is not the spent transaction.
    let mut psbt = basic(ScriptType::Legacy);
    let mut fake = psbt.inner().inputs[0].non_witness_utxo.clone().unwrap();
    fake.output[0].value = Amount::from_sat(5_000_000);
    psbt.inner_mut().inputs[0].non_witness_utxo = Some(fake);
    let insp = inspect_with_abandon(&psbt);
    assert!(has(&insp, Level::Blocked, &WarningKind::UtxoMismatch));
    let abandon = master(ABANDON, NET);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    assert!(matches!(
        sign(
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
        ),
        Err(Error::Blocked(_))
    ));
}

/// Invariant: In a transaction of two or more inputs, a segwit v0 input without its previous transaction blocks signing whatever is held.
/// Regression: The check passes when one input carries its transaction, or the block becomes holdable, so two lies pay the miner.
/// Owner: domain
/// A SegWit v0 input states its amount in `witness_utxo`, and BIP-143
/// signs that amount rather than the transaction it came from. Without
/// the transaction beside it the amount is the coordinator's word, and
/// with a second input to combine with, two rounds over two different
/// lies pay the difference to the miner, so the input blocks signing
/// whatever is held. The lie can be on either input, so one
/// input carrying its transaction does not unblock the other.
#[test]
fn segwit_v0_inputs_without_their_previous_transaction_block_a_transaction_of_two() {
    let c = Compute::unchecked();
    let abandon = master(ABANDON, NET);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = insp_ctx(&keys);
    for script_type in [ScriptType::NestedSegwit, ScriptType::NativeSegwit] {
        for missing in [&[0, 1][..], &[0][..], &[1][..]] {
            let mut psbt = two_inputs(script_type);
            assert!(
                !inspect(&c, &psbt, &ctx).has_blocked(),
                "{script_type}: both transactions present"
            );
            for i in missing {
                psbt.inner_mut().inputs[*i].non_witness_utxo = None;
            }
            let insp = inspect(&c, &psbt, &ctx);
            assert!(
                has(&insp, Level::Blocked, &WarningKind::AmountUnverified),
                "{script_type} without {missing:?}: {:?}",
                insp.warnings
            );
            for accepted in [Vec::new(), vec![WarningKind::AbsurdFeeRate]] {
                let err = sign(
                    &c,
                    &mut psbt,
                    &[&abandon],
                    &[abandon.fingerprint()],
                    &ctx,
                    &accepted,
                    Nonce::LowR,
                    Aux::Deterministic,
                    &mut None,
                    Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
                )
                .unwrap_err();
                assert!(
                    matches!(&err, Error::Blocked(kinds)
                        if kinds.iter().all(|k| *k == WarningKind::AmountUnverified)),
                    "{script_type} without {missing:?} accepted {accepted:?}: {err:?}"
                );
                assert!(
                    psbt.inner()
                        .inputs
                        .iter()
                        .all(|i| i.partial_sigs.is_empty())
                );
            }
        }
    }
}

/// Invariant: A single-input segwit or taproot spend with witness_utxo alone signs, and its signature verifies against an independently computed sighash; legacy reports no amount.
/// Regression: The two-input rule is applied to one input too, or the sighash for a nested input uses the wrong script code.
/// Owner: domain
/// One input alone cannot be lied to: BIP-143 commits the signature to
/// that input's stated amount, so a wrong amount gives a signature no
/// node accepts and there is no second signature to combine it with. A
/// single-input SegWit v0 spend with `witness_utxo` alone is therefore
/// inspected and signed, the way taproot already is, and the signature
/// verifies against an independently computed sighash. Legacy has no
/// witness_utxo to fall back on and reports no amount at all.
#[test]
fn a_single_input_transaction_is_signed_without_its_previous_transaction() {
    let c = Compute::unchecked();
    let secp = Secp256k1::verification_only();
    let abandon = master(ABANDON, NET);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = insp_ctx(&keys);
    for script_type in ScriptType::ALL {
        let mut psbt = basic(script_type);
        psbt.inner_mut().inputs[0].non_witness_utxo = None;
        let insp = inspect(&c, &psbt, &ctx);
        assert!(!has(&insp, Level::Blocked, &WarningKind::AmountUnverified));
        if script_type == ScriptType::Legacy {
            assert!(has(&insp, Level::Danger, &WarningKind::MissingUtxo));
            continue;
        }
        assert!(!insp.has_blocked(), "{script_type}: {:?}", insp.warnings);
        assert_eq!(insp.inputs[0].amount, Some(Amount::from_sat(100_000)));
        let unsigned = psbt.unsigned_tx().clone();
        let r = sign(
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
        .unwrap();
        assert_eq!(r.signed_inputs.len(), 1, "{script_type}");
        let utxo = psbt.inner().inputs[0].witness_utxo.clone().unwrap();
        let mut cache = SighashCache::new(&unsigned);
        let bytes = &r.signed_inputs[0].sig_bytes;
        if script_type == ScriptType::Taproot {
            let msg = Message::from(
                cache
                    .taproot_key_spend_signature_hash(
                        0,
                        &Prevouts::All(core::slice::from_ref(&utxo)),
                        TapSighashType::Default,
                    )
                    .unwrap(),
            );
            let sig = bitcoin::secp256k1::schnorr::Signature::from_slice(bytes).unwrap();
            let output_key =
                XOnlyPublicKey::from_slice(&utxo.script_pubkey.as_bytes()[2..]).unwrap();
            secp.verify_schnorr(&sig, &msg, &output_key).unwrap();
        } else {
            let (pk, _) = psbt.inner().inputs[0]
                .bip32_derivation
                .iter()
                .next()
                .unwrap();
            let script_code = match script_type {
                ScriptType::NestedSegwit => psbt.inner().inputs[0].redeem_script.clone().unwrap(),
                _ => utxo.script_pubkey.clone(),
            };
            let msg = Message::from(
                cache
                    .p2wpkh_signature_hash(0, &script_code, utxo.value, EcdsaSighashType::All)
                    .unwrap(),
            );
            let sig = bitcoin::ecdsa::Signature::from_slice(bytes).unwrap();
            secp.verify_ecdsa(&msg, &sig.signature, pk).unwrap();
        }
    }
}

/// Invariant: A p2wsh multisig input without its previous transaction blocks a transaction of two inputs.
/// Regression: The previous-transaction rule is checked only for single-key inputs.
/// Owner: domain
/// The same rule for multisig: one of two p2wsh inputs without the
/// transaction it spends blocks the transaction, and carrying it is what
/// the builder does.
#[test]
fn a_p2wsh_input_without_its_previous_transaction_is_blocked() {
    let c = Compute::unchecked();
    let abandon = master(ABANDON, NET);
    let zoo = master(ZOO, NET);
    let legal = master(LEGAL, NET);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let cosigners = [&abandon, &zoo, &legal];
    // The wallet is registered, so the amount is the only thing held.
    let wallets = [multisig_policy(&cosigners, 2, NET)];
    let ctx = Context {
        wallets: &wallets,
        ..insp_ctx(&keys)
    };
    let mut psbt = sorted_multisig(&cosigners, 2, NET, 100_000, &[(foreign_script(), 148_000)]);
    let other = sorted_multisig(&cosigners, 2, NET, 50_000, &[(foreign_script(), 49_000)]);
    let inner = psbt.inner_mut();
    inner
        .unsigned_tx
        .input
        .push(other.unsigned_tx().input[0].clone());
    inner.inputs.push(other.inner().inputs[0].clone());
    assert!(!inspect(&c, &psbt, &ctx).has_blocked());
    psbt.inner_mut().inputs[0].non_witness_utxo = None;
    let insp = inspect(&c, &psbt, &ctx);
    assert!(has(&insp, Level::Blocked, &WarningKind::AmountUnverified));
    assert_eq!(
        sign(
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
        ),
        Err(Error::Blocked(vec![WarningKind::AmountUnverified]))
    );
}

/// Invariant: Inputs of two script types are an info line, their amounts add up, and both sign.
/// Regression: The mixed check raises a danger, or the signer signs only inputs of the first input's type.
/// Owner: domain
#[test]
fn mixed_script_types_is_info() {
    let c = Compute::unchecked();
    // Two PSBTs cannot be merged simply; emulate by adding a second input
    // of another type to a native-segwit spend.
    let abandon = master(ABANDON, NET);
    let mut psbt = basic(ScriptType::NativeSegwit);
    let other = basic(ScriptType::Taproot);
    psbt.inner_mut()
        .unsigned_tx
        .input
        .push(other.unsigned_tx().input[0].clone());
    psbt.inner_mut()
        .inputs
        .push(other.inner().inputs[0].clone());
    let insp = inspect_with_abandon(&psbt);
    assert!(has(&insp, Level::Info, &WarningKind::MixedScriptTypes));
    assert_eq!(insp.total_in, Amount::from_sat(200_000));
    assert!(insp.inputs.iter().all(|i| i.is_ours));
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = Context {
        network: NET,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    // The two inputs' fee is a high one, held past as the person would.
    let r = sign(
        &c,
        &mut psbt,
        &[&abandon],
        &[abandon.fingerprint()],
        &ctx,
        &insp.holdable(),
        Nonce::LowR,
        Aux::Deterministic,
        &mut None,
        Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
    )
    .unwrap();
    assert_eq!(r.signed_inputs.len(), 2);
    assert!(r.complete);
}

/// Invariant: A finalized segwit v0 input without its previous transaction blocks a transaction of two, whichever input it is, unless the transaction is carried, the input is taproot, or it is the only input.
/// Regression: Finalized inputs are skipped by the amount check, so a coordinator's understated amount is signed.
/// Owner: domain
/// A finalized input's amount is checked as any other's: its final witness
/// is the coordinator's, so with a second input the amount is trusted only
/// when the previous transaction is carried beside it, or the input is
/// taproot. Either of two inputs may be the finalized one.
#[test]
fn a_finalized_input_without_its_previous_transaction_is_blocked() {
    use bitcoin::Witness;

    let c = Compute::unchecked();
    let abandon = master(ABANDON, NET);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = insp_ctx(&keys);
    let junk = Witness::from_slice(&[vec![0u8; 3]]);

    let finalize_understated = |psbt: &mut Psbt, i: usize| {
        let input = &mut psbt.inner_mut().inputs[i];
        input.final_script_witness = Some(junk.clone());
        input.partial_sigs.clear();
        input.bip32_derivation.clear();
        input.non_witness_utxo = None;
        input.witness_utxo.as_mut().unwrap().value -= Amount::from_sat(100);
    };
    let sign_now = |psbt: &mut Psbt| {
        sign(
            &c,
            psbt,
            &[&abandon],
            &[abandon.fingerprint()],
            &ctx,
            &[],
            Nonce::LowR,
            Aux::Deterministic,
            &mut None,
            Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
        )
    };

    // Both rounds: whichever input is the finalized one.
    for finalized in [0, 1] {
        let mut psbt = two_inputs(ScriptType::NativeSegwit);
        finalize_understated(&mut psbt, finalized);
        let insp = inspect(&c, &psbt, &ctx);
        assert!(
            insp.warnings.iter().any(|w| w.level == Level::Blocked
                && w.kind == WarningKind::AmountUnverified
                && w.detail == faraday_psbt::Detail::AmountUnverified { input: finalized }),
            "finalized {finalized}: {:?}",
            insp.warnings
        );
        assert_eq!(
            sign_now(&mut psbt),
            Err(Error::Blocked(vec![WarningKind::AmountUnverified]))
        );
    }

    // A finalized P2WSH and a finalized P2SH input read the same.
    let script = ScriptBuf::from_bytes(vec![0x51]);
    for spk in [script.to_p2wsh(), script.to_p2sh()] {
        let mut psbt = two_inputs(ScriptType::NativeSegwit);
        finalize_understated(&mut psbt, 1);
        psbt.inner_mut().inputs[1]
            .witness_utxo
            .as_mut()
            .unwrap()
            .script_pubkey = spk;
        let insp = inspect(&c, &psbt, &ctx);
        assert!(has(&insp, Level::Blocked, &WarningKind::AmountUnverified));
        assert_eq!(
            sign_now(&mut psbt),
            Err(Error::Blocked(vec![WarningKind::AmountUnverified]))
        );
    }

    // Not blocked: the previous transaction carried beside it.
    let mut psbt = two_inputs(ScriptType::NativeSegwit);
    finalize_understated(&mut psbt, 1);
    let other = two_inputs(ScriptType::NativeSegwit);
    psbt.inner_mut().inputs[1].witness_utxo = other.inner().inputs[1].witness_utxo.clone();
    psbt.inner_mut().inputs[1].non_witness_utxo = other.inner().inputs[1].non_witness_utxo.clone();
    assert!(!has(
        &inspect(&c, &psbt, &ctx),
        Level::Blocked,
        &WarningKind::AmountUnverified
    ));

    // Not blocked: a taproot input commits every signature to every amount.
    let mut psbt = two_inputs(ScriptType::Taproot);
    finalize_understated(&mut psbt, 1);
    assert!(!has(
        &inspect(&c, &psbt, &ctx),
        Level::Blocked,
        &WarningKind::AmountUnverified
    ));

    // Not blocked: one input alone, as for an input not finalized.
    let mut psbt = basic(ScriptType::NativeSegwit);
    finalize_understated(&mut psbt, 0);
    assert!(!has(
        &inspect(&c, &psbt, &ctx),
        Level::Blocked,
        &WarningKind::AmountUnverified
    ));
}

/// Invariant: A high fee and an absurd fee rate are dangers that sign only once each is held by name, and a kind no hold accepts refuses even beside them.
/// Regression: Holding one danger passes all of them, or a not-holdable kind in the held list is ignored.
/// Owner: domain
/// A fee this high is paid on purpose for a child paying for its parent,
/// a large batch or a consolidation (F136), so it is a danger a hold
/// passes: signing refuses it until each such danger is passed by name,
/// and refuses any kind no hold accepts.
#[test]
fn a_high_fee_and_an_absurd_rate_sign_only_after_the_hold() {
    let c = Compute::unchecked();
    let abandon = master(ABANDON, NET);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = insp_ctx(&keys);
    // Half of what it sends; then a third of it, at a rate above the limit.
    for (input, sends, change, rate) in [
        (100_000, 60_000, 10_000, false),
        (1_000_000, 600_000, 200_000, true),
    ] {
        let mut b = Build::new(ScriptType::NativeSegwit, NET);
        b.input_value = input;
        b.recipients.push((foreign_script(), sends));
        b.change = Some(change);
        let mut psbt = single_sig(&abandon, &b);
        let insp = inspect(&c, &psbt, &ctx);
        let held = insp.holdable();
        assert!(!insp.refuses(), "{:?}", insp.warnings);
        assert!(
            matches!(held[..], [WarningKind::HighFee { .. }, ..]),
            "{held:?}"
        );
        assert_eq!(held.contains(&WarningKind::AbsurdFeeRate), rate);
        assert_eq!(
            insp.fee_share_pct(),
            Some((input - sends - change) * 100 / sends)
        );
        let attempt = |psbt: &mut Psbt, accepted: &[WarningKind]| {
            sign(
                &c,
                psbt,
                &[&abandon],
                &[abandon.fingerprint()],
                &ctx,
                accepted,
                Nonce::LowR,
                Aux::Deterministic,
                &mut None,
                Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
            )
        };
        // Nothing held: nothing signed.
        assert_eq!(attempt(&mut psbt, &[]), Err(Error::Danger(held.clone())));
        assert!(nothing_signed(&psbt));
        // One of two held: the other still refuses.
        if rate {
            assert_eq!(
                attempt(&mut psbt, &held[..1]),
                Err(Error::Danger(vec![WarningKind::AbsurdFeeRate]))
            );
            assert!(nothing_signed(&psbt));
        }
        // A kind no hold accepts, beside the held ones: refused.
        let mut more = held.clone();
        more.push(WarningKind::AmountUnverified);
        assert_eq!(
            attempt(&mut psbt, &more),
            Err(Error::NotHoldable(WarningKind::AmountUnverified))
        );
        assert!(nothing_signed(&psbt));
        // Held: signed.
        let done = attempt(&mut psbt, &held).unwrap();
        assert_eq!(done.signed_inputs.len(), 1);
    }
}

/// Invariant: An input whose key origin is stripped is not the person's and is not signed, though the same key could sign it.
/// Regression: The signer tries every loaded key on every input instead of only the inputs whose origin names it.
/// Owner: domain
/// An input that names none of the loaded keys is never signed, though
/// it spends a coin of the same key: the signer signs only what a key
/// origin names (F136). The inspection does not count it as the person's.
#[test]
fn an_input_with_its_key_origin_stripped_is_not_signed() {
    let c = Compute::unchecked();
    let abandon = master(ABANDON, NET);
    let keys = [KeyRef::from_master(&c, &abandon, 0).unwrap()];
    let ctx = insp_ctx(&keys);
    for script_type in ScriptType::ALL {
        let mut psbt = two_inputs(script_type);
        let input = &mut psbt.inner_mut().inputs[1];
        input.bip32_derivation.clear();
        input.tap_key_origins.clear();
        let insp = inspect(&c, &psbt, &ctx);
        assert!(insp.inputs[0].is_ours, "{script_type}");
        assert!(!insp.inputs[1].is_ours, "{script_type}");
        let done = sign(
            &c,
            &mut psbt,
            &[&abandon],
            &[abandon.fingerprint()],
            &ctx,
            &insp.holdable(),
            Nonce::LowR,
            Aux::Deterministic,
            &mut None,
            Some(&faraday_crypto::Zeroizing::new([0u8; 32])),
        )
        .unwrap_or_else(|e| panic!("{script_type}: {e:?} {:?}", insp.warnings));
        assert_eq!(done.signed_inputs.len(), 1, "{script_type}");
        assert_eq!(done.signed_inputs[0].index, 0, "{script_type}");
        let stripped = &psbt.inner().inputs[1];
        assert!(stripped.partial_sigs.is_empty() && stripped.tap_key_sig.is_none());
    }
}

/// A PSBT of one native segwit input of `input` sat paying `outputs`.
fn paying(input: u64, outputs: &[u64]) -> Psbt {
    let mut b = Build::new(ScriptType::NativeSegwit, NET);
    b.input_value = input;
    for &o in outputs {
        b.recipients.push((foreign_script(), o));
    }
    single_sig(&master(ABANDON, NET), &b)
}

fn out_of_range(insp: &Inspection, detail: &faraday_psbt::Detail) -> bool {
    insp.warnings.iter().any(|w| {
        w.level == Level::Blocked && w.kind == WarningKind::AmountOutOfRange && &w.detail == detail
    })
}

// Bitcoin Core's CheckTransaction: an output over MAX_MONEY is
// "bad-txns-vout-toolarge", outputs whose total is over it
// "bad-txns-txouttotal-toolarge"; CheckTxInputs: an amount spent, or
// their total, over it is "bad-txns-inputvalues-outofrange". MAX_MONEY
// itself is in range.
/// Invariant: An output, the outputs' total, or an amount spent over 21 million bitcoin blocks signing, as Bitcoin Core refuses them, and the total itself is in range.
/// Regression: The total is summed with wrapping arithmetic or the bound compared with >= so MAX_MONEY is refused.
/// Owner: domain
#[test]
fn amounts_over_21_million_bitcoin_block_signing_as_core_refuses_them() {
    let max = Amount::MAX_MONEY.to_sat();
    let outputs = faraday_psbt::Detail::OutputsOverMaxMoney;
    let inputs = faraday_psbt::Detail::InputsOverMaxMoney;

    let insp = inspect_with_abandon(&paying(max, &[max - 1_000]));
    assert!(!has(&insp, Level::Blocked, &WarningKind::AmountOutOfRange));
    assert_eq!(insp.total_out.to_sat(), max - 1_000);
    assert_eq!(insp.fee.to_sat(), 1_000);

    // One output a satoshi over.
    let mut psbt = paying(max, &[max + 1]);
    assert!(out_of_range(&inspect_with_abandon(&psbt), &outputs));
    assert!(matches!(
        sign_abandon(&mut psbt, &[]),
        Err(Error::Blocked(k)) if k.contains(&WarningKind::AmountOutOfRange)
    ));
    assert!(nothing_signed(&psbt));

    // Two outputs each in range, their total over; and two whose total
    // passes u64.
    let insp = inspect_with_abandon(&paying(max, &[max, 1]));
    assert!(out_of_range(&insp, &outputs));
    assert_eq!(insp.fee_rate_sat_vb, None);
    let insp = inspect_with_abandon(&paying(max, &[u64::MAX, u64::MAX]));
    assert!(out_of_range(&insp, &outputs));

    // The amount an input spends, over.
    let mut psbt = paying(max + 1, &[1_000]);
    assert!(out_of_range(&inspect_with_abandon(&psbt), &inputs));
    assert!(matches!(
        sign_abandon(&mut psbt, &[]),
        Err(Error::Blocked(k)) if k.contains(&WarningKind::AmountOutOfRange)
    ));
}

fn unknown_fields(insp: &Inspection) -> Vec<&Warning> {
    insp.warnings
        .iter()
        .filter(|w| matches!(w.kind, WarningKind::UnknownFields { .. }))
        .collect()
}

fn fixture(text: &str) -> Psbt {
    let c = Compute::unchecked();
    Psbt::parse_base64(&c, text.trim()).expect("a committed fixture")
}

const DEMO: &str = include_str!("../../../../tools/vectors/psbt/demo-regtest.psbt");

/// Invariant: A MuSig2 field the reader refuses (a malformed nonce or participants field, or a script-path entry) is counted among the fields not read.
/// Regression: A refused MuSig2 field is counted as read, so the file says less than it carries (main 4dda26858).
/// Owner: domain
#[test]
fn a_malformed_musig_field_is_stated_as_not_read() {
    let key = |type_value, len| bitcoin::psbt::raw::Key {
        type_value,
        key: vec![2; len],
    };
    let mut psbt = fixture(DEMO);
    psbt.inner_mut().inputs[0]
        .unknown
        .insert(key(0x1b, 26), vec![2; 66]);
    let insp = inspect_with_abandon(&psbt);
    assert_eq!(
        unknown_fields(&insp)[0].kind,
        WarningKind::UnknownFields { count: 1 }
    );
    psbt.inner_mut().outputs[0]
        .unknown
        .insert(key(0x08, 21), vec![2; 33]);
    let insp = inspect_with_abandon(&psbt);
    assert_eq!(
        unknown_fields(&insp)[0].kind,
        WarningKind::UnknownFields { count: 2 }
    );
}

/// Invariant: A PSBT whose MuSig2 and taproot fields are all read states no unread fields.
/// Regression: A well-formed MuSig2 field the reader uses is counted as not read.
/// Owner: domain
#[test]
fn psbts_without_unread_pairs_state_none() {
    for text in [
        DEMO,
        include_str!("../../../../tools/vectors/psbt/wallet-musig-core-first-signed.psbt"),
        include_str!("../../../../tools/vectors/psbt/wallet-musig-device-first-signed.psbt"),
        include_str!("../../../../tools/vectors/psbt/wallet-tapmulti-signed.psbt"),
    ] {
        assert!(unknown_fields(&inspect_with_abandon(&fixture(text))).is_empty());
    }
}
