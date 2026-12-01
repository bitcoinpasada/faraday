//! What the flow holds while a stick is read or written, and drops at a lock: the vault files read
//! off a stick, the plain files waiting to be written and the codex32 wish. `Live` is never kept
//! across a lock (`docs/migration/inventory/features/backup-flow.md`, "State and lock").
//!
//! None of these types is `Clone` or `Debug`: a copy of the held bytes would outlive the lock, and
//! a print would show them.

use faraday_kernel::{AtLock, Holds};
use faraday_port::bytes::Bytes;
use faraday_port::storage::StickMake;
use faraday_text::Text;

use crate::kind::Step;
use crate::plan::Target;
use crate::sticks::{Pick, Problem, VaultRead};

/// What a stick read is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Bring in the sticks (or the write, for a stick named later): usable? which vault? which
    /// place?
    Bind,
    /// The write: is it the stick read at Bring in the sticks? does it hold a copy already?
    Check,
}

/// The vault files read off a stick, with their bytes in wiping buffers.
#[derive(Default)]
pub struct ReadFiles(Vec<(VaultRead, Bytes)>);

impl ReadFiles {
    /// Adds a file read.
    pub fn push(&mut self, read: VaultRead, bytes: Bytes) {
        self.0.push((read, bytes));
    }

    /// The files read: what was read of each, and its bytes.
    pub fn iter(&self) -> impl Iterator<Item = &(VaultRead, Bytes)> {
        self.0.iter()
    }

    /// How many files were read.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// No file was read.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A stick being read.
pub struct Reading {
    /// The shell's id for it.
    pub id: Text,
    /// The slot it is read for.
    pub slot: usize,
    /// What for.
    pub purpose: Purpose,
    /// Its label.
    pub label: Text,
    /// What the device reports of itself.
    pub make: StickMake,
    /// Its serial.
    pub serial: Option<u32>,
    /// Its files.
    pub listing: Vec<(Text, u64)>,
    /// Files still being read.
    pub pending: Vec<Text>,
    /// The space is still being asked for.
    pub space_pending: bool,
    /// Free bytes.
    pub free: Option<u64>,
    /// The vault files read, with their bytes.
    pub files: ReadFiles,
    /// Why it cannot be used, or is refused.
    pub problem: Option<Problem>,
    /// Why a vault file on the stick was not read: this computer has not the memory for it.
    pub short: Option<Text>,
    /// How each vault the stick keeps is kept on it, as chosen.
    pub picks: Vec<(usize, Pick)>,
    /// Bound: waits for the stick to be pulled.
    pub bound: bool,
    /// The second-stick hold is still needed (the write).
    pub hold: bool,
    /// The vault whose copy on this stick differs from one already in Files: the vault, this
    /// stick's file and the label of the copy in Files.
    pub differs: Option<(usize, Text, Text)>,
    /// The vaults whose copy on this stick was declined.
    pub declined: Vec<usize>,
    /// The stick is the medium the machine started from: it stays in.
    pub boot: bool,
    /// The copy was refused until the hold is done.
    pub checked: bool,
    /// This reading first bound the stick to its slot.
    pub first: bool,
    /// The person pressed **Use {label}** for it: it is bound once read with no second tap, unless
    /// it reads like a stick bound to another place.
    pub chosen: bool,
}

/// A write under way. Its plain files are held until the vault files sent with them are written.
pub struct Writing {
    /// The stick's id.
    pub id: Text,
    /// The slot.
    pub slot: usize,
    /// The stick it is for: its result is counted for this target, wherever its slot is by then.
    pub target: Target,
    /// Files sent and not yet answered: the name sent and its SHA-256.
    pub pending: Vec<(Text, [u8; 32])>,
    /// Files answered, read back and matched: the name written as.
    pub done: Vec<(Text, [u8; 32])>,
    /// The files sent that are not vaults, by the name sent: each may be written again once when
    /// it does not read back.
    pub plain: Vec<Text>,
    /// The files written again, by the name the flow meant them under.
    pub retried: Vec<Text>,
    /// A name a file was sent again under, with the name the flow meant it under.
    pub aliases: Vec<(Text, Text)>,
    /// Pictures written whose codes are being read back: the name written as, the name meant, and
    /// the file's SHA-256.
    pub qr: Vec<(Text, Text, [u8; 32])>,
    /// The vault files sent and not yet written.
    pub vaults_open: Vec<Text>,
    /// The plain files held back until `vaults_open` is empty: name and bytes.
    pub held: Vec<(Text, Bytes)>,
    /// The stick's label.
    pub label: Text,
    /// The stick's FAT volume serial.
    pub serial: Option<u32>,
}

/// What the screen keeps of a flow, and the secrets it holds; none of it is kept across a lock.
#[derive(Default)]
pub struct Live {
    /// The card open, where the person opened another than the flow's step.
    pub(crate) open: Option<Step>,
    /// The stick being read.
    pub(crate) reading: Option<Reading>,
    /// Sticks (by id) left alone until they are pulled.
    pub(crate) ignored: Vec<Text>,
    /// A write under way.
    pub(crate) writing: Option<Writing>,
    /// A line over the card: why the last stick was refused.
    pub(crate) problem: Option<Problem>,
    /// The vault whose "I do not have its passphrase" is open.
    pub(crate) no_pass: Option<usize>,
    /// The vault and the file of the last mismatch: that file is another vault.
    pub(crate) not_it: Option<(usize, Text)>,
    /// For each known vault, the slot and the stick's file name of the file tried for it.
    pub(crate) tried_from: Vec<(usize, usize, Text)>,
    /// The vault being unlocked.
    pub(crate) unlocking: Option<usize>,
    /// The vault being made, while its form shows.
    pub(crate) creating: Option<usize>,
    /// The key is being made.
    pub(crate) making: bool,
    /// Two sticks are in.
    pub(crate) crowd: bool,
    /// The waiting stick the person pressed last: the next stick put in goes to it.
    pub(crate) want: Option<usize>,
    /// The stick asked whether to check later, while its dialog shows.
    pub(crate) later_ask: Option<usize>,
    /// The checked stick whose sheet is open at Bring in the sticks.
    pub(crate) stick_sheet: Option<usize>,
    /// The codex32 string the round's last **Copy the key** stopped on, offered to be typed in
    /// place. A secret.
    pub(crate) wish: Option<Bytes>,
}

impl Live {
    /// What a card's entry leaves behind: the line over the card, the open question about a
    /// passphrase, the mismatch, the vault being unlocked and the stick being read.
    pub(crate) fn enter(&mut self) {
        self.open = None;
        self.problem = None;
        self.no_pass = None;
        self.not_it = None;
        self.unlocking = None;
        self.reading = None;
    }

    /// A secret is held: a vault file read, a plain file waiting to be written or the wish.
    fn holds_secret(&self) -> bool {
        self.reading.as_ref().is_some_and(|r| !r.files.is_empty())
            || self.writing.as_ref().is_some_and(|w| !w.held.is_empty())
            || self.wish.is_some()
    }
}

impl AtLock for Live {
    fn holds(&self) -> Holds {
        Holds {
            typed: self.holds_secret(),
            // A read or a write under way is lost at a lock; it is not secret.
            session: self.reading.is_some() || self.writing.is_some(),
            ..Holds::NONE
        }
    }

    fn hide(&mut self) {
        // Nothing of it is on show: the files are bytes, the wish is typed in place by a press.
    }

    fn at_lock(&mut self) {
        *self = Live::default();
    }
}
