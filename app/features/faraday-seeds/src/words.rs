//! The words of what the sheets say: lines of the strings file, filled with what they name.

use faraday_kernel::{Line, Refused, Show, Worded};
use faraday_pass_field::Refused as Typing;
use faraday_psbt::Error as PsbtError;
use faraday_psbt::Reason as R;
use faraday_psbt::musig::Error as M;
use faraday_strings::EN;
use faraday_text::Text;

use crate::read::Problem as ReadProblem;
use crate::state::{Lacks, Taken};
use crate::sweep::Problem as SweepProblem;
use crate::update::Refusal;

fn n(v: usize) -> Text {
    Text::of(&v.to_string())
}

/// The stick's refusal: keys load only with none attached.
fn stick(medium: faraday_port::values::Medium, show: &Show<'_>) -> Line {
    let s = show.strings();
    Line::Filled(Text::fill(
        s.stick_keys_keys_load,
        &[show.medium(medium).noun()],
    ))
}

impl Worded for ReadProblem {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            ReadProblem::Differ => Line::Fixed(s.pass_pair_differ),
            ReadProblem::TypePassphrase => Line::Fixed(s.seed_read_type_passphrase),
            ReadProblem::KeyAlready(k) => {
                Line::Filled(Text::fill(s.seed_read_key_already, &[&n(*k)]))
            }
            ReadProblem::NotWalletKey(fp, name) => Line::Filled(Text::fill(
                s.scan_key_is_not_one,
                &[&fp.to_string().to_uppercase(), name],
            )),
            ReadProblem::Typing(Typing::Ascii) => Line::Fixed(s.passphrase_ascii_only),
            ReadProblem::Typing(Typing::TooLong) => Line::Fixed(s.passphrase_too_long),
            ReadProblem::Typing(Typing::Stick) => stick(faraday_port::values::Medium::Stick, show),
            ReadProblem::Taken(t) => taken(t, show),
            ReadProblem::Stick(medium) => stick(*medium, show),
        }
    }
}

impl Worded for SweepProblem {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            SweepProblem::NotAKey => Line::Fixed(s.wif_not_a_key),
            SweepProblem::MainnetKey(net) => {
                Line::Filled(Text::fill(s.sweep_mainnet_key, &[net.name()]))
            }
            SweepProblem::TestKey => Line::Fixed(s.sweep_test_key),
            SweepProblem::Stick(medium) => stick(*medium, show),
            SweepProblem::SelfTest => Line::Fixed(s.vault_load_after_selftest),
            SweepProblem::NotPsbt => Line::Fixed(s.sweep_not_psbt),
            SweepProblem::Elsewhere => Line::Fixed(s.sweep_elsewhere),
            SweepProblem::Practice => Line::Fixed(s.practice_refused),
            SweepProblem::Signing(t) => Line::Filled(t.clone()),
            SweepProblem::NotWritten => Line::Fixed(s.spend_v2_not_written),
        }
    }
}

impl Worded for Lacks {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Lacks::Derivation => Line::Fixed(s.seeds_type_a_derivation),
            Lacks::SeedUnloaded => Line::Fixed(s.seeds_seed_unloaded),
            Lacks::NoSeedYet => Line::Fixed(s.seeds_no_seed_yet),
            Lacks::NoAccount(at) => {
                Line::Filled(Text::fill(s.seeds_key_has_no_account, &[&n(*at)]))
            }
            Lacks::NotAccount(at) => Line::Filled(Text::fill(s.seeds_not_account_key, &[&n(*at)])),
            Lacks::OtherNetwork(at, key, session) => Line::Filled(Text::fill(
                s.seeds_key_is_a_key,
                &[&n(*at), key.name(), session.name()],
            )),
            Lacks::KeysInHand(have, wanted) => Line::Filled(Text::fill(
                s.seeds_of_keys_in_hand,
                &[&n(*have), &n(*wanted)],
            )),
            Lacks::Keys(t) => Line::Filled(t.clone()),
            Lacks::Taken(t) => taken(t, show),
        }
    }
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
fn reason_text(r: R) -> &'static str {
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

/// What the key store refused, in words.
pub(crate) fn taken(t: &Taken, show: &Show<'_>) -> Line {
    let s = show.strings();
    match t {
        Taken::Words(t) => Line::Filled(t.clone()),
        Taken::Stick => stick(faraday_port::values::Medium::Stick, show),
        Taken::NotAllowed => Line::Fixed(s.practice_refused),
        Taken::SelfTest => Line::Fixed(s.vault_load_after_selftest),
        Taken::Other => Line::Fixed(s.seeds_not_taken),
    }
}

/// What a key the sheet added says: the note Add a key gives for a key it adds.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub(crate) enum Said {
    /// The key of this fingerprint is in the session.
    Added(faraday_bip::keys::Fingerprint),
}

impl Worded for Said {
    fn names_key(&self) -> Option<faraday_bip::keys::Fingerprint> {
        match self {
            Said::Added(fp) => Some(*fp),
        }
    }

    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Said::Added(fp) => Line::Filled(Text::fill(
                show.strings().entry_add_key_added,
                &[&Text::formatted(format_args!("{fp}"))],
            )),
        }
    }
}

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::Practice => Line::Fixed(s.practice_refused),
            Refusal::Stick(medium) => stick(*medium, show),
            Refusal::NoFreeSlot => Line::Fixed(s.seeds_no_free_slot),
        }
    }
}

impl Refused for Refusal {}

/// The name the wallet is made under: "Typed seed" or "Typed seeds", then a number until it is
/// not taken.
pub(crate) fn wallet_name(n: usize, taken: impl Fn(&str) -> bool) -> Text {
    let base = if n == 1 {
        EN.seeds_typed_seed
    } else {
        EN.seeds_typed_seeds
    };
    std::iter::once(Text::of(base))
        .chain((2..).map(|k| Text::of(&format!("{base} {k}"))))
        .find(|x| !taken(x))
        .unwrap_or_else(|| Text::of(base))
}

/// A wallet policy refusal in words, from the strings.
pub(crate) fn policy_text(e: &faraday_bip::policy::Error) -> Text {
    faraday_strings::bip::policy_error(e)
}
