//! The wallet's chart (`main`'s `chart_edit.rs`): the notes the plan's record keeps on a wallet's
//! backup, as changes to a list of notes, and the passphrase the person types to be checked.
//!
//! The rules are functions over `Vec<Note>` and the things of the map (`(At, What)`): a mark or a
//! check replaces only the note on the same thing, a part or share of a set is never marked
//! Checked (F276), a date is kept only with the clock checked, and only an old Seed XOR part or
//! SLIP-39 share can be destroyed. Writing the notes into a vault's plan record is the vault's
//! (`plan_store`), not built here.

use faraday_bip::keys::Fingerprint;
use faraday_crypto::date;
use faraday_crypto::work::Compute;
use faraday_kernel::{Clock, WalletId};
use faraday_keys::Keys;
use faraday_pass_field as pass;
use faraday_plan::{Answers, At, KeyForm, Mark, Note, What};
use faraday_text::Text;
use faraday_text::secret::SecretText;

/// The most characters a holder's or a vault's name takes as it is typed (`main`'s
/// `type_name_char`).
pub(crate) const CHART_NAME_MAX: usize = 48;

/// A thing of the plan's map: where it is kept and what it is.
pub(crate) type Thing = (At, What);

/// What a chart's sheet asks the person to type or compare.
#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    /// The name of whoever holds the key with this master fingerprint.
    Holder([u8; 4]),
    /// The name of the plan's vault `v`.
    VaultName(usize),
    /// A passphrase to compare with the key with this master fingerprint; a match marks `things`
    /// (the passphrase's line of the chart) checked.
    Passphrase { key: [u8; 4], things: Vec<Thing> },
}

/// What a typed passphrase found.
#[derive(Debug, PartialEq)]
pub enum Found {
    /// The passphrase makes the fingerprint: its things are checked on this date.
    Matched { things: Vec<Thing>, date: Text },
    /// It does not, or the key is not loaded.
    Different,
}

/// A chart's field open on a wallet.
pub(crate) struct Chart {
    pub(crate) wallet: WalletId,
    pub(crate) field: Field,
    /// The name typed, for a holder or a vault.
    pub(crate) name: String,
    /// The passphrase typed: the one field a passphrase is typed in.
    pub(crate) pass: pass::State,
    /// What the last check of a passphrase found.
    pub(crate) found: Option<Found>,
}

impl Chart {
    pub(crate) fn open(wallet: WalletId, field: Field) -> Chart {
        Chart {
            wallet,
            field,
            name: String::new(),
            pass: pass::State::new(pass::Kind::Bip39),
            found: None,
        }
    }

    /// A character typed into a name.
    pub(crate) fn type_name(&mut self, c: char) {
        if !c.is_control() && self.name.chars().count() < CHART_NAME_MAX {
            self.name.push(c);
        }
    }
}

/// Today's local date, `YYYY-MM-DD`; empty unless the clock is checked: a date kept is a checked
/// one (`main`'s `today`).
pub(crate) fn today(clock: &Clock) -> Text {
    let Some(secs) = clock.checked() else {
        return Text::new();
    };
    let (y, m, d) = date::civil_from_days(i64::try_from(secs / 86_400).unwrap_or(0));
    Text::of(&format!("{y:04}-{m:02}-{d:02}"))
}

/// Every one of `things` marked `mark`, the mark on the same thing replaced.
pub(crate) fn marked(notes: &mut Vec<Note>, things: &[Thing], mark: Mark) {
    for &(at, what) in things {
        notes.retain(|n| !matches!(n, Note::Marked(a, w, _) if *a == at && *w == what));
        notes.push(Note::Marked(at, what, mark));
    }
}

/// Whether a thing is a part or share of a set (Seed XOR, SLIP-39), written or kept: its check is
/// a match and never a mark (F276).
fn of_a_set(what: What) -> bool {
    match what {
        What::Written(c) => matches!(c.form, KeyForm::Xor | KeyForm::Slip39),
        What::XorKept(..) | What::Slip39Kept(..) => true,
        _ => false,
    }
}

/// `things` less those of a set.
pub(crate) fn checkable(things: &[Thing]) -> Vec<Thing> {
    things
        .iter()
        .copied()
        .filter(|(_, w)| !of_a_set(*w))
        .collect()
}

/// Each of `things` checked here on `date`, a set's parts and shares left out (F276), the date on
/// the same thing replaced.
pub(crate) fn checked(notes: &mut Vec<Note>, things: &[Thing], date: &Text) {
    for (at, what) in checkable(things) {
        set_checked(notes, at, what, date);
    }
}

/// `thing` checked here on `date`, the date on the same thing replaced; with no test for a set:
/// the caller is a passphrase that matched.
fn set_checked(notes: &mut Vec<Note>, at: At, what: What, date: &Text) {
    notes.retain(|n| !matches!(n, Note::Checked(a, w, _) if *a == at && *w == what));
    notes.push(Note::Checked(at, what, date.clone()));
}

/// Every coin moved on `date`, one date per wallet; nothing without one (the card offers to set
/// the time instead). Whether a note was written.
pub(crate) fn moved(notes: &mut Vec<Note>, date: &Text) -> bool {
    if date.is_empty() {
        return false;
    }
    notes.retain(|n| !matches!(n, Note::Moved(_)));
    notes.push(Note::Moved(date.clone()));
    true
}

/// The holder of key `fp` confirmed backed up on `date`.
pub(crate) fn key_checked(notes: &mut Vec<Note>, fp: [u8; 4], date: &Text) {
    notes.retain(|n| !matches!(n, Note::KeyChecked(f, _) if *f == fp));
    notes.push(Note::KeyChecked(fp, date.clone()));
}

/// The name of key `fp`'s holder; an empty name takes the note away.
pub(crate) fn holder(notes: &mut Vec<Note>, fp: [u8; 4], name: &str) {
    notes.retain(|n| !matches!(n, Note::Holder(f, _) if *f == fp));
    let name = name.trim();
    if !name.is_empty() {
        notes.push(Note::Holder(fp, Text::of(name)));
    }
}

/// The name of the plan's vault `v`; an empty name takes the note away.
pub(crate) fn vault_name(notes: &mut Vec<Note>, v: usize, name: &str) {
    notes.retain(|n| !matches!(n, Note::VaultName(u, _) if *u == v));
    let name = name.trim();
    if !name.is_empty() {
        notes.push(Note::VaultName(v, Text::of(name)));
    }
}

/// `notes` without those on the old part or share `kept`; `None` for anything else: only a kept
/// Seed XOR part or SLIP-39 share can be destroyed.
pub(crate) fn destroyed(notes: &[Note], kept: What) -> Option<Vec<Note>> {
    match kept {
        What::XorKept(i, fp) => Some(faraday_plan::xor::notes_after_destroyed(notes, i, fp)),
        What::Slip39Kept(i, id, g, m) => Some(faraday_plan::slip39::notes_after_destroyed_slip39(
            notes, i, id, g, m,
        )),
        _ => None,
    }
}

/// The plan's answers without the old part or share `kept`; whether it was one.
pub fn destroy_in(answers: &mut Answers, kept: What) -> bool {
    match kept {
        What::XorKept(i, fp) => answers.destroy_kept(i, fp),
        What::Slip39Kept(i, id, g, m) => answers.destroy_kept_slip39(i, id, g, m),
        _ => return false,
    }
    true
}

/// Costs a PBKDF2 and an elliptic-curve multiplication. Whether the passphrase makes the
/// fingerprint `fp` from the words of the loaded key with that fingerprint; false for a key not
/// loaded and one with no words.
pub(crate) fn pass_matches(keys: &Keys, c: &Compute, fp: [u8; 4], typed: &SecretText) -> bool {
    keys.position_of(fp)
        .and_then(|i| keys.fingerprint_with(c, i, typed.as_str()))
        .is_some_and(|made| made == Fingerprint(fp))
}

/// A change to the notes a wallet's plan keeps, asked of whoever writes the plan's record in the
/// vault (not built: the composite drops it).
#[derive(Clone, Debug, PartialEq)]
pub enum NoteChange {
    /// Things of the map marked.
    Mark { things: Vec<Thing>, mark: Mark },
    /// Things checked here on a date (a set's parts and shares left out when applied).
    Check { things: Vec<Thing>, date: Text },
    /// Every coin moved on a date.
    Moved(Text),
    /// The holder of a key confirmed its backup on a date.
    KeyChecked([u8; 4], Text),
    /// The holder's name of a key; empty takes it away.
    Holder([u8; 4], Text),
    /// The plan's vault's name; empty takes it away.
    VaultName(usize, Text),
    /// An old Seed XOR part or SLIP-39 share destroyed.
    Destroyed(What),
}

impl NoteChange {
    /// `notes` after the change; whether it changed anything (a destroy of anything but a kept old
    /// part or share, a move with no date, changes nothing).
    pub fn apply(&self, notes: &mut Vec<Note>) -> bool {
        match self {
            NoteChange::Mark { things, mark } => marked(notes, things, *mark),
            NoteChange::Check { things, date } => checked(notes, things, date),
            NoteChange::Moved(date) => return moved(notes, date),
            NoteChange::KeyChecked(fp, date) => key_checked(notes, *fp, date),
            NoteChange::Holder(fp, name) => holder(notes, *fp, name.as_str()),
            NoteChange::VaultName(v, name) => vault_name(notes, *v, name.as_str()),
            NoteChange::Destroyed(kept) => match destroyed(notes, *kept) {
                Some(after) => *notes = after,
                None => return false,
            },
        }
        true
    }
}
