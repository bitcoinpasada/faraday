//! The words of what the sheets say: lines of the strings file, filled with what they name.

use faraday_kernel::{Line, Refused, Show, Worded};
use faraday_pass_field::Refused as Typing;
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

/// "{fingerprint} is not one of {wallet}'s keys": why the sheet asks for a passphrase.
pub(crate) fn not_a_key(
    fp: faraday_bip::keys::Fingerprint,
    wallet: &faraday_kernel::session::WalletView,
) -> Text {
    Text::fill(
        faraday_strings::EN.scan_key_is_not_one,
        &[
            &fp.to_string().to_uppercase(),
            &faraday_present::pick::wallet_name(wallet, &faraday_strings::EN),
        ],
    )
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
                &[
                    &fp.to_string().to_uppercase(),
                    if name.is_empty() {
                        s.wallet_default_name
                    } else {
                        name
                    },
                ],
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
            SweepProblem::UnderWay => Line::Fixed(s.sweep_under_way),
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
    /// A wallet's missing key is in the session: its fingerprint, its place from 0, and how many
    /// more the wallet needs to spend.
    WalletKey(faraday_bip::keys::Fingerprint, usize, usize),
    /// A wallet's key scanner read words that are no seed.
    NotASeed,
}

impl Worded for Said {
    fn names_key(&self) -> Option<faraday_bip::keys::Fingerprint> {
        match self {
            Said::Added(fp) | Said::WalletKey(fp, ..) => Some(*fp),
            Said::NotASeed => None,
        }
    }

    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Said::Added(fp) => Line::Filled(Text::fill(
                show.strings().entry_add_key_added,
                &[&Text::formatted(format_args!("{fp}"))],
            )),
            Said::WalletKey(_, n, short) => {
                Line::Filled(faraday_present::wallet_key_added(*n, *short))
            }
            Said::NotASeed => Line::Fixed(show.strings().scan_key_not_a_seedqr),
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

/// Why the signing refused, in the one wording of a PSBT's refusal.
pub(crate) fn sign_error_text(e: &faraday_psbt::Error) -> Text {
    faraday_present::psbt_error_words(e, &EN)
}
