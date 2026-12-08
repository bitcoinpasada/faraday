//! What a wallet's plan is for, read from the wallet and the keys the session holds.

use faraday_bip::keys::{Fingerprint, Network, ScriptType};
use faraday_bip::policy::{KeyPath, Template, WalletPolicy};
use faraday_bip::spend::Lock;
use faraday_kernel::View;
use faraday_kernel::session::{WaitingItem, WalletView};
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

/// Whether the session holds the key of that seed for its backup (`WaitingItem::Held`).
fn held_for_backup(view: &View<'_>, fp: Fingerprint) -> bool {
    view.session.waiting().iter().any(|w| {
        matches!(w, WaitingItem::Held(id)
            if view.session.key(*id).is_some_and(|k| k.held && k.fingerprint == fp))
    })
}

/// Whether the wallet's backup can be split between its signers: a sorted multisig with a
/// different seed for each key.
fn splits(policy: &WalletPolicy) -> bool {
    let distinct = seed_fingerprints(policy).len();
    matches!(policy.template(), Template::Multi { sorted: true, .. })
        && distinct == policy.keys().len()
}

/// What the seeds of the wallet must do to spend: the signatures needed, and the ways to spend as
/// masks of seed places (`main`'s `Session::spend_ways`). Where the script states a quorum, that
/// quorum, a Taproot multisig's and a tree's key-path-held leaf included. A MuSig2 wallet needs
/// every seed. A script with several ways to spend lists them, each as the seeds it needs. A
/// wallet whose ways cannot be worked out needs every seed, so the plan never reads it as
/// rebuilding from fewer.
fn spend_ways(policy: &WalletPolicy, fps: &[Fingerprint]) -> (usize, Vec<u64>) {
    let another_key_spends = matches!(policy.key_path(), Some(KeyPath::Other(_)));
    let stated = policy
        .quorum()
        .or_else(|| policy.tapscript_quorum())
        .or_else(|| {
            if another_key_spends {
                policy.leaf_quorum()
            } else {
                None
            }
        });
    if let Some((m, _)) = stated {
        return (m, Vec::new());
    }
    let all = fps.len().max(1);
    if fps.len() <= 1 {
        return (1, Vec::new());
    }
    let keys = policy.keys();
    // Each way as the seeds it needs; a way through a key with no seed of its own, or past 64
    // seeds, cannot be met by seeds.
    let paths: Vec<u64> = policy
        .spend_paths()
        .iter()
        // No seed can supply a hash's preimage, nor a way that needs no key.
        .filter(|p| !p.keys.is_empty() && !p.locks.contains(&Lock::Preimage))
        .filter_map(|p| {
            p.keys.iter().try_fold(0u64, |mask, &k| {
                let fp = keys.get(k)?.fingerprint()?;
                let i = fps.iter().position(|&f| f == fp)?;
                (i < 64).then_some(mask | 1 << i)
            })
        })
        .collect();
    if matches!(policy.template(), Template::MuSig) || paths.is_empty() {
        return (all, Vec::new());
    }
    let fewest = paths
        .iter()
        .map(|p| p.count_ones() as usize)
        .min()
        .unwrap_or(1);
    (fewest, paths)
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
    let path = faraday_text::Text::replaced(&text!("{path}"), "h", "'");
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
                shares: key.is_none() && view.session.keys().all().any(|k| k.fingerprint == fp),
                passphrase: key.is_some_and(|k| k.has_passphrase),
            }
        })
        .collect();
    let (m, paths) = spend_ways(policy, &fps);
    // A silent payments wallet whose key is held for this backup is planned with its description
    // as the text file only: its picture is never made while the key is held.
    let text_files = policy
        .silent()
        .is_some_and(|r| held_for_backup(view, r.fingerprint));
    Shape {
        paths,
        m: m.clamp(1, seeds.len().max(1)),
        keys: policy.keys().len().max(1),
        seeds,
        splits: splits(policy),
        vaults: 0,
        seed_alone_fails: !seed_alone_gives(policy, view.mode.network),
        text_files,
        silent: policy.silent().is_some(),
        said: false,
    }
}
