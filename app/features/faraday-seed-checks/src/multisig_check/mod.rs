//! Check a multisig setup's seed: what the seed the check holds is to a setup's cosigners (`main`'s
//! `multisig_check`). The seed is the one the flow's own store holds for the Seed and Passphrase
//! cards; the setup is public. Reading a setup (the scanner, Files' reader, the wallets loaded)
//! and the rows of the confirmation sheet belong to the owners that hold those; here are the
//! refusals of a setup's text and the answer for a seed against a setup.

mod judge;
mod result;

use faraday_bip::bitcoin::NetworkKind;
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_keys::Keys;
use faraday_strings::EN;
use faraday_text::Text;

pub use judge::{SeedIs, held_in};
pub(crate) use result::{Read, Worked};

/// The cards of Check a multisig setup's seed check: the Seed and Passphrase cards only.
pub const CARDS: usize = 2;

/// What the seed given to Check a seed against it is to the setup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeedAnswer {
    /// The seed is these cosigners' key, by their places, and the warning line where another
    /// cosigner's fingerprint is the seed's with a key that is not.
    Key(Vec<usize>, Option<Text>),
    /// Not a key of the wallet; `true` where the same words with no passphrase make a cosigner.
    Not(bool),
    /// A cosigner's fingerprint is the seed's and its key is not: the warning line.
    Changed(Text),
}

/// Whether a file of Files reads as a wallet of more than one key.
#[must_use]
pub fn is_setup(policy: Option<&WalletPolicy>) -> bool {
    policy.is_some_and(|p| p.keys().len() > 1)
}

/// Costs what `faraday_intake::holds_secret` costs. Whether the setup's text holds a secret
/// (the intake's one reading of text that should hold public keys alone): a setup that does is
/// refused.
#[must_use]
pub fn holds_secret(c: &Compute, text: &str) -> bool {
    faraday_intake::holds_secret(c, text)
}

/// The line a setup's text is refused with before it is read, if it is: a private key in it.
#[must_use]
pub fn refused_text(c: &Compute, text: &str) -> Option<Text> {
    holds_secret(c, text).then(|| Text::of(EN.mscheck_private))
}

/// Where a setup the Setup card scanned came from, as the wallet added from it names it.
#[must_use]
pub fn scanned() -> Text {
    Text::of(EN.mscheck_scanned)
}

/// The line for a setup that is not a wallet of several keys.
#[must_use]
pub fn one_key() -> Text {
    Text::of(EN.mscheck_refused_one_key)
}

/// Costs a read of the text, its checksum, its quorum and a derivation of each key. Reads `text`
/// as a wallet of several keys on `network`, or gives the line why it is refused: a secret, a
/// descriptor checksum that fails, a text that is not a wallet (Files' reader's own line: a key
/// without its origin, a BIP 129 record whose address is not its wallet's), one key alone, a
/// wallet of another network. What is read says whether a checksum was given (and so held) and
/// whether the text is a BIP 129 record, whose first address the reader checked.
pub(crate) fn check_text(c: &Compute, text: &str, network: Network) -> Result<Read, Text> {
    if let Some(line) = refused_text(c, text) {
        return Err(line);
    }
    let trimmed = text.trim();
    let facts = faraday_bip::descriptor::script_type(trimmed)
        .and_then(|_| faraday_bip::descriptor::checksum_facts(c, trimmed));
    if let Some(f) = &facts
        && let Some((given, false)) = &f.given
    {
        return Err(Text::fill(EN.mscheck_checksum_fails, &[given, &f.checksum]));
    }
    let policy = faraday_intake::wallet::read_wallet(c, text).map_err(|e| e.text())?;
    if !is_setup(Some(&policy)) {
        return Err(one_key());
    }
    let main = network == Network::Mainnet;
    if policy
        .keys()
        .iter()
        .any(|k| (k.network_kind() == NetworkKind::Main) != main)
    {
        return Err(Text::of(EN.seed_check_compare_network));
    }
    let given = facts.as_ref().is_some_and(|f| f.given.is_some());
    // The checksum of the descriptor as it came, Core's: a setup file carries none, and its
    // wallet's own is worked out.
    let checksum = facts.map(|f| Text::of(&f.checksum));
    let record =
        faraday_bip::bsms::looks_like_record(text) && !faraday_bip::bsms::is_signer_record(text);
    Ok(Read {
        policy,
        given,
        checksum,
        record,
    })
}

/// Costs what [`held_in`] costs. The answer for the seed `keys` holds against `policy`; `None`
/// where it holds none.
#[must_use]
pub fn seed_given(c: &Compute, keys: &Keys, policy: &WalletPolicy) -> Option<SeedAnswer> {
    let warning = |k: usize| {
        let key = policy.keys().get(k)?;
        let (fp, path) = (key.fingerprint()?, key.path()?);
        let shown = Text::replaced(&Text::formatted(format_args!("{path}")), "'", "h");
        let at = if shown.as_str().is_empty() {
            Text::of("m")
        } else {
            Text::formatted(format_args!("m/{}", shown.as_str()))
        };
        Some(Text::fill(
            EN.mscheck_wrong_key,
            &[&Text::formatted(format_args!("{fp}")), &at],
        ))
    };
    Some(match held_in(c, keys, policy)? {
        SeedIs::Key(ours, finger) => SeedAnswer::Key(ours, finger.and_then(warning)),
        SeedIs::Fingerprint(k) => warning(k).map_or(SeedAnswer::Not(false), SeedAnswer::Changed),
        SeedIs::Without => SeedAnswer::Not(true),
        SeedIs::Neither => SeedAnswer::Not(false),
    })
}

/// The setups Practice's Use a sample hands out on the Setup card (`docs/MODES.md` §6): the sample
/// wallets of several keys, then the first of them with its checksum changed, so the refusal is
/// seen. Public data; costs a checksum.
#[must_use]
pub(crate) fn sample_setups() -> Vec<String> {
    use faraday_samples::SAMPLES;
    use faraday_samples::types::SampleKind;
    let mut list: Vec<String> = SAMPLES
        .wallets
        .iter()
        .filter(|w| !matches!(w.kind, SampleKind::Single))
        .map(|w| String::from(w.text))
        .collect();
    let broken = list.first().and_then(|t| {
        let body = t.split('#').next()?;
        let sum = faraday_bip::descriptor::descriptor_checksum(body)?;
        let mut sum = String::from_utf8(sum.to_vec()).ok()?;
        let last = if sum.ends_with('q') { 'p' } else { 'q' };
        sum.pop();
        sum.push(last);
        Some(format!("{body}#{sum}"))
    });
    list.extend(broken);
    list
}
