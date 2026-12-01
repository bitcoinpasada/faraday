//! The words of what the signing and the finish refuse: lines of the strings file, filled with
//! what they name. A refusal is kept as the `Text` it says (as `main` does), worded once.

use faraday_port::Text;
use faraday_psbt::Error as PsbtError;
use faraday_psbt::Reason as R;
use faraday_psbt::musig::Error as M;
use faraday_strings::Strings;

use crate::problem::Cause;

fn n(v: usize) -> Text {
    Text::of(&v.to_string())
}

/// Why faraday-psbt refused to sign or finish, in the strings file's words: its errors are kinds.
pub(crate) fn sign_error_text(e: &PsbtError, st: &'static Strings) -> Text {
    match e {
        PsbtError::Base64 => Text::of(st.psbt_error_base64),
        PsbtError::NotPsbt => Text::of(st.psbt_error_not_psbt),
        PsbtError::Parse(_) => Text::of(st.psbt_error_parse),
        PsbtError::UnsupportedVersion(v) => Text::fill(st.psbt_error_version, &[&v.to_string()]),
        PsbtError::MissingUtxo { input } => Text::fill(st.psbt_error_no_utxo, &[&n(*input)]),
        // Said whole, as the spend's refusal.
        PsbtError::Unsupported {
            reason: R::CodeSeparator,
            ..
        } => Text::of(st.sign_codeseparator),
        PsbtError::Unsupported { input, reason } | PsbtError::Finalize { input, reason } => {
            Text::fill(st.psbt_error_input, &[&n(*input), reason_text(*reason, st)])
        }
        PsbtError::KeyMismatch { input } => Text::fill(st.psbt_error_key_mismatch, &[&n(*input)]),
        PsbtError::NoNonceSeed => Text::of(st.no_randomness),
        PsbtError::NoSuchKey(fp) => Text::fill(st.psbt_error_no_such_key, &[&fp.to_string()]),
        PsbtError::Danger(kinds) => Text::fill(st.psbt_error_danger, &[&n(kinds.len())]),
        PsbtError::NotHoldable(_) => Text::of(st.psbt_error_not_holdable),
        PsbtError::Blocked(kinds) => Text::fill(st.psbt_error_blocked, &[&n(kinds.len())]),
        PsbtError::Sighash { input } => Text::fill(st.psbt_error_sighash, &[&n(*input)]),
        PsbtError::VerifyFailed { input } => Text::fill(st.psbt_error_verify, &[&n(*input)]),
        PsbtError::Nondeterministic { input } => {
            Text::fill(st.psbt_error_nondeterministic, &[&n(*input)])
        }
        PsbtError::MusigPartialSig { input, participant } => {
            Text::fill(st.psbt_error_musig_partial, &[&n(*input), participant])
        }
        PsbtError::Extract(why) => Text::fill(st.psbt_error_extract, &[why]),
    }
}

/// Why an input is not signed or finished, in the strings file's words.
pub(crate) fn reason_text(r: R, st: &'static Strings) -> &'static str {
    match r {
        R::PrevTxNotSpent => st.psbt_reason_prev_tx_not_spent,
        R::PrevTxNoOutput => st.psbt_reason_prev_tx_no_output,
        R::UtxosDisagree => st.psbt_reason_utxos_disagree,
        R::WitnessUtxoForLegacy => st.psbt_reason_witness_utxo_legacy,
        R::NoRedeemScript => st.psbt_reason_no_redeem_script,
        R::RedeemScriptMismatch => st.psbt_reason_redeem_mismatch,
        R::NoWitnessScript => st.psbt_reason_no_witness_script,
        R::WitnessScriptMismatch => st.psbt_reason_witness_mismatch,
        R::NoPrevTx => st.psbt_reason_no_prev_tx,
        R::NoTaprootPathOurs => st.psbt_reason_no_taproot_path_ours,
        R::NoTaprootLeafOrKey => st.psbt_reason_no_taproot_leaf_or_key,
        R::UnknownScript => st.psbt_reason_unknown_script,
        R::CodeSeparator => st.sign_codeseparator,
        R::NoInternalKey => st.psbt_reason_no_internal_key,
        R::StrayRedeemScript => st.psbt_reason_stray_redeem_script,
        R::StrayWitnessScript => st.psbt_reason_stray_witness_script,
        R::RedeemScriptTooLong => st.psbt_reason_redeem_too_long,
        R::Musig(M::Participants) => st.psbt_reason_musig_participants,
        R::Musig(M::EntryKey) => st.psbt_reason_musig_entry_key,
        R::Musig(M::Nonce) => st.psbt_reason_musig_nonce,
        R::Musig(M::Signature) => st.psbt_reason_musig_signature,
        R::Musig(M::ScriptPath) => st.psbt_reason_musig_script_path,
        R::MusigMalformed => st.psbt_reason_musig_malformed,
        R::MusigSighashDefault => st.psbt_reason_musig_sighash,
        R::MusigNonceNotDrawn => st.psbt_reason_musig_nonce_not_drawn,
        R::MusigNonceMissing => st.psbt_reason_musig_nonce_missing,
        R::MusigOtherNonces => st.psbt_reason_musig_other_nonces,
        R::MusigNonces => st.psbt_reason_musig_nonces,
        R::MusigNoWallet => st.psbt_reason_musig_no_wallet,
        R::MusigNoAggregate => st.psbt_reason_musig_no_aggregate,
        R::MusigNotFieldKey => st.psbt_reason_musig_not_field_key,
        R::MusigNoInternalKey => st.psbt_reason_musig_no_internal_key,
        R::MusigNoChainIndex => st.psbt_reason_musig_no_chain_index,
        R::MusigNotDerived => st.psbt_reason_musig_not_derived,
        R::MusigInternalNotAggregate => st.psbt_reason_musig_internal,
        R::MusigNoTweak => st.psbt_reason_musig_no_tweak,
        R::MusigNotWalletAddress => st.psbt_reason_musig_not_wallet,
    }
}

impl Cause {
    /// The refusal in the strings file's words.
    #[must_use]
    pub fn words(&self, st: &'static Strings) -> Text {
        let at = |line: &str, input: usize| Text::fill(line, &[&n(input)]);
        let named = |line: &str, source: &str| Text::fill(line, &[source]);
        let named_at =
            |line: &str, source: &str, input: usize| Text::fill(line, &[source, &n(input)]);
        match self {
            Cause::NotAPsbt => Text::of(st.wallet_not_a_psbt),
            Cause::OtherTransaction(s) => named(st.wallet_psbt_other_transaction, s),
            Cause::SighashFieldOther(s) => named(st.wallet_sighash_field_other, s),
            Cause::CannotCombine(e) => named(st.wallet_cannot_combine, e),
            Cause::BadSignature(s) => named(st.wallet_a_signature, s),
            Cause::SighashOther(s) => named(st.wallet_sighash_other, s),
            Cause::OutputsDiffer(s, i) => named_at(st.wallet_outputs_differ_unproven, s, *i),
            Cause::FileStatesFalse(s, i) => named_at(st.wallet_file_states_false, s, *i),
            Cause::FinalsDiffer(s, i) => named_at(st.wallet_finals_differ, s, *i),
            Cause::SignatureUnchecked(s, i) => named_at(st.wallet_signature_unchecked, s, *i),
            Cause::ScriptsDiffer(s, i) => named_at(st.wallet_scripts_differ, s, *i),
            Cause::PrevDisagree(i) => at(st.psbt_final_prev_disagree, *i),
            Cause::WitnessMismatch(i) => at(st.psbt_warn_witness_mismatch, *i),
            Cause::FinalSignatureRefused(i) => at(st.psbt_final_signature_refused, *i),
            Cause::PrevUnread(i) => at(st.psbt_final_prev_unread, *i),
            Cause::PrevFalse(i) => at(st.psbt_prev_false, *i),
            Cause::NonceHeld => Text::of(st.spend_nonce_held),
            Cause::NotEnoughSignatures => Text::of(st.wallet_not_enough_signatures),
            Cause::ScriptUnsatisfied => Text::of(st.wallet_script_unsatisfied),
            Cause::Sign(e) => sign_error_text(e, st),
        }
    }
}
