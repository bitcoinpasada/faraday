//! Which vault keeps a record's seeds, and where its file stands (`main`'s `vault_state`,
//! `summary_fits` and `summary_has_seed`, `backups/mod.rs:334-374`, `2276-2394`). A seed counts
//! as in a vault only if its 32-byte master id matches; a fingerprint finds a candidate only.

use faraday_kernel::medium::Words;
use faraday_strings::EN;
use faraday_text::{Text, text};

use crate::facts::{Facts, Summary};
use crate::lines::{Tone, lower_first, on_stick};
use crate::record::Record;
use faraday_kernel::vaults::Currency;

/// Whether locked vault summary `s` is the vault that does a plan's vault: each of `own` (told
/// by [`summary_has_seed`]) is held, each of `others` (seeds only another vault is to hold) is
/// not, and the wallet's id `id` (hex) is listed when `wallet_too`. A seed that cannot be told is
/// not done.
pub fn summary_fits(
    s: &Summary,
    id: &str,
    wallet_too: bool,
    own: &[Option<bool>],
    others: &[Option<bool>],
) -> bool {
    own.iter().all(|h| *h == Some(true))
        && others.iter().all(|h| *h == Some(false))
        && (!wallet_too || s.holds_wallet_id(id))
}

/// Whether locked vault summary `s` holds seed `fp` whose master id is `id`: `Some(true)` when
/// an entry of that fingerprint has that id, `Some(false)` when no entry has the fingerprint or
/// every one has another id, `None` when its seeds were not worked out, an entry of the fingerprint has no id or `id` is not
/// known, so nothing is verified.
pub fn summary_has_seed(s: &Summary, fp: [u8; 4], id: Option<[u8; 32]>) -> Option<bool> {
    let mut unknown = s.keys_unread;
    for (i, k) in s.keys.iter().enumerate() {
        if *k != fp {
            continue;
        }
        match (s.ids.get(i).copied().flatten(), id) {
            (Some(a), Some(b)) if a == b => return Some(true),
            (Some(_), Some(_)) => {}
            _ => unknown = true,
        }
    }
    if unknown { None } else { Some(false) }
}

/// The vault that holds the seeds `seeds` of record `r`, or with none, its wallet, and where its
/// file stands: an open vault holding them, else a locked one remembered to.
pub fn vault_state(f: &Facts<'_>, r: &Record, seeds: &[[u8; 4]]) -> (Text, Tone) {
    let sum = r.sum.as_str();
    let id = r.id.as_str();
    let v = f.vaults;
    let holds = |o: &crate::facts::OpenVault| {
        if !seeds.is_empty() {
            // Each seed as the session holds it, and a record of that very key.
            return seeds
                .iter()
                .all(|fp| f.keys.iter().any(|(k, _)| k == fp) && o.keys.contains(fp));
        }
        o.wallets
            .iter()
            .any(|(s, w)| if id.is_empty() { s == sum } else { w == id })
    };
    // Whether locked vault summary `s` holds every seed: `Some(true)` told by the ids,
    // `Some(false)` not, `None` when a seed's fingerprint is there and its id cannot be compared.
    let summary_holds = |s: &Summary| -> Option<bool> {
        if seeds.is_empty() {
            return Some(s.holds_wallet_id(id));
        }
        let mut told = true;
        for fp in seeds {
            match summary_has_seed(s, *fp, f.seed_id(Some(r), *fp)) {
                Some(true) => {}
                Some(false) => return Some(false),
                None => told = false,
            }
        }
        if told { Some(true) } else { None }
    };
    // The locked vault file summary `s` is of.
    let locked = |s: &Summary| {
        v.files
            .iter()
            .find(|x| x.open.is_none() && x.sha.is_some_and(|d| s.copies.contains(&d)))
    };
    let open_file = v
        .open
        .iter()
        .position(holds)
        .and_then(|o| v.files.iter().find(|x| x.open == Some(o)));
    let file = open_file.or_else(|| {
        v.summaries
            .iter()
            .filter(|s| summary_holds(s) == Some(true))
            .find_map(&locked)
    });
    // A locked vault whose summary names the seed by fingerprint alone, or a seed no id is kept
    // for: nothing is verified.
    if file.is_none()
        && v.summaries
            .iter()
            .any(|s| summary_holds(s).is_none() && locked(s).is_some())
    {
        return (Text::of(EN.backups_vault_locked), Tone::Dim);
    }
    let Some(file) = file else {
        // A locked vault seen nowhere this power-on may hold it.
        let unknown = v.files.iter().any(|x| x.open.is_none() && !x.summarised);
        return if unknown {
            (Text::of(EN.backups_vault_locked), Tone::Dim)
        } else {
            (Text::of(EN.backups_not_saved_yet), Tone::Warn)
        };
    };
    let (state, tone) = match &file.currency {
        Some(Currency::Current(label)) => {
            let time = f
                .receipt
                .filter(|r| {
                    r.label == label.as_str() && r.files.iter().any(|(n, _)| *n == file.name)
                })
                .and_then(|r| r.time);
            (lower_first(&on_stick(label, time, f.tz_min)), Tone::Ok)
        }
        Some(Currency::NeverWritten) => (
            Text::of(Words::of(&faraday_strings::EN, f.medium).for_the()),
            Tone::Warn,
        ),
        Some(Currency::Changed) => (Text::of(EN.backups_changed_since), Tone::Warn),
        Some(Currency::Unchanged) | None => (Text::of(EN.backups_unchanged), Tone::Ok),
    };
    (text!("{} · {}", file.name.as_str(), &*state), tone)
}
