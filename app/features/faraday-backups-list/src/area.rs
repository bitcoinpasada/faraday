//! What this power-on saw of each wallet's backup, one record per wallet id (`main`'s
//! `BackupsArea`, `backups/mod.rs:541-860`). The records are carried across a lock; the older
//! marks and the undated holds are RAM only and go at a lock.

use faraday_kernel::Public;
use faraday_plan::{At, What};
use faraday_text::Text;

use crate::record::{CopyRead, Dated, KefMark, Record, Spot};

/// A stick check held for the clock: the wallet's id, the place, the thing, the place's line and
/// the copy the stick held. Only that copy, or one this device sealed from it, takes the date.
pub type Held = (Text, usize, What, Text, CopyRead);

/// Holds no secret (fingerprints, master ids, file hashes, names), so it is `Public`; a lock
/// rebuilds it from the kept lines alone ([`Area::after_lock`]).
#[derive(Default, Public)]
pub struct Area {
    at: usize,
    /// Whether the wallet's detail stands in the menu pane in place of the list.
    open: bool,
    records: Vec<Record>,
    /// Vault sticks read from an older copy of their vault this power-on: the wallet's id, the
    /// place, the stick. RAM only.
    older: Vec<(Text, usize, What)>,
    /// Stick checks made with the clock not checked, of wallets with no record this power-on:
    /// dated at Set the time. RAM only.
    undated: Vec<Held>,
}

/// What a plan gives its wallet's record when the checklist is made.
pub struct Synced {
    /// The descriptor checksum.
    pub sum: Text,
    /// The wallet's id.
    pub id: Text,
    /// Exactly one loaded wallet has this checksum (an id-less record is taken over by it).
    pub adopt: bool,
    /// The wallet's name.
    pub name: Text,
    /// The places of its map.
    pub spots: Vec<Spot>,
    /// Each seed's fingerprint with its master id.
    pub ids: Vec<([u8; 4], [u8; 32])>,
    /// Whether the descriptor was shown.
    pub shown: bool,
    /// The answers the plan was made with.
    pub answers: Text,
}

/// What a wallet's backup was marked with that nothing else holds.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Marks {
    /// Whether the backup was printed.
    pub printed: bool,
    /// Whether the copies are in envelopes.
    pub envelopes: bool,
    /// Whether the descriptor was shown.
    pub shown: bool,
    /// The fingerprints of the passphrases checked.
    pub passphrases: Vec<[u8; 4]>,
}

impl Area {
    /// The place of the open wallet in the list.
    pub fn at(&self) -> usize {
        self.at
    }

    /// Sets the place of the open wallet in the list.
    pub fn set_at(&mut self, at: usize) {
        self.at = at;
    }

    /// Whether the wallet's detail stands in the menu pane in place of the list.
    pub fn open(&self) -> bool {
        self.open
    }

    /// Opens the wallet's detail in the menu pane, or returns to the list.
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }

    /// The records kept.
    pub fn records(&self) -> &[Record] {
        &self.records
    }

    /// The record of the wallet with id `id` (hex).
    pub fn record(&self, id: &str) -> Option<&Record> {
        self.records.iter().find(|r| r.id == id)
    }

    /// Takes in the records the previous process kept.
    pub fn set_records(&mut self, records: Vec<Record>) {
        self.records = records;
    }

    /// The one record with the descriptor checksum `sum`: none where two have it.
    pub fn record_of_sum(&self, sum: &str) -> Option<&Record> {
        let mut found = self.records.iter().filter(|r| r.sum == sum);
        let first = found.next()?;
        found.next().is_none().then_some(first)
    }

    fn record_mut(&mut self, id: &str) -> Option<&mut Record> {
        self.records.iter_mut().find(|r| r.id == id)
    }

    /// Makes or brings up to date the record of a wallet from its plan. What was checked is kept;
    /// an id the session no longer holds the key of is kept.
    pub fn sync(&mut self, rec: Synced) {
        let Synced {
            sum,
            id,
            adopt,
            name,
            spots,
            ids,
            shown,
            answers,
        } = rec;
        // A record kept before ids were written is the wallet's where it is the only one of its
        // checksum, and exactly one loaded wallet has it.
        if adopt
            && self.record(&id).is_none()
            && self.records.iter().filter(|r| r.sum == sum).count() == 1
            && let Some(r) = self.records.iter_mut().find(|r| r.sum == sum)
            && r.id.is_empty()
        {
            r.id = id.clone();
        }
        match self.record_mut(&id) {
            Some(r) => {
                for (fp, id) in ids {
                    match r.ids.iter_mut().find(|(f, _)| *f == fp) {
                        Some(e) => e.1 = id,
                        None => r.ids.push((fp, id)),
                    }
                }
                r.spots = spots;
                r.name = name;
                r.shown |= shown;
                r.answers = answers;
            }
            None => self.records.push(Record {
                sum,
                id,
                name,
                spots,
                shown,
                answers,
                ids,
                ..Record::default()
            }),
        }
    }

    /// Seed `fp`'s Krux code in the record of wallet `id`: kept, or (`None`) not made.
    pub fn kef_set(&mut self, id: &str, fp: [u8; 4], mark: Option<KefMark>) {
        let Some(r) = self.record_mut(id) else {
            return;
        };
        r.kefs.retain(|(f, _)| *f != fp);
        if let Some(m) = mark {
            r.kefs.push((fp, m));
        }
    }

    /// The Krux code mark of the wallet with this id and seed fingerprint.
    pub fn kef_of(&self, id: &str, fp: [u8; 4]) -> Option<&KefMark> {
        self.record(id)?
            .kefs
            .iter()
            .find(|(f, _)| *f == fp)
            .map(|(_, m)| m)
    }

    /// Whether a record is kept for the wallet with this id.
    pub fn has(&self, id: &str) -> bool {
        self.records.iter().any(|r| r.id == id)
    }

    /// One more copy by hand of seed `fp` is checked: one count per copy on paper the plan keeps
    /// of the seed, and checks past them count no further copy.
    pub fn copy_checked(&mut self, id: &str, fp: [u8; 4]) {
        if let Some(r) = self.record_mut(id) {
            let copies = r
                .spots
                .iter()
                .filter(|s| matches!(s.at, At::Place(_)) && s.copies.contains(&fp))
                .count()
                .max(1);
            let copies = u32::try_from(copies).unwrap_or(u32::MAX);
            match r.checks.iter_mut().find(|(f, _)| *f == fp) {
                Some((_, n)) => *n = (*n + 1).min(copies),
                None => r.checks.push((fp, 1)),
            }
        }
    }

    /// The vault stick `what` at place `p` of wallet `id`'s plan was read from an older copy of
    /// its vault.
    pub fn older_mark(&mut self, id: &str, p: usize, what: What) {
        if !self.is_older(id, p, what) {
            self.older.push((Text::of(id), p, what));
        }
    }

    /// The stick was read from a copy that is not older.
    pub fn older_clear(&mut self, id: &str, p: usize, what: What) {
        self.older
            .retain(|(s, q, w)| !(s == id && *q == p && *w == what));
    }

    /// Whether a vault stick at place `p` was read from an older copy of its vault: a vault stick
    /// only.
    pub fn is_older_at(&self, id: &str, p: usize) -> bool {
        self.older
            .iter()
            .any(|(s, q, w)| s == id && *q == p && matches!(w, What::VaultStick(_)))
    }

    /// Whether the record's date for the thing at the place is older than the plan's.
    pub fn is_older(&self, id: &str, p: usize, what: What) -> bool {
        self.older
            .iter()
            .any(|(s, q, w)| s == id && *q == p && *w == what)
    }

    /// A copy checked and dated, held in the record: one entry per place and thing, the latest.
    pub fn dated_add(&mut self, id: &str, d: Dated) {
        if let Some(r) = self.record_mut(id) {
            r.dated
                .retain(|x| !(x.place == d.place && x.what == d.what));
            r.dated.push(d);
        }
    }

    /// The dated checks at these places and things are in a vault's notes.
    pub fn dated_written(&mut self, id: &str, done: &[(usize, What)]) {
        if let Some(r) = self.record_mut(id) {
            for d in &mut r.dated {
                if done.contains(&(d.place, d.what)) {
                    d.written = true;
                }
            }
        }
    }

    /// The dated checks not yet in a vault: what `dated_write` offers, none that are written.
    pub fn dated_pending(&self, id: &str) -> Vec<&Dated> {
        self.record(id).map_or_else(Vec::new, |r| {
            r.dated.iter().filter(|d| !d.written).collect()
        })
    }

    /// A stick check with no date, of a wallet with no record, made from `copy`: held until the
    /// clock is set.
    pub fn undated_hold(&mut self, id: &str, p: usize, what: What, line: &str, copy: CopyRead) {
        let held = (Text::of(id), p, what, Text::of(line), copy);
        if !self.undated.contains(&held) {
            self.undated.push(held);
        }
    }

    /// Takes the checks that wait for a date.
    pub fn undated_take(&mut self) -> Vec<Held> {
        std::mem::take(&mut self.undated)
    }

    /// How many checks wait for a date.
    pub fn undated_len(&self) -> usize {
        self.undated.len()
    }

    /// The dated checks with no date take `today`, to be written again; the ids of the records
    /// that had one.
    pub fn date_undated(&mut self, today: &str) -> Vec<Text> {
        let mut ids = Vec::new();
        for r in &mut self.records {
            let mut any = false;
            for d in r.dated.iter_mut().filter(|d| d.date.is_empty()) {
                d.date = Text::of(today);
                d.written = false;
                any = true;
            }
            if any {
                ids.push(r.id.clone());
            }
        }
        ids
    }

    /// Marks the wallet's descriptor as shown.
    pub fn shown(&mut self, id: &str) {
        if let Some(r) = self.record_mut(id) {
            r.shown = true;
        }
    }

    /// Marks the wallet's backup as printed or put in envelopes.
    pub fn marked(&mut self, id: &str, printed: bool, envelopes: bool) {
        if let Some(r) = self.record_mut(id) {
            r.printed |= printed;
            r.envelopes |= envelopes;
        }
    }

    /// Marks the passphrase with this fingerprint as checked.
    pub fn passphrase_checked(&mut self, id: &str, fp: [u8; 4]) {
        if let Some(r) = self.record_mut(id)
            && !r.passphrases.contains(&fp)
        {
            r.passphrases.push(fp);
        }
    }

    /// The marks of the wallet with this id.
    pub fn marks(&self, id: &str) -> Marks {
        self.record(id).map_or_else(Marks::default, |r| Marks {
            printed: r.printed,
            envelopes: r.envelopes,
            shown: r.shown,
            passphrases: r.passphrases.clone(),
        })
    }

    /// The seeds of wallet `id` whose copy was checked this power-on.
    pub fn checked(&self, id: &str) -> Vec<[u8; 4]> {
        self.record(id)
            .map(|r| {
                r.checks
                    .iter()
                    .filter(|(_, n)| *n > 0)
                    .map(|(f, _)| *f)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// What a lock carries on: the records as they are kept, and nothing of the RAM-only parts.
    pub fn after_lock(&self) -> Area {
        let records = crate::kept::decode(&crate::kept::encode(&self.records));
        Area {
            at: 0,
            open: false,
            records,
            older: Vec::new(),
            undated: Vec::new(),
        }
    }
}
