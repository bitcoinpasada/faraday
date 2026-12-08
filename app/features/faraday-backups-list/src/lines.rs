//! A wallet's backup map as the list words it: each place with what this device saw of it, and
//! the wallet card's one backup line (`main`'s `record_lines`, `files_state`, `secret_out`,
//! `backup_line_from` and `on_stick`, `backups/mod.rs:2137-2274`, `2495-2559`).

use faraday_plan::{At, Note, Tag};
use faraday_port::values::Medium;
use faraday_strings::EN;
use faraday_text::{Text, text};

use crate::area::Area;
use crate::facts::{Age, Facts};
use crate::record::Record;

/// How a place's state reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// The place is as it should be.
    Ok,
    /// The place needs attention.
    Warn,
    /// The place has failed.
    Err,
    /// The place has nothing to say.
    Dim,
}

/// One place of a wallet's map on the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Where: "Place 1", "Vault", "Stick of files".
    pub place: Text,
    /// What the place holds.
    pub holds: Text,
    /// The most exposed of its things.
    pub tag: Option<Tag>,
    /// The place also holds a public file, so the tag is not the whole of what it holds: the
    /// row names public beside it rather than call the file by the place's tag.
    pub public_too: bool,
    /// What this device saw of it.
    pub state: Text,
    /// How the state reads.
    pub tone: Tone,
    /// The place in the map, where it can be opened.
    pub at: Option<At>,
    /// A place that keeps a copy by hand of a seed.
    pub paper: bool,
}

/// The noun starting a label: "Stick", "Card or stick".
fn cap(m: Medium) -> &'static str {
    match m {
        Medium::Stick | Medium::Desktop => EN.medium_stick,
        Medium::SdCard => EN.medium_card_or_stick,
    }
}

/// The half of Files that holds what waits to be written: "For the stick".
pub(crate) fn for_box(m: Medium) -> &'static str {
    match m {
        Medium::Stick | Medium::Desktop => EN.medium_for_the_stick,
        Medium::SdCard => EN.medium_for_the_card_or_stick,
    }
}

/// Mid-sentence, where a file waits to go: "for the stick".
pub(crate) fn for_the(m: Medium) -> &'static str {
    match m {
        Medium::Stick | Medium::Desktop => EN.medium_for_the_stick_inline,
        Medium::SdCard => EN.medium_for_the_card_or_stick_inline,
    }
}

/// The wording of `s` with its first letter lower-case.
pub(crate) fn lower_first(s: &str) -> Text {
    Text::first_lowercase(s)
}

/// "On STICK, 14:02", or without the time when the clock is not known.
pub(crate) fn on_stick(label: &str, time: Option<u64>, tz_min: i16) -> Text {
    match time {
        Some(t) => {
            let local = i64::try_from(t)
                .unwrap_or(i64::MAX)
                .saturating_add(i64::from(tz_min) * 60)
                .rem_euclid(86_400);
            let clock = text!("{:02}:{:02}", local / 3600, local % 3600 / 60);
            Text::fill(EN.backups_on_stick_timed, &[label, clock.as_str()])
        }
        None => Text::fill(EN.backups_on_stick, &[label]),
    }
}

/// Whether a seed file starting with one of `prefixes` is For the stick or was written.
fn secret_out(f: &Facts<'_>, prefixes: &[Text]) -> bool {
    let named = |n: &str| prefixes.iter().any(|p| n.starts_with(p.as_str()));
    f.outbox.iter().any(|i| i.secret && named(&i.name))
        || f.receipt
            .is_some_and(|r| r.files.iter().any(|(n, verified)| *verified && named(n)))
}

/// Where public files stand: on the stick the last visit wrote them to, For the stick, or not
/// made.
fn files_state(f: &Facts<'_>, names: &[Text]) -> (Text, Tone) {
    let written = |n: &Text| {
        f.receipt
            .is_some_and(|r| r.files.iter().any(|(w, _)| w == n))
    };
    if let Some(r) = f.receipt
        && names.iter().all(written)
    {
        return (on_stick(&r.label, r.time, f.tz_min), Tone::Ok);
    }
    if names
        .iter()
        .all(|n| written(n) || f.outbox.iter().any(|i| i.name == n.as_str()))
    {
        return (Text::of(for_box(f.medium)), Tone::Warn);
    }
    (Text::of(EN.backups_not_made), Tone::Warn)
}

/// The state of a place that keeps copies by hand and is dated: what the age says.
fn dated_state(age: Option<Age>, any_date: bool, checked_here: bool) -> (Text, Tone) {
    match age {
        // Something there was dated.
        Some(a) if any_date => {
            if a.never {
                (Text::of(EN.backups_not_checked), Tone::Warn)
            } else if let Some(d) = &a.oldest {
                let when = a.text.as_deref().unwrap_or(d);
                if a.due {
                    (Text::fill(EN.backups_checked_due, &[when]), Tone::Warn)
                } else {
                    (Text::fill(EN.backups_checked_n, &[when]), Tone::Ok)
                }
            } else if a.due {
                (Text::of(EN.glance_to_check), Tone::Warn)
            } else {
                (Text::of(EN.backups_checked), Tone::Ok)
            }
        }
        _ if checked_here => (Text::of(EN.backups_checked), Tone::Ok),
        _ => (Text::of(EN.backups_not_checked), Tone::Warn),
    }
}

/// A record's lines, each place named and given what was seen of it.
pub fn record_lines(
    f: &Facts<'_>,
    area: &Area,
    r: &Record,
    names: &[Text],
    notes: &[Note],
) -> Vec<Line> {
    // One vault is "Vault"; several are numbered.
    let vaults = r
        .spots
        .iter()
        .filter(|s| matches!(s.at, At::Vault(_)))
        .count();
    r.spots
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let place = match s.at {
                At::Place(p) | At::Stick(p, _) => names
                    .get(p)
                    .map(|n| n.trim())
                    .filter(|n| !n.is_empty())
                    .map_or_else(
                        || Text::fill(EN.backups_place, &[Text::num(p as u64 + 1).as_str()]),
                        Text::of,
                    ),
                At::Vault(_) if vaults == 1 => Text::of(EN.backups_vault),
                At::Vault(v) => Text::fill(EN.backups_vault_n, &[Text::num(v as u64 + 1).as_str()]),
                At::Files => Text::fill(EN.backups_of_files, &[cap(f.medium)]),
                At::Software => Text::of(EN.backups_watch_only),
                At::Away => Text::of(EN.backups_own_devices),
            };
            let (state, tone) = match s.at {
                // A stick there read from an older copy, dated or not, with or without a paper
                // copy there.
                At::Place(p) if area.is_older_at(&r.id, p) => {
                    (Text::of(EN.glance_older_copy), Tone::Warn)
                }
                // Nothing dated there: what was checked this power-on.
                At::Place(p) if !s.copies.is_empty() && !r.dated_at(notes, p) => {
                    dated_state(None, false, r.place_checked(i))
                }
                At::Place(p) if !s.copies.is_empty() => {
                    let checks = r.place_checks(notes, p, s.holds.len());
                    let age = (f.age)(&checks);
                    dated_state(age, checks.iter().any(Option::is_some), r.place_checked(i))
                }
                At::Vault(_) => crate::vault_state::vault_state(f, r, &s.copies),
                At::Away => (Text::of(EN.backups_not_here), Tone::Dim),
                _ if !s.secret.is_empty() && secret_out(f, &s.secret) => (
                    Text::fill(EN.backups_unprotected, &[for_box(f.medium)]),
                    Tone::Err,
                ),
                _ if !s.files.is_empty() => files_state(f, &s.files),
                At::Software if r.shown => (Text::of(EN.backups_shown), Tone::Ok),
                At::Software => (Text::of(EN.backups_not_shown), Tone::Warn),
                At::Place(_) | At::Stick(..) | At::Files => {
                    (Text::of(EN.backups_not_seen), Tone::Dim)
                }
            };
            Line {
                place,
                holds: if s.holds.is_empty() {
                    Text::of(EN.backups_nothing)
                } else {
                    Text::joined(&s.holds, ", ")
                },
                tag: Some(s.tag),
                public_too: !s.files.is_empty() && !matches!(s.tag, Tag::Public | Tag::PublicText),
                state,
                tone,
                at: Some(s.at),
                paper: matches!(s.at, At::Place(_)) && !s.copies.is_empty(),
            }
        })
        .collect()
}

/// The line of a wallet a vault holds when none keeps its plan.
pub fn no_plan_kept_lines() -> Vec<Line> {
    vec![Line {
        place: Text::of(EN.backups_plan),
        holds: Text::default(),
        tag: None,
        public_too: false,
        state: Text::of(EN.backups_plan_not_kept),
        tone: Tone::Dim,
        at: None,
        paper: false,
    }]
}

/// The wallet card's backup line: "Backup: paper ×2 checked · vault.kdbx · for the stick", or
/// "Not backed up", from the wallet's map. `in_a_vault`: a vault holds the wallet.
pub fn backup_line_from(in_a_vault: bool, map: Option<&[Line]>) -> Text {
    let Some(lines) = map else {
        // A vault holds the wallet and none keeps its plan.
        return Text::of(if in_a_vault {
            EN.backups_no_plan_kept
        } else {
            EN.backups_not_backed
        });
    };
    let mut parts: Vec<Text> = Vec::new();
    let paper: Vec<&Line> = lines.iter().filter(|l| l.paper).collect();
    if !paper.is_empty() {
        let n = paper.len();
        let k = paper.iter().filter(|l| l.tone == Tone::Ok).count();
        let (nt, kt) = (Text::num(n as u64), Text::num(k as u64));
        parts.push(if k == n {
            Text::fill(EN.backups_paper_checked, &[nt.as_str()])
        } else {
            Text::fill(EN.backups_paper_of_checked, &[kt.as_str(), nt.as_str()])
        });
    }
    for l in lines {
        match l.at {
            Some(At::Vault(_)) => parts.push(l.state.clone()),
            Some(At::Files) => parts.push(Text::fill(EN.backups_files, &[&lower_first(&l.state)])),
            Some(At::Place(_) | At::Stick(..) | At::Software | At::Away) | None => {}
        }
    }
    if parts.is_empty() {
        parts.push(Text::of(EN.backups_planned));
    }
    Text::fill(EN.backups_backup, &[&Text::joined(&parts, " · ")])
}
