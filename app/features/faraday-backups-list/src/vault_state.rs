//! Which vault keeps a record's seeds, and where its file stands (`main`'s `vault_state`,
//! `summary_fits` and `summary_has_seed`, here [`has_seed`], `backups/mod.rs:334-374`, `2276-2394`). A seed counts
//! as in a vault only if its 32-byte master id matches; a fingerprint finds a candidate only.
//! Where `main` lets the vault's wallet, or what a newer copy held, stand for a seed that cannot be
//! told, the line here is not known: a seed said to be kept when it is not can lose money.

use faraday_kernel::medium::Words;
use faraday_strings::EN;
use faraday_text::{Text, text};

use crate::facts::{Facts, Summary, VaultFile};
use crate::lines::{Tone, lower_first, on_stick};
use crate::record::{Record, Spot};
use faraday_kernel::vaults::{Currency, KnownKey};

/// Whether locked vault summary `s` is the vault that does a plan's vault: each of `own` (told
/// by [`has_seed`]) is held, each of `others` (seeds only another vault is to hold) is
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

/// Whether a vault holding the seeds `seeds`, open or locked, holds seed `fp` whose master id is
/// `id`: `Some(true)` when an entry of that fingerprint has that id, `Some(false)` when no entry has
/// the fingerprint or every one has another id, `None` when the vault's seeds were not worked out, an
/// entry of the fingerprint has no id or `id` is not known, so nothing is verified.
pub fn has_seed(seeds: Option<&[KnownKey]>, fp: [u8; 4], id: Option<[u8; 32]>) -> Option<bool> {
    let mut unknown = false;
    for k in seeds?.iter().filter(|k| k.fingerprint == fp) {
        match (k.id, id) {
            (Some(a), Some(b)) if a == b => return Some(true),
            (Some(_), Some(_)) => {}
            _ => unknown = true,
        }
    }
    if unknown { None } else { Some(false) }
}

/// Where vault file `file` stands, by its name; `None` where that is not known.
fn file_state(f: &Facts<'_>, file: &VaultFile) -> Option<(Text, Tone)> {
    let (state, tone) = match file.currency.as_ref()? {
        Currency::Current(label) => {
            let time = f
                .receipt
                .filter(|r| {
                    r.label == label.as_str() && r.files.iter().any(|(n, _)| *n == file.name)
                })
                .and_then(|r| r.time);
            (lower_first(&on_stick(label, time, f.tz_min)), Tone::Ok)
        }
        Currency::NeverWritten => (Text::of(Words::of(&EN, f.medium).for_the()), Tone::Warn),
        Currency::Changed => (Text::of(EN.backups_changed_since), Tone::Warn),
        Currency::Unchanged => (Text::of(EN.backups_unchanged), Tone::Ok),
    };
    Some((text!("{} · {}", file.name.as_str(), &*state), tone))
}

/// The vault that holds the seeds place `spot` of record `r` seals, or with none planned there, the
/// wallet, and where its file stands: an open vault told to hold them all, by the file it was opened
/// from, else a locked one, by the very file that was read to hold them. Not known where a seed or a
/// vault cannot be told; "Not saved yet" only where every vault known says it does not.
pub fn vault_state(f: &Facts<'_>, r: &Record, spot: &Spot) -> (Text, Tone) {
    let not_seen = (Text::of(EN.backups_not_seen), Tone::Dim);
    let ids: Option<Vec<([u8; 4], [u8; 32])>> = spot
        .copies
        .iter()
        .map(|fp| Some((*fp, f.seed_id(Some(r), *fp)?)))
        .collect();
    let Some(ids) = ids.filter(|_| !spot.untold) else {
        return not_seen;
    };
    // Whether a vault holds what is sealed there: the seeds, each told by its id; with none
    // planned, the wallet, `wallet` telling whether the vault has it.
    let holds = |seeds: Option<&[KnownKey]>, wallet: Option<bool>| -> Option<bool> {
        if ids.is_empty() {
            return wallet;
        }
        let each: Vec<Option<bool>> = ids
            .iter()
            .map(|(fp, id)| has_seed(seeds, *fp, Some(*id)))
            .collect();
        if each.contains(&Some(false)) {
            Some(false)
        } else if each.contains(&None) {
            None
        } else {
            Some(true)
        }
    };
    let v = f.vaults;
    let (mut unsure, mut locked) = (false, false);
    for o in &v.open {
        let mut wallets = o.wallets.iter();
        let wallet = wallets.any(|(sum, w)| {
            if r.id.is_empty() {
                *sum == r.sum
            } else {
                *w == r.id
            }
        });
        let held = holds(o.seeds.as_deref(), (o.read || wallet).then_some(wallet));
        if held == Some(true)
            && let Some(at) = o.source.and_then(|i| v.files.get(i))
            && let Some(state) = file_state(f, at)
        {
            return state;
        }
        unsure |= held != Some(false);
    }
    for s in &v.summaries {
        let wallet = s.holds_wallet_id(&r.id);
        let read = s.contents_file.is_some();
        let held = holds(s.seeds.as_deref(), (read || wallet).then_some(wallet));
        let mut files = v.files.iter();
        if held == Some(true)
            && let Some(at) = files.find(|x| x.open.is_none() && read && x.sha == s.contents_file)
            && let Some(state) = file_state(f, at)
        {
            return state;
        }
        unsure |= held != Some(false);
        locked |= held != Some(false) && s.file.is_some();
    }
    // A locked file nothing is remembered of, or an older or newer copy than the one that was read.
    locked |= v.files.iter().any(|x| x.open.is_none() && !x.summarised);
    if locked {
        (Text::of(EN.backups_vault_locked), Tone::Dim)
    } else if unsure {
        not_seen
    } else {
        (Text::of(EN.backups_not_saved_yet), Tone::Warn)
    }
}
