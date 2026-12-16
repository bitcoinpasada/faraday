//! What the check's key makes at a path: the Result card's rows (`main`'s `seed_check::make`).
//! The key is read only through `faraday-keys`' public reads (an extended public key at a path);
//! nothing here sees a secret.

use faraday_bip::bitcoin::bip32::{DerivationPath, Xpub};
use faraday_bip::keys::{Fingerprint, Network, ScriptType};
use faraday_bip::policy::WalletPolicy;
use faraday_bip::slip132;
use faraday_crypto::work::Compute;
use faraday_keys::Keys;
use faraday_strings::EN;
use faraday_text::Text;

use crate::path::{self, PathError};

/// What the key makes at an account: public values only.
#[derive(Clone)]
pub struct Made {
    pub(crate) fingerprint: Fingerprint,
    /// The fingerprint the same words make with no passphrase, when one was given.
    pub(crate) without: Option<Fingerprint>,
    /// `m/...`.
    pub(crate) path: Text,
    /// The script's name.
    pub(crate) script: &'static str,
    /// `[fingerprint/path]`.
    pub(crate) origin: Text,
    /// The extended public key, plain.
    pub(crate) plain: Text,
    /// The key in its SLIP-132 spelling, when it differs from the plain one.
    pub(crate) spelled: Option<Text>,
    /// Receive address 0; none for a multisig cosigner.
    pub(crate) receive: Option<Text>,
    /// Change address 0; none for a multisig cosigner.
    pub(crate) change: Option<Text>,
    pub(crate) xpub: Xpub,
    pub(crate) derivation: DerivationPath,
    pub(crate) kind: ScriptType,
    /// The account is a multisig cosigner's (BIP-48).
    pub(crate) cosigner: bool,
}

/// Why a Result was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The path as typed, with the line that says why.
    Path(PathError),
    /// The key is gone, or the path is longer than any wallet's: the flow starts again.
    Key,
}

/// Where the key is that a Result is made from.
pub enum Seed<'a> {
    /// The key the check of these keys holds.
    Held(&'a Keys),
    /// The session's key at this place.
    Loaded(&'a Keys, usize),
}

fn script_of(path: &DerivationPath, asked: ScriptType) -> (ScriptType, Option<slip132::Script>) {
    let multi = slip132::Script::of_path(&Text::formatted(format_args!("{path}"))).filter(|s| {
        matches!(
            s,
            slip132::Script::NativeMultisig | slip132::Script::NestedMultisig
        )
    });
    let single = path::implied_script(path).unwrap_or(asked);
    (single, multi)
}

/// Costs a key derivation, an extended public key and two address derivations (none for a
/// multisig). What the key `keys` holds in its check makes at `path`, as `asked` when the path
/// implies no script.
pub fn make(
    c: &Compute,
    seed: Seed<'_>,
    path: &str,
    asked: ScriptType,
    network: Network,
) -> Result<Made, Refused> {
    let path = path::read(path).map_err(Refused::Path)?;
    let (script, multi) = script_of(&path, asked);
    let (fingerprint, without, xpub) = match seed {
        Seed::Held(keys) => {
            let facts = keys.check_facts().ok_or(Refused::Key)?;
            let xpub = keys.check_xpub_at(c, &path).ok_or(Refused::Key)?;
            (facts.fingerprint, facts.without, xpub)
        }
        Seed::Loaded(keys, i) => {
            let info = keys.info(i).ok_or(Refused::Key)?;
            let xpub = keys.xpub_at(c, i, &path).ok_or(Refused::Key)?;
            let without = info
                .has_passphrase
                .then(|| keys.fingerprint_with(c, i, ""))
                .flatten();
            (info.fingerprint, without, xpub)
        }
    };
    let plain = Text::formatted(format_args!("{xpub}"));
    let spelled_as = multi.unwrap_or(match script {
        ScriptType::NativeSegwit => slip132::Script::NativeSegwit,
        ScriptType::NestedSegwit => slip132::Script::NestedSegwit,
        ScriptType::Taproot => slip132::Script::Taproot,
        ScriptType::Legacy => slip132::Script::Legacy,
    });
    let spelled = slip132::encode(&plain, spelled_as).filter(|s| **s != *plain);
    let (receive, change) = if multi.is_some() {
        (None, None)
    } else {
        let policy = WalletPolicy::from_xpub(xpub, script).map_err(|_| Refused::Key)?;
        let at = |change| {
            policy
                .address_at(c, network, change, 0)
                .ok()
                .map(|a| Text::formatted(format_args!("{a}")))
        };
        (at(false), at(true))
    };
    let shown = Text::replaced(&Text::formatted(format_args!("{path}")), "'", "h");
    // The master key's own path is empty: `[fp]` and `m`.
    let (origin, shown_path) = if shown.as_str().is_empty() {
        (
            Text::formatted(format_args!("[{fingerprint}]")),
            Text::formatted(format_args!("m")),
        )
    } else {
        (
            Text::formatted(format_args!("[{fingerprint}/{}]", shown.as_str())),
            Text::formatted(format_args!("m/{}", shown.as_str())),
        )
    };
    Ok(Made {
        fingerprint,
        without,
        path: shown_path,
        script: match (multi, script) {
            (Some(slip132::Script::NestedMultisig), _) => EN.seed_check_multisig_nested,
            (Some(_), _) => EN.seed_check_multisig_native,
            (None, ScriptType::NativeSegwit) => EN.explore_native_segwit,
            (None, ScriptType::Taproot) => EN.explore_taproot,
            (None, ScriptType::NestedSegwit) => EN.explore_nested_segwit,
            (None, ScriptType::Legacy) => EN.explore_legacy,
        },
        origin,
        plain,
        spelled,
        receive,
        change,
        xpub,
        derivation: path,
        kind: script,
        cosigner: multi.is_some(),
    })
}
