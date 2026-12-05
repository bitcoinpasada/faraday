//! What this power-on saw of one wallet's backup: the record, its places and its dated checks
//! (`main`'s `backups/mod.rs:25-190`). Public data only: fingerprints, 32-byte master ids, file
//! hashes and names; a place's name is never in the bytes a lock keeps.

use faraday_kernel::Public;
use faraday_plan::{At, Note, Tag, What};
use faraday_text::{Text, text};

/// What this power-on saw of one wallet's backup.
#[derive(Public, Default, PartialEq, Eq)]
pub struct Record {
    /// The wallet's descriptor checksum: what a person reads, and what a locked vault's summary
    /// knows.
    pub sum: Text,
    /// Which wallet this is: the policy id in hex. Empty in a record kept before it was written,
    /// matched by checksum only where one wallet has it.
    pub id: Text,
    /// The wallet's name.
    pub name: Text,
    /// The map as the plan drew it.
    pub spots: Vec<Spot>,
    /// Each seed's copies by hand checked here, by fingerprint: one count per check that matched.
    pub checks: Vec<([u8; 4], u32)>,
    /// The descriptor was shown to the watch-only software as a code.
    pub shown: bool,
    /// The blank templates were marked printed.
    pub printed: bool,
    /// The envelopes were marked closed.
    pub envelopes: bool,
    /// The seeds whose passphrase was typed back and matched, by fingerprint.
    pub passphrases: Vec<[u8; 4]>,
    /// The plan's answers as the plan writes them; empty in a record kept before it was written.
    pub answers: Text,
    /// Each seed's 32-byte master id by fingerprint: what a locked vault's summary is compared
    /// with, where the fingerprint only finds a candidate.
    pub ids: Vec<([u8; 4], [u8; 32])>,
    /// Each seed's Krux code made in this wallet's backup, by fingerprint.
    pub kefs: Vec<([u8; 4], KefMark)>,
    /// Copies checked this power-on, dated, held until an unlock of a vault that keeps the same
    /// plan writes them into its notes. RAM only: never kept across a lock.
    pub dated: Vec<Dated>,
}

/// The copy of a vault a stick check was made from: the vault's identifier and the digest of the
/// copy the stick held.
pub type CopyRead = ([u8; 32], [u8; 32]);

/// A copy checked, as a record holds it until the vault keeps it.
#[derive(Public, PartialEq, Eq)]
pub struct Dated {
    /// The place, by number from zero.
    pub place: usize,
    /// The thing checked.
    pub what: What,
    /// `YYYY-MM-DD`, empty when the clock was not checked.
    pub date: Text,
    /// The vault's plan notes hold this date.
    pub written: bool,
    /// The place's own line in the plan the check was made under (`place_line`): only a vault
    /// whose plan has, at this number, a place with the same line that keeps the thing takes the
    /// date. Holds the place's name: RAM only.
    pub line: Text,
    /// The copy a stick check read, where there is one.
    pub copy: Option<CopyRead>,
}

/// A Krux code made in a wallet's backup, as its record keeps it.
#[derive(Public, PartialEq, Eq)]
pub struct KefMark {
    /// The picture's file name, where one was made.
    pub png: Option<Text>,
    /// The code's file name.
    pub file: Text,
    /// Whether the code was checked.
    pub checked: bool,
    /// The SHA-256 of the `.kef` file's bytes: a file of that name with other bytes is not this
    /// code.
    pub sha: [u8; 32],
    /// Whether the code was marked low.
    pub low: bool,
    /// Whether the code was marked as labelled.
    pub label: bool,
    /// Whether the code was scanned back.
    pub scanned: bool,
    /// The code's side in modules, 0 where the picture does not fit one code.
    pub side: u16,
    /// Whether the code was marked as copied on paper.
    pub paper: bool,
}

/// One place of the map.
#[derive(Public, PartialEq, Eq)]
pub struct Spot {
    /// The place on the map.
    pub at: At,
    /// What it holds, as the map names it.
    pub holds: Vec<Text>,
    /// The most exposed of its things.
    pub tag: Tag,
    /// The seeds whose copy by hand it keeps, by fingerprint; for a vault, the seeds sealed in it.
    pub copies: Vec<[u8; 4]>,
    /// The public files it holds, by name.
    pub files: Vec<Text>,
    /// The start of the names of the seed files it holds.
    pub secret: Vec<Text>,
}

/// Place `p`'s own line in a plan, as a dated check carries it (`main`'s `place_line`): the name
/// it was given and the place's spot line, with no mark of what is loaded now. `None` where the
/// plan has no place `p` that keeps `what`.
pub fn place_line(
    places: &[faraday_plan::Spot],
    names: &[Text],
    p: usize,
    what: What,
) -> Option<Text> {
    let spot = places.iter().find(|s| s.at == At::Place(p))?;
    if !spot.holds.iter().any(|(w, _)| *w == what) {
        return None;
    }
    let mut line = text!(
        "{}\n{}",
        names.get(p).map_or("", |n| n.trim()),
        &*faraday_plan::text::at_code(spot.at)
    );
    for (w, _) in &spot.holds {
        line.push(' ');
        line.push_str(&faraday_plan::text::what_code(*w));
    }
    Some(line)
}

/// The most exposed of two tags: Secret over Sealed over Public.
pub fn worse(a: Tag, b: Tag) -> Tag {
    let rank = |t: Tag| match t {
        Tag::Public | Tag::PublicText => 0,
        Tag::Sealed => 1,
        Tag::Secret => 2,
    };
    if rank(b) > rank(a) { b } else { a }
}

impl Record {
    /// The master id the record keeps for seed `fp`.
    pub(crate) fn id_of(&self, fp: [u8; 4]) -> Option<[u8; 32]> {
        self.ids.iter().find(|(f, _)| *f == fp).map(|(_, id)| *id)
    }

    /// How many copies of seed `fp` were checked here.
    pub(crate) fn checked(&self, fp: [u8; 4]) -> u32 {
        self.checks
            .iter()
            .find(|(f, _)| *f == fp)
            .map_or(0, |(_, n)| *n)
    }

    /// Whether the vault's notes or the checks held this power-on date anything at place `p`.
    pub(crate) fn dated_at(&self, notes: &[Note], p: usize) -> bool {
        self.dated.iter().any(|d| d.place == p)
            || notes
                .iter()
                .any(|n| matches!(n, Note::Checked(At::Place(q) | At::Stick(q, _), ..) if *q == p))
    }

    /// Each of the `things` at place `p` as the chart reads it: the date kept for it (empty: no
    /// date) from the vault's notes and the checks held this power-on, `None` for one never
    /// checked. The earliest date of a thing stands; an empty one stands over a date.
    pub(crate) fn place_checks(
        &self,
        notes: &[Note],
        p: usize,
        things: usize,
    ) -> Vec<Option<Text>> {
        let kept = notes.iter().filter_map(|n| match n {
            Note::Checked(At::Place(q) | At::Stick(q, _), w, d) if *q == p => {
                Some((*w, d.as_str()))
            }
            _ => None,
        });
        let held = self
            .dated
            .iter()
            .filter(|d| d.place == p)
            .map(|d| (d.what, d.date.as_str()));
        let mut dates: Vec<(What, Text)> = Vec::new();
        for (w, d) in kept.chain(held) {
            match dates.iter_mut().find(|(x, _)| *x == w) {
                Some((_, old)) if old.is_empty() || (!d.is_empty() && d < old.as_str()) => {
                    *old = Text::of(d);
                }
                Some(_) => {}
                None => dates.push((w, Text::of(d))),
            }
        }
        let n = dates.len();
        let mut out: Vec<Option<Text>> = dates.into_iter().map(|(_, d)| Some(d)).collect();
        out.resize(things.max(n), None);
        out
    }

    /// Whether every copy by hand place `i` keeps was checked here: the first check of a seed
    /// counts for the first place that keeps it, the second for the second.
    pub(crate) fn place_checked(&self, i: usize) -> bool {
        let Some(spot) = self.spots.get(i) else {
            return false;
        };
        spot.copies.iter().all(|fp| {
            let nth = self.spots[..i]
                .iter()
                .filter(|s| matches!(s.at, At::Place(_)) && s.copies.contains(fp))
                .count();
            u64::from(self.checked(*fp)) > nth as u64
        })
    }
}
