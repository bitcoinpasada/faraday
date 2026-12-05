//! Which vault takes a dated check and which notes it writes (`main`'s `copy_takes` and
//! `dated_into`, `backups/mod.rs:1764-1867`): the decisions, with the vault edit left to the
//! vault area.

use faraday_plan::{At, Note, What};
use faraday_text::Text;

use crate::record::{CopyRead, place_line};

/// Whether an open vault with identifier `vault` may take a check made from `copy` (`None`: any
/// vault may). Of a copy of the vault the stick held, only that copy or one this device sealed
/// from it (`descends`); any other vault takes it where its own plan has the place's line.
pub fn copy_takes(
    copy: Option<CopyRead>,
    vault: Option<[u8; 32]>,
    descends: impl Fn(&CopyRead) -> bool,
) -> bool {
    copy.is_none_or(|c| match vault {
        Some(id) if id == c.0 => descends(&c),
        Some(_) => true,
        None => false,
    })
}

/// A plan record of the vault as it keeps it: its places and the names it keeps.
pub struct KeptPlan {
    /// The places of the plan.
    pub places: Vec<faraday_plan::Spot>,
    /// The names the vault keeps.
    pub names: Vec<Text>,
}

/// One check to write: a place, a thing, a date and the line of the plan it was checked under.
pub struct Check {
    /// The place checked.
    pub at: At,
    /// The thing checked.
    pub what: What,
    /// The date of the check.
    pub date: Text,
    /// The place's line in the plan.
    pub line: Text,
}

/// For each check, whether the vault's plan can take it: a place, and a place line the vault's
/// plan has at that number keeping the thing, exactly as the check carries it.
pub fn fits(plans: &[KeptPlan], checks: &[Check]) -> Vec<bool> {
    checks
        .iter()
        .map(|c| {
            let At::Place(p) = c.at else {
                return false;
            };
            plans
                .iter()
                .any(|k| place_line(&k.places, &k.names, p, c.what).as_ref() == Some(&c.line))
        })
        .collect()
}

/// The notes to write: the vault's own, each fitting check replacing the note of its place and
/// thing. `None` where the wallet's plan is not kept in the vault, the vault is not the newest
/// copy seen, or no check fits: nothing is written then.
pub fn notes_after(
    current: bool,
    plans: &[KeptPlan],
    mut notes: Vec<Note>,
    checks: &[Check],
) -> Option<(Vec<Note>, Vec<bool>)> {
    if !current || plans.is_empty() {
        return None;
    }
    let fits = fits(plans, checks);
    if !fits.contains(&true) {
        return None;
    }
    for (c, _) in checks.iter().zip(&fits).filter(|(_, f)| **f) {
        notes.retain(|x| !matches!(x, Note::Checked(a, w, _) if *a == c.at && *w == c.what));
        notes.push(Note::Checked(c.at, c.what, c.date.clone()));
    }
    Some((notes, fits))
}
