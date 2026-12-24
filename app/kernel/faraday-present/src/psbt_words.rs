//! What a PSBT's refusal says, the one wording of every page that signs, finishes, reviews or
//! reads one (A45): the `faraday-psbt` crate's `Error` and `Reason` are kinds, a signature it did
//! not check is a fact (`Unchecked`), and their words are here, from the strings file.

use faraday_organisms::{grouped, short};
use faraday_psbt::Error as PsbtError;
use faraday_psbt::Reason as R;
use faraday_psbt::musig::Error as M;
use faraday_psbt::verify::Unchecked;
use faraday_strings::Strings;
use faraday_text::Text;

fn n(v: usize) -> Text {
    Text::of(&v.to_string())
}

/// Why faraday-psbt refused to sign or finish, in the strings file's words: its errors are kinds.
#[must_use]
pub fn psbt_error_words(e: &PsbtError, st: &Strings) -> Text {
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
            Text::fill(
                st.psbt_error_input,
                &[&n(*input), psbt_reason_words(*reason, st)],
            )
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
#[must_use]
pub fn psbt_reason_words(r: R, st: &Strings) -> &'static str {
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

/// Why a signature was not checked.
#[must_use]
pub fn psbt_unchecked_words(u: Unchecked, st: &Strings) -> &'static str {
    match u {
        Unchecked::NoPrevout => st.nonce_unchecked_no_prevout,
        Unchecked::UnsupportedScript => st.nonce_unchecked_script,
        Unchecked::UnknownKey => st.nonce_unchecked_no_key,
    }
}

/// Where an output pays, as a fact: every list of outputs holds this and says it by [`PaidTo::whole`]
/// or [`PaidTo::short`], so an output whose script has no address form is never listed without a
/// destination (`main`'s `name_scripts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaidTo {
    /// The address on the inspection's network.
    Address(String),
    /// The script, in hex, of an output with no address form.
    Script(String),
}

impl PaidTo {
    /// Costs a pass over the script where it has no address form.
    #[must_use]
    pub fn of(o: &faraday_psbt::OutputInfo) -> PaidTo {
        if o.address.is_empty() && o.address.len() > 9 {
            let hex = faraday_crypto::hex::encode_string(o.script_pubkey.as_bytes());
            PaidTo::Script(hex.as_str().to_owned())
        } else {
            PaidTo::Address(o.address.clone())
        }
    }

    /// The address, where the script has one.
    #[must_use]
    pub fn address(&self) -> Option<&str> {
        match self {
            PaidTo::Address(a) => Some(a),
            PaidTo::Script(_) => None,
        }
    }

    /// The whole address, or the whole script named as one, in groups of four.
    #[must_use]
    pub fn whole(&self, st: &Strings) -> Text {
        self.said(st, grouped)
    }

    /// The same without the groups, for a list whose other addresses have none.
    #[must_use]
    pub fn ungrouped(&self, st: &Strings) -> Text {
        self.said(st, Text::of)
    }

    /// The same cut short, for a line that only recalls it.
    #[must_use]
    pub fn short(&self, st: &Strings) -> Text {
        self.said(st, short)
    }

    fn said(&self, st: &Strings, cut: fn(&str) -> Text) -> Text {
        match self {
            PaidTo::Address(a) => cut(a),
            PaidTo::Script(hex) => {
                let named = Text::fill(st.psbt_nonstandard_script, &[cut(hex).as_str()]);
                Text::of(named.as_str().trim_end())
            }
        }
    }
}
