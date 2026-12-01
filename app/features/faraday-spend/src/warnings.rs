//! The words of Review's warnings (`main`'s `review.rs` `warning_text`): each warning of the
//! inspection said from its kind and the data it states, in the strings file's words. A30: the
//! domain forms no text, so a warning is kept as its `Detail` and worded where it is shown.

use faraday_bip::spend::Lock;
use faraday_port::Text;
use faraday_psbt::verify::Unchecked;
use faraday_psbt::{Detail, Locktime, LocktimeKind, RelativeLock, ScriptKind, SighashKind};
use faraday_strings::Strings;

use crate::words::reason_text;

fn n(v: usize) -> Text {
    Text::of(&v.to_string())
}

fn shown<T: core::fmt::Display>(v: T) -> Text {
    Text::of(&v.to_string())
}

/// A wait a spend path takes.
fn wait_text(lock: Lock, st: &'static Strings) -> Text {
    match lock {
        Lock::Blocks(c) => Text::fill(st.psbt_wait_blocks, &[&shown(c)]),
        Lock::Intervals(c) => Text::fill(st.psbt_wait_intervals, &[&shown(c)]),
        Lock::Height(c) => Text::fill(st.psbt_wait_height, &[&shown(c)]),
        Lock::Time(c) => Text::fill(st.psbt_wait_time, &[&shown(c)]),
        Lock::Preimage => Text::of(st.psbt_wait_preimage),
    }
}

/// A transaction's locktime.
fn locktime_text(lt: Locktime, st: &'static Strings) -> Text {
    match lt.kind {
        LocktimeKind::Time(t) => match lt.date {
            Some(d) => Text::fill(
                st.psbt_locktime_time,
                &[&format!(
                    "{}-{:02}-{:02} {:02}:{:02}",
                    d.year, d.month, d.day, d.hour, d.minute
                )],
            ),
            None => Text::fill(st.psbt_locktime_time, &[&shown(t)]),
        },
        LocktimeKind::Height(h) => Text::fill(st.psbt_locktime_block, &[&shown(h)]),
        LocktimeKind::None => Text::fill(st.psbt_locktime_block, &["0"]),
    }
}

/// A sighash by its name, or one no algorithm accepts.
fn sighash_text(s: SighashKind, st: &'static Strings) -> Text {
    match s {
        SighashKind::Ecdsa(t) => shown(t),
        SighashKind::Taproot(t) => shown(t),
        SighashKind::NonStandard(v) => {
            Text::fill(st.psbt_sighash_nonstandard, &[&format!("0x{v:02x}")])
        }
    }
}

/// An input's kind of script, by its code name or in the strings file's words.
fn script_kind_text(k: ScriptKind, st: &'static Strings) -> Text {
    match k {
        ScriptKind::P2trScript => Text::of(st.psbt_kind_tr_script),
        ScriptKind::Miniscript { wrapper } => {
            Text::fill(st.psbt_kind_miniscript, &[&shown(wrapper)])
        }
        ScriptKind::Multisig { wrapper, m, n } => Text::fill(
            st.psbt_kind_multisig,
            &[&shown(wrapper), &shown(m), &shown(n)],
        ),
        ScriptKind::Unknown => Text::of(st.psbt_kind_unknown),
        ScriptKind::P2pkh | ScriptKind::P2shP2wpkh | ScriptKind::P2wpkh | ScriptKind::P2trKey => {
            shown(k)
        }
    }
}

/// Why a signature was not checked.
fn unchecked_text(u: Unchecked, st: &'static Strings) -> &'static str {
    match u {
        Unchecked::NoPrevout => st.nonce_unchecked_no_prevout,
        Unchecked::UnsupportedScript => st.nonce_unchecked_script,
        Unchecked::UnknownKey => st.nonce_unchecked_no_key,
    }
}

/// What a warning states, in the strings file's words, filled with what it is of.
#[must_use]
pub fn warning_words(d: &Detail, st: &'static Strings) -> Text {
    let at = |line: &str, args: &[&str]| Text::fill(line, args);
    match d {
        Detail::InputFault { input, reason } => at(
            st.psbt_error_input,
            &[&n(*input), reason_text(*reason, st)],
        ),
        Detail::AmountUnverified { input } => at(st.psbt_warn_amount_unverified, &[&n(*input)]),
        Detail::MissingUtxo { input } => at(st.psbt_warn_missing_utxo, &[&n(*input)]),
        Detail::CannotSign { input, reason } => at(
            st.psbt_warn_cannot_sign,
            &[&n(*input), reason_text(*reason, st)],
        ),
        Detail::KeyNotUnderAccount { input, key, path } => at(
            st.psbt_warn_key_not_under_account,
            &[&n(*input), &shown(key), &shown(path)],
        ),
        Detail::KeyInOtherScript { input, key, path } => at(
            st.psbt_warn_key_other_script,
            &[&n(*input), &shown(key), &shown(path)],
        ),
        Detail::KeyNotInput { input, key, path } => at(
            st.psbt_warn_key_not_input,
            &[&n(*input), &shown(key), &shown(path)],
        ),
        Detail::MultisigShapes {
            input,
            m,
            n: keys,
            first_m,
            first_n,
        } => at(
            st.psbt_warn_multisig_shapes,
            &[&n(*input), &n(*m), &n(*keys), &n(*first_m), &n(*first_n)],
        ),
        Detail::MusigNonceReplaced { input } => {
            at(st.psbt_warn_musig_nonce_replaced, &[&n(*input)])
        }
        Detail::WalletNotRegistered { input } => {
            at(st.psbt_warn_wallet_not_registered, &[&n(*input)])
        }
        Detail::NoWalletForScript { input, taproot } => at(
            if *taproot {
                st.step_input_no_wallet_tree
            } else {
                st.step_input_no_wallet_script
            },
            &[&n(*input)],
        ),
        Detail::TimelockNotMet { input, lock } => at(
            st.psbt_warn_timelock,
            &[&n(*input), &wait_text(*lock, st)],
        ),
        Detail::DataOutput { output } => at(st.psbt_warn_data_output, &[&n(*output)]),
        Detail::NonStandardOutput { output } => {
            at(st.psbt_warn_nonstandard_output, &[&n(*output)])
        }
        Detail::Dust { output, sat } => at(st.psbt_warn_dust, &[&n(*output), &shown(sat)]),
        Detail::SameAddress { first, second } => {
            at(st.psbt_warn_same_address, &[&n(*first), &n(*second)])
        }
        Detail::PaysToInput { output, input } => {
            at(st.psbt_warn_pays_to_input, &[&n(*output), &n(*input)])
        }
        Detail::OutputsExceedInputs => Text::of(st.psbt_warn_outputs_exceed),
        Detail::OutputsOverMaxMoney => Text::of(st.psbt_warn_outputs_over_max_money),
        Detail::MessageRequest => Text::of(st.psbt_warn_message_request),
        Detail::InputsOverMaxMoney => Text::of(st.psbt_warn_inputs_over_max_money),
        Detail::FeeShare { fee, pct } => {
            at(st.step_review_fee_share, &[&shown(fee), &shown(pct)])
        }
        Detail::FeeRate { sat_vb } => at(st.step_review_fee_rate, &[&shown(sat_vb)]),
        Detail::MixedScripts { kinds } => {
            let joined: Vec<String> = kinds
                .iter()
                .map(|k| script_kind_text(*k, st).as_str().to_string())
                .collect();
            at(st.psbt_warn_mixed_scripts, &[&joined.join(", ")])
        }
        Detail::Locktime(lt) => at(st.psbt_warn_locktime, &[&locktime_text(*lt, st)]),
        Detail::NoParticipatingKey => Text::of(st.psbt_warn_no_key),
        Detail::NonceReuse { key } => at(st.psbt_warn_nonce_reuse, &[key]),
        Detail::UnknownFields { count: 1 } => Text::of(st.psbt_warn_unknown_field),
        Detail::UnknownFields { count } => at(st.psbt_warn_unknown_fields, &[&shown(count)]),
        Detail::Inscription { input } => at(st.psbt_warn_inscription, &[&n(*input)]),
        Detail::MusigChangeSpoof { output } => {
            at(st.psbt_warn_musig_change_spoof, &[&n(*output)])
        }
        Detail::WalletChangeSpoof { output } => {
            at(st.psbt_warn_wallet_change_spoof, &[&n(*output)])
        }
        Detail::TransferToOwnWallet { output } => at(st.psbt_warn_transfer, &[&n(*output)]),
        Detail::ChangeKeyNotLoaded { output, key } => at(
            st.psbt_warn_change_not_loaded,
            &[&n(*output), &shown(key)],
        ),
        Detail::RelativeLock { input, lock } => {
            let wait = match lock {
                RelativeLock::Blocks(c) => Text::fill(st.psbt_wait_blocks, &[&shown(c)]),
                RelativeLock::Intervals(c) => Text::fill(st.psbt_wait_intervals, &[&shown(c)]),
            };
            at(st.psbt_warn_relative_lock, &[&n(*input), &wait])
        }
        Detail::ChangeFarIndex { output, index } => at(
            st.psbt_warn_change_far_index,
            &[&n(*output), &shown(index)],
        ),
        Detail::ChangeSpoof { output, key, path } => at(
            st.psbt_warn_change_spoof,
            &[&n(*output), &shown(key), &shown(path)],
        ),
        Detail::ChangeNotRegistered { output, key, path } => at(
            st.psbt_warn_change_not_registered,
            &[&n(*output), &shown(key), &shown(path)],
        ),
        Detail::ChangeNotUnderAccount { output, key, path } => at(
            st.psbt_warn_change_not_under_account,
            &[&n(*output), &shown(key), &shown(path)],
        ),
        Detail::KeyNetwork {
            key,
            loaded,
            checked,
        } => at(
            st.psbt_warn_key_network,
            &[&shown(key), loaded.name(), checked.name()],
        ),
        Detail::XpubNetwork { checked } => at(st.psbt_warn_xpub_network, &[checked.name()]),
        Detail::CoinType {
            output,
            index,
            path,
            coin,
            checked,
            expected,
        } => at(
            if *output {
                st.psbt_warn_coin_output
            } else {
                st.psbt_warn_coin_input
            },
            &[
                &n(*index),
                &shown(path),
                &shown(coin),
                checked.name(),
                &shown(expected),
            ],
        ),
        Detail::SighashNone { input, sighash } => at(
            st.psbt_warn_sighash_none,
            &[&n(*input), &sighash_text(*sighash, st)],
        ),
        Detail::SighashNonStandard { input, sighash } => at(
            st.psbt_warn_sighash_nonstandard,
            &[&n(*input), &sighash_text(*sighash, st)],
        ),
        Detail::SingleNoOutput { input } => {
            at(st.psbt_warn_single_no_output, &[&n(*input), &n(*input)])
        }
        Detail::Single { input } => at(st.psbt_warn_single, &[&n(*input), &n(*input)]),
        Detail::SighashPartial { input, sighash } => at(
            st.psbt_warn_sighash_partial,
            &[&n(*input), &sighash_text(*sighash, st)],
        ),
        Detail::SignatureInvalid { input, key } => {
            at(st.psbt_warn_signature_invalid, &[&n(*input), key])
        }
        Detail::SignatureInvalidUnkeyed { input } => {
            at(st.psbt_warn_signature_unkeyed, &[&n(*input)])
        }
        Detail::WitnessMismatch { input } => at(st.psbt_warn_witness_mismatch, &[&n(*input)]),
        Detail::FinalFieldsRefused { input } => {
            at(st.psbt_final_signature_refused, &[&n(*input)])
        }
        Detail::SignatureUnchecked {
            input,
            reason,
            preimage,
        } => {
            if *preimage {
                at(st.psbt_warn_preimage_unchecked, &[&shown(input)])
            } else {
                at(
                    st.psbt_warn_signature_unchecked,
                    &[&shown(input), unchecked_text(*reason, st)],
                )
            }
        }
        Detail::SignedNone {
            input,
            key,
            signed,
            asked,
        } => at(
            st.psbt_warn_signed_none,
            &[
                &n(*input),
                key,
                &sighash_text(*signed, st),
                &sighash_text(*asked, st),
            ],
        ),
        Detail::SignedStricter {
            input,
            key,
            signed,
            asked,
        } => at(
            st.psbt_warn_signed_stricter,
            &[
                &n(*input),
                key,
                &sighash_text(*signed, st),
                &sighash_text(*asked, st),
            ],
        ),
        Detail::SignedOther {
            input,
            key,
            signed,
            asked,
        } => at(
            st.psbt_warn_signed_other,
            &[
                &n(*input),
                key,
                &sighash_text(*signed, st),
                &sighash_text(*asked, st),
            ],
        ),
    }
}
