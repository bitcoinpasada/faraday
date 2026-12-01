//! The words of what the signing and the finish refuse: lines of the strings file, filled with
//! what they name. A refusal is kept as the `Text` it says (as `main` does), worded once.

use faraday_port::Text;
use faraday_psbt::Error as PsbtError;
use faraday_psbt::Reason as R;
use faraday_psbt::musig::Error as M;
use faraday_strings::EN;

use crate::problem::Cause;

fn n(v: usize) -> Text {
    Text::of(&v.to_string())
}

/// Why faraday-psbt refused to sign or finish, in the strings file's words: its errors are kinds.
pub(crate) fn sign_error_text(e: &PsbtError) -> Text {
    match e {
        PsbtError::Base64 => Text::of(EN.psbt_error_base64),
        PsbtError::NotPsbt => Text::of(EN.psbt_error_not_psbt),
        PsbtError::Parse(_) => Text::of(EN.psbt_error_parse),
        PsbtError::UnsupportedVersion(v) => Text::fill(EN.psbt_error_version, &[&v.to_string()]),
        PsbtError::MissingUtxo { input } => Text::fill(EN.psbt_error_no_utxo, &[&n(*input)]),
        // Said whole, as the spend's refusal.
        PsbtError::Unsupported {
            reason: R::CodeSeparator,
            ..
        } => Text::of(EN.sign_codeseparator),
        PsbtError::Unsupported { input, reason } | PsbtError::Finalize { input, reason } => {
            Text::fill(EN.psbt_error_input, &[&n(*input), reason_text(*reason)])
        }
        PsbtError::KeyMismatch { input } => Text::fill(EN.psbt_error_key_mismatch, &[&n(*input)]),
        PsbtError::NoNonceSeed => Text::of(EN.no_randomness),
        PsbtError::NoSuchKey(fp) => Text::fill(EN.psbt_error_no_such_key, &[&fp.to_string()]),
        PsbtError::Danger(kinds) => Text::fill(EN.psbt_error_danger, &[&n(kinds.len())]),
        PsbtError::NotHoldable(_) => Text::of(EN.psbt_error_not_holdable),
        PsbtError::Blocked(kinds) => Text::fill(EN.psbt_error_blocked, &[&n(kinds.len())]),
        PsbtError::Sighash { input } => Text::fill(EN.psbt_error_sighash, &[&n(*input)]),
        PsbtError::VerifyFailed { input } => Text::fill(EN.psbt_error_verify, &[&n(*input)]),
        PsbtError::Nondeterministic { input } => {
            Text::fill(EN.psbt_error_nondeterministic, &[&n(*input)])
        }
        PsbtError::MusigPartialSig { input, participant } => {
            Text::fill(EN.psbt_error_musig_partial, &[&n(*input), participant])
        }
        PsbtError::Extract(why) => Text::fill(EN.psbt_error_extract, &[why]),
    }
}

/// Why an input is not signed or finished, in the strings file's words.
pub(crate) fn reason_text(r: R) -> &'static str {
    match r {
        R::PrevTxNotSpent => EN.psbt_reason_prev_tx_not_spent,
        R::PrevTxNoOutput => EN.psbt_reason_prev_tx_no_output,
        R::UtxosDisagree => EN.psbt_reason_utxos_disagree,
        R::WitnessUtxoForLegacy => EN.psbt_reason_witness_utxo_legacy,
        R::NoRedeemScript => EN.psbt_reason_no_redeem_script,
        R::RedeemScriptMismatch => EN.psbt_reason_redeem_mismatch,
        R::NoWitnessScript => EN.psbt_reason_no_witness_script,
        R::WitnessScriptMismatch => EN.psbt_reason_witness_mismatch,
        R::NoPrevTx => EN.psbt_reason_no_prev_tx,
        R::NoTaprootPathOurs => EN.psbt_reason_no_taproot_path_ours,
        R::NoTaprootLeafOrKey => EN.psbt_reason_no_taproot_leaf_or_key,
        R::UnknownScript => EN.psbt_reason_unknown_script,
        R::CodeSeparator => EN.sign_codeseparator,
        R::NoInternalKey => EN.psbt_reason_no_internal_key,
        R::StrayRedeemScript => EN.psbt_reason_stray_redeem_script,
        R::StrayWitnessScript => EN.psbt_reason_stray_witness_script,
        R::RedeemScriptTooLong => EN.psbt_reason_redeem_too_long,
        R::Musig(M::Participants) => EN.psbt_reason_musig_participants,
        R::Musig(M::EntryKey) => EN.psbt_reason_musig_entry_key,
        R::Musig(M::Nonce) => EN.psbt_reason_musig_nonce,
        R::Musig(M::Signature) => EN.psbt_reason_musig_signature,
        R::Musig(M::ScriptPath) => EN.psbt_reason_musig_script_path,
        R::MusigMalformed => EN.psbt_reason_musig_malformed,
        R::MusigSighashDefault => EN.psbt_reason_musig_sighash,
        R::MusigNonceNotDrawn => EN.psbt_reason_musig_nonce_not_drawn,
        R::MusigNonceMissing => EN.psbt_reason_musig_nonce_missing,
        R::MusigOtherNonces => EN.psbt_reason_musig_other_nonces,
        R::MusigNonces => EN.psbt_reason_musig_nonces,
        R::MusigNoWallet => EN.psbt_reason_musig_no_wallet,
        R::MusigNoAggregate => EN.psbt_reason_musig_no_aggregate,
        R::MusigNotFieldKey => EN.psbt_reason_musig_not_field_key,
        R::MusigNoInternalKey => EN.psbt_reason_musig_no_internal_key,
        R::MusigNoChainIndex => EN.psbt_reason_musig_no_chain_index,
        R::MusigNotDerived => EN.psbt_reason_musig_not_derived,
        R::MusigInternalNotAggregate => EN.psbt_reason_musig_internal,
        R::MusigNoTweak => EN.psbt_reason_musig_no_tweak,
        R::MusigNotWalletAddress => EN.psbt_reason_musig_not_wallet,
    }
}

impl Cause {
    /// The refusal in the strings file's words.
    #[must_use]
    pub fn words(&self) -> Text {
        let at = |line: &str, input: usize| Text::fill(line, &[&n(input)]);
        let named = |line: &str, source: &str| Text::fill(line, &[source]);
        let named_at =
            |line: &str, source: &str, input: usize| Text::fill(line, &[source, &n(input)]);
        match self {
            Cause::NotAPsbt => Text::of(EN.wallet_not_a_psbt),
            Cause::OtherTransaction(s) => named(EN.wallet_psbt_other_transaction, s),
            Cause::SighashFieldOther(s) => named(EN.wallet_sighash_field_other, s),
            Cause::CannotCombine(e) => named(EN.wallet_cannot_combine, e),
            Cause::BadSignature(s) => named(EN.wallet_a_signature, s),
            Cause::SighashOther(s) => named(EN.wallet_sighash_other, s),
            Cause::OutputsDiffer(s, i) => named_at(EN.wallet_outputs_differ_unproven, s, *i),
            Cause::FileStatesFalse(s, i) => named_at(EN.wallet_file_states_false, s, *i),
            Cause::FinalsDiffer(s, i) => named_at(EN.wallet_finals_differ, s, *i),
            Cause::SignatureUnchecked(s, i) => named_at(EN.wallet_signature_unchecked, s, *i),
            Cause::ScriptsDiffer(s, i) => named_at(EN.wallet_scripts_differ, s, *i),
            Cause::PrevDisagree(i) => at(EN.psbt_final_prev_disagree, *i),
            Cause::WitnessMismatch(i) => at(EN.psbt_warn_witness_mismatch, *i),
            Cause::FinalSignatureRefused(i) => at(EN.psbt_final_signature_refused, *i),
            Cause::PrevUnread(i) => at(EN.psbt_final_prev_unread, *i),
            Cause::PrevFalse(i) => at(EN.psbt_prev_false, *i),
            Cause::NonceHeld => Text::of(EN.spend_nonce_held),
            Cause::NotEnoughSignatures => Text::of(EN.wallet_not_enough_signatures),
            Cause::ScriptUnsatisfied => Text::of(EN.wallet_script_unsatisfied),
            Cause::Sign(e) => sign_error_text(e),
        }
    }
}
