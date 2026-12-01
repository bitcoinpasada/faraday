//! What a wallet's plan is for, read from the wallet and the keys the session holds.

use faraday_bip::keys::{Fingerprint, Network, ScriptType};
use faraday_bip::policy::{Template, WalletPolicy};
use faraday_kernel::View;
use faraday_kernel::session::WalletView;
use faraday_plan::{Seed, Shape};
use faraday_text::{Text, text};

/// The wallet's seeds, one for each distinct fingerprint of its keys, in the order the keys
/// come.
pub(crate) fn seed_fingerprints(policy: &WalletPolicy) -> Vec<Fingerprint> {
    let mut fps: Vec<Fingerprint> = Vec::new();
    for fp in policy.keys().iter().filter_map(|k| k.fingerprint()) {
        if !fps.contains(&fp) {
            fps.push(fp);
        }
    }
    fps
}

/// Whether the session holds a key of that seed that the backup can place: one with words, or
/// whose seed is a codex32, Seed XOR or SLIP-39 set it knows.
pub(crate) fn kept_key<'a>(
    view: &'a View<'_>,
    fp: Fingerprint,
) -> Option<&'a faraday_keys::KeyInfo> {
    view.session.keys().all().find(|k| {
        k.fingerprint == fp
            && (k.has_words() || k.codex32.is_some() || k.xor.is_some() || k.slip39.is_some())
    })
}

/// Whether the wallet's backup can be split between its signers: a sorted multisig with a
/// different seed for each key.
fn splits(policy: &WalletPolicy) -> bool {
    let distinct = seed_fingerprints(policy).len();
    matches!(policy.template(), Template::Multi { sorted: true, .. })
        && distinct == policy.keys().len()
}

/// The signatures the wallet needs, in seeds. A script that states a quorum gives it; a wallet
/// whose ways to spend are not worked out needs every seed, so the plan never reads it as
/// rebuilding from fewer.
fn needed(policy: &WalletPolicy, seeds: usize) -> usize {
    let all = seeds.max(1);
    match policy.template() {
        Template::Single { .. } => 1,
        Template::Multi { threshold, .. } => threshold.clamp(1, all),
        _ => all,
    }
}

/// The wallet's seed alone gives it back when Restore, made from that seed with nothing assumed
/// beyond its defaults, is that wallet: one plain Native SegWit key at account 0, the key's own
/// origin and no more. Another account or script type, a seed used for several keys and a
/// silent payments wallet need the description.
fn seed_alone_gives(policy: &WalletPolicy, network: Network) -> bool {
    if policy.silent().is_some() {
        return false;
    }
    let Template::Single { script } = policy.template() else {
        return false;
    };
    let [key] = policy.keys() else {
        return false;
    };
    let Some(path) = key.path() else {
        return false;
    };
    let path = text!("{path}").replace('h', "'");
    let standard = match network {
        Network::Mainnet => "84'/0'/0'",
        Network::Testnet | Network::Signet | Network::Regtest => "84'/1'/0'",
    };
    script == ScriptType::NativeSegwit && path.trim_start_matches("m/") == standard
}

/// What wallet `w`'s plan is for: its quorum, its seeds and whether its description splits.
pub(crate) fn shape_of(view: &View<'_>, w: &WalletView) -> Shape {
    let policy = &w.policy;
    let fps = seed_fingerprints(policy);
    let seeds: Vec<Seed> = fps
        .iter()
        .map(|&fp| {
            let key = kept_key(view, fp);
            Seed {
                name: Text::from_utf8_lossy(&fp.to_hex()),
                here: key.is_some(),
                shares: false,
                passphrase: key.is_some_and(|k| k.has_passphrase),
            }
        })
        .collect();
    Shape {
        paths: Vec::new(),
        m: needed(policy, seeds.len()),
        keys: policy.keys().len().max(1),
        seeds,
        splits: splits(policy),
        vaults: 0,
        seed_alone_fails: !seed_alone_gives(policy, view.mode.network),
        text_files: false,
        silent: policy.silent().is_some(),
        said: false,
    }
}
