//! Every wallet the app knows, once each by id, and the two counts of Home's Backups tile
//! (`main`'s `backups_now`, `backup_counts_now`, `backups/mod.rs:1993-2081`, `2425-2480`).

use faraday_strings::EN;
use faraday_text::Text;

use crate::area::Area;
use crate::facts::{Facts, Summary};
use crate::lines::{Line, Tone, no_plan_kept_lines, record_lines};

/// A wallet as the list draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its descriptor checksum.
    pub sum: Text,
    /// Which wallet it is; for one a locked vault's summary names, the id the summary keeps.
    pub id: Text,
    /// The wallet's name.
    pub name: Text,
    /// "2 of 3 · native SegWit".
    pub shape: Text,
    /// The loaded wallet, by index into the session, when it is loaded.
    pub wallet: Option<usize>,
    /// Its map, a line per place; `None` when it has no plan.
    pub lines: Option<Vec<Line>>,
    /// For a wallet seen in a locked vault, the vault's name to unlock.
    pub unlock: Option<Text>,
}

/// A wallet known from the session or from an open vault, its map already worked out from its
/// record or the plan an open vault keeps.
pub struct Known {
    /// The descriptor checksum.
    pub sum: Text,
    /// The wallet's id.
    pub id: Text,
    /// The wallet's name.
    pub name: Text,
    /// The wallet's shape, as the list writes it.
    pub shape: Text,
    /// Loaded: its index in the session; from an open vault: `None`.
    pub wallet: Option<usize>,
    /// The wallet's map, a line per place.
    pub lines: Option<Vec<Line>>,
}

/// The wallets known: `loaded` (the session's wallets), then `from_vaults` (the wallet records of
/// the open vaults), then each wallet a locked vault's summary names, once each by id. A
/// wallet a vault holds with no plan shows "no plan kept".
pub fn entries(
    f: &Facts<'_>,
    area: &Area,
    loaded: Vec<Known>,
    from_vaults: Vec<Known>,
) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let seen = |out: &[Entry], id: &str| out.iter().any(|e| e.id == id);
    for k in loaded.into_iter().chain(from_vaults) {
        if seen(&out, &k.id) {
            continue;
        }
        out.push(Entry {
            sum: k.sum,
            id: k.id,
            name: k.name,
            shape: k.shape,
            wallet: k.wallet,
            lines: k.lines,
            unlock: None,
        });
    }
    for s in &f.vaults.summaries {
        for (k, (name, shape)) in s.wallets.iter().enumerate() {
            let Some(sum) = s.sums.get(k).filter(|c| !c.is_empty()) else {
                continue;
            };
            // Told by id; a summary kept without ids names no wallet.
            let wid = s
                .wallet_ids
                .get(k)
                .filter(|_| s.wallet_ids.len() == s.sums.len());
            let Some(wid) = wid.map(|w| w.as_str()).filter(|w| !w.is_empty()) else {
                continue;
            };
            if seen(&out, wid) {
                continue;
            }
            let lines = match area.record(wid) {
                Some(r) => Some(record_lines(f, area, r, &[], &[])),
                None if s.plans_wallet_id(wid) => Some(plan_in_locked_lines(s)),
                None => Some(no_plan_kept_lines()),
            };
            out.push(Entry {
                sum: sum.clone(),
                id: Text::of(wid),
                name: name.clone(),
                shape: shape.clone(),
                wallet: None,
                lines,
                unlock: Some(s.name.clone()),
            });
        }
    }
    for e in out.iter_mut().filter(|e| e.lines.is_none()) {
        let mut summaries = f.vaults.summaries.iter();
        if let Some(s) = summaries.find(|s| s.plans_wallet_id(&e.id)) {
            e.lines = Some(plan_in_locked_lines(s));
        } else if f.wallet_in_a_vault(&e.id) {
            e.lines = Some(no_plan_kept_lines());
        }
    }
    out
}

/// The line of a wallet whose plan the locked vault of `s` keeps.
fn plan_in_locked_lines(s: &Summary) -> Vec<Line> {
    vec![Line {
        place: Text::of(EN.backups_plan),
        holds: Text::default(),
        tag: None,
        public_too: false,
        state: Text::fill(EN.backups_in_locked, &[&s.name]),
        tone: Tone::Dim,
        at: None,
        paper: false,
    }]
}

/// How many wallets are known and how many of them have no map: Home's two counts. `mapped`
/// tells, for a loaded wallet or one an open vault describes (by id), whether it has a map.
pub fn counts(f: &Facts<'_>, ids: &[Text], mapped: &dyn Fn(&str) -> bool) -> (usize, usize) {
    let mut seen: Vec<Text> = Vec::new();
    let mut without = 0;
    let mut note = |id: &str, has: &dyn Fn() -> bool| {
        if seen.iter().any(|s| s == id) {
            return;
        }
        seen.push(Text::of(id));
        if !has() {
            without += 1;
        }
    };
    for id in ids {
        note(id, &|| mapped(id));
    }
    for s in &f.vaults.summaries {
        summary_wallets(s, &mut |id| note(id, &|| true));
    }
    (seen.len(), without)
}

/// Each wallet id a summary names with a checksum, when its ids line up with its sums: a vault
/// that holds the wallet counts as backed up.
fn summary_wallets(s: &Summary, each: &mut dyn FnMut(&str)) {
    if s.wallet_ids.len() != s.sums.len() {
        return;
    }
    for (sum, id) in s.sums.iter().zip(&s.wallet_ids).take(s.wallets.len()) {
        if !sum.is_empty() && !id.is_empty() {
            each(id);
        }
    }
}
