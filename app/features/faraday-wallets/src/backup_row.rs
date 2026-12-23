//! The wallet chart's backup row as an open vault's plan keeps it (`docs/BACKUP-FLOW.md` §18.3,
//! `main`'s `glance` `backup_nodes`): each place of the plan's map with what it keeps, the marks
//! and the dates of the checks the plan's notes keep on each thing. Read as the wallet came, as
//! the keys held here changed and as the open vaults changed, never as the chart is drawn; the
//! ages are worked out from the dates as the chart is drawn, so a day passing moves them.
//!
//! The shape the plan is read against is the backup's (`faraday-backup`'s `shape_of`), made
//! here again: one feature does not name another.

use faraday_bip::keys::{Fingerprint, Network, ScriptType};
use faraday_bip::policy::{Template, WalletPolicy};
use faraday_crypto::work::Compute;
use faraday_kernel::View;
use faraday_kernel::session::WaitingItem;
use faraday_plan::kept::{Described, answers_in_order, note_in_order, reads_for};
use faraday_plan::{Answers, Note, Seed, Shape};
use faraday_present::plan_row::mapped;
pub(crate) use faraday_present::plan_row::{Backup, Spot};
use faraday_text::{Text, text};
use faraday_vault::records::{field, kind};

/// The wallet's seeds, one for each distinct fingerprint of its keys, in the order the keys come.
fn seed_fingerprints(policy: &WalletPolicy) -> Vec<Fingerprint> {
    let mut fps: Vec<Fingerprint> = Vec::new();
    for fp in policy.keys().iter().filter_map(|k| k.fingerprint()) {
        if !fps.contains(&fp) {
            fps.push(fp);
        }
    }
    fps
}

/// Whether the session holds a key of seed `fp` the backup can place: one with words (BIP-39's or
/// Electrum's), or whose seed is a codex32, Seed XOR or SLIP-39 set it knows.
fn kept_key<'a>(view: &'a View<'_>, fp: Fingerprint) -> Option<&'a faraday_keys::KeyInfo> {
    view.session.keys().find(fp).filter(|k| {
        k.has_words()
            || k.electrum.is_some()
            || k.codex32.is_some()
            || k.xor.is_some()
            || k.slip39.is_some()
    })
}

/// Whether the session holds the key of seed `fp` for its backup.
fn held_for_backup(view: &View<'_>, fp: Fingerprint) -> bool {
    view.session.waiting().iter().any(|w| {
        matches!(w, WaitingItem::Held(id)
            if view.session.key(*id).is_some_and(|k| k.held && k.fingerprint == fp))
    })
}

/// Whether the wallet's seed alone gives it back: one plain Native SegWit key at account 0.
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
    let path = Text::replaced(&text!("{path}"), "h", "'");
    let standard = match network {
        Network::Mainnet => "84'/0'/0'",
        Network::Testnet | Network::Signet | Network::Regtest => "84'/1'/0'",
    };
    script == ScriptType::NativeSegwit && path.trim_start_matches("m/") == standard
}

/// What wallet `policy`'s plan is for, as the backup reads it: its quorum, its seeds and whether
/// its description splits.
pub(crate) fn shape_of(view: &View<'_>, policy: &WalletPolicy) -> (Shape, Vec<Fingerprint>) {
    let fps = seed_fingerprints(policy);
    let keys = view.session.keys();
    let seeds: Vec<Seed> = fps
        .iter()
        .map(|&fp| {
            let key = kept_key(view, fp);
            // An Electrum key's extension is its passphrase line (`docs/KEY-FORMS.md` §8.4).
            let extension = keys.position(fp).is_some_and(|i| keys.has_extension(i));
            Seed {
                name: Text::from_utf8_lossy(&fp.to_hex()),
                here: key.is_some(),
                shares: key.is_none() && keys.find(fp).is_some(),
                passphrase: key.is_some_and(|k| k.has_passphrase) || extension,
                electrum: key.is_some_and(|k| k.electrum.is_some()),
            }
        })
        .collect();
    let (m, paths) = faraday_kernel::session::spend_ways(policy, &fps);
    let distinct = fps.len();
    let shape = Shape {
        paths,
        m: m.clamp(1, seeds.len().max(1)),
        keys: policy.keys().len().max(1),
        seeds,
        splits: matches!(policy.template(), Template::Multi { sorted: true, .. })
            && distinct == policy.keys().len(),
        vaults: 0,
        seed_alone_fails: !seed_alone_gives(policy, view.mode.network),
        text_files: policy
            .silent()
            .is_some_and(|r| held_for_backup(view, r.fingerprint)),
        silent: policy.silent().is_some(),
        said: false,
    };
    (shape, fps)
}

/// Costs a parse of each plan record of each open vault and a map of the plan read. The backup
/// the first plan record of an open vault that reads for `policy` keeps; `None` where no open
/// vault keeps one, or where none reads against the keys held here.
pub(crate) fn read(view: &View<'_>, c: &Compute, policy: &WalletPolicy) -> Option<Backup> {
    // A silent payments wallet's chart has no backup row (`main`'s chart).
    if policy.silent().is_some() {
        return None;
    }
    let store = view.vaults.open();
    let mut shape = None;
    for vault in store.ids() {
        for (_, r) in store.records(vault).of(kind::PLAN) {
            let Some(d) = r
                .public_text(field::PLAN_WALLET)
                .and_then(|t| Described::read(c, t))
            else {
                continue;
            };
            if !d.is_of(policy) {
                continue;
            }
            let answers = r.public_text(field::PLAN_ANSWERS);
            if !reads_for(&d, answers, policy) {
                continue;
            }
            let (s, fps) = &*shape.get_or_insert_with(|| shape_of(view, policy));
            let Some(a) = answers
                .and_then(|t| answers_in_order(&d, t, policy))
                .and_then(|t| Answers::from_text(s, &t))
            else {
                continue;
            };
            let places = r
                .public_all(field::PLAN_PLACE)
                .map(Text::from_utf8_lossy)
                .collect();
            let notes: Vec<Note> = r
                .public_all(field::PLAN_NOTE)
                .filter_map(|line| {
                    note_in_order(&d, &Text::from_utf8_lossy(line), policy, s.seeds.len())
                })
                .collect();
            return Some(mapped(c, (s.clone(), fps.clone()), &a, places, &notes));
        }
    }
    None
}
