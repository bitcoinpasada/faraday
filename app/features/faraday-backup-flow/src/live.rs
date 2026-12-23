//! What the flow holds while a stick is read or written, and drops at a lock: the vault files read
//! off a stick, the plain files waiting to be written and the codex32 wish. `Live` is never kept
//! across a lock (`docs/migration/inventory/features/backup-flow.md`, "State and lock").
//!
//! None of these types is `Clone` or `Debug`: a copy of the held bytes would outlive the lock, and
//! a print would show them.

use faraday_kernel::feature::UnlockAnswer;
use faraday_kernel::{AtLock, FileId, Underway, Waiting, plain_at_lock};
use faraday_keys::vault::VaultId;
use faraday_pass_field as pass;
use faraday_port::bytes::Bytes;
use faraday_port::storage::StickMake;
use faraday_text::Text;

use crate::kind::Step;
use crate::make::{Asked, Entered, Entry, MakeWhy};
use crate::plan::Target;
use crate::sticks::{Pick, Problem, VaultRead};
use crate::write::{Sending, Taken};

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
#[derive(Default, AtLock)]
pub struct ReadFiles(#[lock(typed)] Vec<(VaultRead, Bytes)>);

impl ReadFiles {
    /// Adds a file read.
    pub fn push(&mut self, read: VaultRead, bytes: Bytes) {
        self.0.push((read, bytes));
    }

    /// The files read, each with its bytes moved out.
    pub(crate) fn into_files(self) -> Vec<(VaultRead, Bytes)> {
        self.0
    }

    /// The file `name` was written over: what was read of it is no longer so.
    pub(crate) fn forget(&mut self, name: &str) {
        self.0.retain(|(f, _)| f.name.as_str() != name);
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
#[derive(AtLock)]
pub struct Reading {
    /// The shell's id for it.
    #[lock(session)]
    pub(crate) id: Text,
    /// The slot it is read for.
    #[lock(session)]
    pub(crate) slot: usize,
    /// What for.
    #[lock(session)]
    pub(crate) purpose: Purpose,
    /// Its label.
    #[lock(session)]
    pub(crate) label: Text,
    /// What the device reports of itself.
    #[lock(session)]
    pub(crate) make: StickMake,
    /// Its serial.
    #[lock(session)]
    pub(crate) serial: Option<u32>,
    /// Its files.
    #[lock(session)]
    pub(crate) listing: Vec<(Text, u64)>,
    /// Files still being read.
    #[lock(session)]
    pub(crate) pending: Vec<Text>,
    /// The space is still being asked for.
    #[lock(session)]
    pub(crate) space_pending: bool,
    /// Free bytes.
    #[lock(session)]
    pub(crate) free: Option<u64>,
    /// The vault files read, with their bytes.
    #[lock(typed)]
    pub(crate) files: ReadFiles,
    /// Why it cannot be used, or is refused.
    #[lock(session)]
    pub(crate) problem: Option<Problem>,
    /// A vault file on the stick was not read, as this computer has not the memory for it: the MiB
    /// it needs, and those free where the computer says.
    #[lock(session)]
    pub(crate) short: Option<(u32, Option<u32>)>,
    /// How each vault the stick keeps is kept on it, as chosen.
    #[lock(session)]
    pub(crate) picks: Vec<(usize, Pick)>,
    /// Bound: waits for the stick to be pulled.
    #[lock(session)]
    pub(crate) bound: bool,
    /// The second-stick hold is still needed (the write).
    #[lock(session)]
    pub(crate) hold: bool,
    /// The vault whose copy on this stick differs from one already in Files: the vault, this
    /// stick's file and the label of the copy in Files.
    #[lock(session)]
    pub(crate) differs: Option<(usize, Text, Text)>,
    /// The vaults whose copy on this stick was declined.
    #[lock(session)]
    pub(crate) declined: Vec<usize>,
    /// The vaults the plan has whose copy on this stick was pressed to unlock: each is taken into
    /// Files when the stick is bound.
    #[lock(session)]
    pub(crate) taking: Vec<usize>,
    /// The stick is the medium the machine started from: it stays in.
    #[lock(session)]
    pub(crate) boot: bool,
    /// The copy was refused until the hold is done.
    #[lock(session)]
    pub(crate) checked: bool,
    /// This reading first bound the stick to its slot.
    #[lock(session)]
    pub(crate) first: bool,
    /// The person pressed **Use {label}** for it: it is bound once read with no second tap, unless
    /// it reads like a stick bound to another place.
    #[lock(session)]
    pub(crate) chosen: bool,
    /// The read or write is under way: a lock loses it.
    #[lock(session)]
    pub(crate) under: Underway,
}

/// A write under way. Its plain files are held until the vault files sent with them are written.
#[derive(AtLock)]
pub struct Writing {
    /// The stick's id.
    #[lock(session)]
    pub(crate) id: Text,
    /// The slot.
    #[lock(session)]
    pub(crate) slot: usize,
    /// The stick it is for: its result is counted for this target, wherever its slot is by then.
    #[lock(session)]
    pub(crate) target: Target,
    /// Files sent and not yet answered: the name sent and its SHA-256.
    #[lock(session)]
    pub(crate) pending: Vec<(Text, [u8; 32])>,
    /// Files answered, read back and matched: the name written as.
    #[lock(session)]
    pub(crate) done: Vec<(Text, [u8; 32])>,
    /// The files sent that are not vaults, by the name sent: each may be written again once when
    /// it does not read back.
    #[lock(session)]
    pub(crate) plain: Vec<Text>,
    /// The files written again, by the name the flow meant them under.
    #[lock(session)]
    pub(crate) retried: Vec<Text>,
    /// A name a file was sent again under, with the name the flow meant it under.
    #[lock(session)]
    pub(crate) aliases: Vec<(Text, Text)>,
    /// The vault files sent and not yet written.
    #[lock(session)]
    pub(crate) vaults_open: Vec<Text>,
    /// The plain files held back until `vaults_open` is empty: name and bytes.
    #[lock(typed)]
    pub(crate) held: Vec<(Text, Bytes)>,
    /// The stick's label.
    #[lock(session)]
    pub(crate) label: Text,
    /// The stick's FAT volume serial.
    #[lock(session)]
    pub(crate) serial: Option<u32>,
    /// The files still to write, the one being written first.
    #[lock(session)]
    pub(crate) queue: Vec<Sending>,
    /// A vault's name taken by a file nothing proves, while the person answers (F203).
    #[lock(session)]
    pub(crate) taken: Option<Taken>,
    /// The read or write is under way: a lock loses it.
    #[lock(session)]
    pub(crate) under: Underway,
}

/// What the screen keeps of a flow, and the secrets it holds; none of it is kept across a lock.
#[derive(Default, AtLock)]
pub struct Live {
    /// The card open, where the person opened another than the flow's step.
    #[lock(session)]
    pub(crate) open: Option<Step>,
    /// The stick being read.
    #[lock(session)]
    pub(crate) reading: Option<Reading>,
    /// Sticks (by id) left alone until they are pulled.
    #[lock(session)]
    pub(crate) ignored: Vec<Text>,
    /// The files this flow moved from the Outbox to Files at Done.
    #[lock(public)]
    pub(crate) moved: Vec<FileId>,
    /// A write under way.
    #[lock(session)]
    pub(crate) writing: Option<Writing>,
    /// A line over the card: why the last stick was refused.
    #[lock(session)]
    pub(crate) problem: Option<Problem>,
    /// The vault whose "I do not have its passphrase" is open.
    #[lock(session)]
    pub(crate) no_pass: Option<usize>,
    /// The vault and the file of the last mismatch: that file is another vault.
    #[lock(session)]
    pub(crate) not_it: Option<(usize, Text)>,
    /// For each known vault, the slot and the stick's file name of the file tried for it.
    #[lock(session)]
    pub(crate) tried_from: Vec<(usize, usize, Text)>,
    /// The vaults whose file off a stick the Inbox was asked to take and has not answered.
    #[lock(session)]
    pub(crate) taking_in: Vec<usize>,
    /// The vault being unlocked.
    #[lock(session)]
    pub(crate) unlocking: Option<usize>,
    /// The vault whose passphrase field is open on the Vaults card (**Open {vault}**).
    #[lock(session)]
    pub(crate) opening: Option<usize>,
    /// That vault's passphrase, as typed. A secret.
    #[lock(typed)]
    pub(crate) pass: Option<pass::State>,
    /// Why the last unlock of a vault left it locked, as the vault owner answered it.
    #[lock(public)]
    pub(crate) vault_why: Option<(usize, UnlockAnswer)>,
    /// The vaults unlocked for the plan, each by its identifier (the plan vault's salt) with the
    /// vault owner's handle of it: a lock closes them. Never by plan index: a vault taken out of
    /// the plan stays open, and another may take its number.
    #[lock(public)]
    pub(crate) opened: Vec<([u8; 32], VaultId)>,
    /// The vault being made, while its form shows.
    #[lock(session)]
    pub(crate) creating: Option<usize>,
    /// The vaults a wallet's **Copy the key** filled that no lock sealed since.
    #[lock(session)]
    pub(crate) unsealed: Vec<usize>,
    /// The GPG key's name, as typed on the Make card.
    #[lock(typed)]
    pub(crate) name: Entered,
    /// The GPG key's email, as typed on the Make card.
    #[lock(typed)]
    pub(crate) email: Entered,
    /// The field of the Make card typing goes to.
    #[lock(session)]
    pub(crate) entry: Option<Entry>,
    /// The GPG key's term chosen, in years (0 is never); none is the default.
    #[lock(session)]
    pub(crate) term: Option<u32>,
    /// The answer the Make card waits on: the draw, the make job or the vaults' write.
    #[lock(session)]
    pub(crate) wait: Waiting,
    /// The read of the public key chosen to restore from, asked and not answered.
    #[lock(session)]
    pub(crate) chosen: Waiting,
    /// The paperkey's lines typed back for the key the flow restores: made when the flow is shown,
    /// wiped once the key is in the vaults, at a lock, at Cancel and where another flow is shown.
    /// A stick's arrival wipes the line being typed and keeps those checked. A secret.
    #[lock(typed)]
    pub(crate) restoring: Option<faraday_paperkey::Live>,
    /// The key being made or copied, while the Make card waits on it.
    #[lock(session)]
    pub(crate) asked: Option<Asked>,
    /// Why the last make or copy wrote nothing.
    #[lock(public)]
    pub(crate) make_why: Option<MakeWhy>,
    /// The wallet files read for the copy of a wallet no vault holds the description of.
    #[lock(public)]
    pub(crate) described: Option<crate::round_copy::Described>,
    /// The seeds the copy of a wallet waits on: what each one's record keeps is asked.
    #[lock(public)]
    pub(crate) keeping: Vec<faraday_present::keep::KeepAsk>,
    /// What was answered of the seeds asked about.
    #[lock(public)]
    pub(crate) keeps: faraday_present::keep::KeepLeft,
    /// The public files made with Secure Boot keys, while the vaults are asked to take the keys:
    /// put in the Outbox once every vault holds them, dropped if one refused.
    #[lock(public)]
    pub(crate) public_made: Vec<(Text, Vec<u8>)>,
    /// Those files, each asked of the Outbox: one live ask per file, by its place among them.
    #[lock(session)]
    pub(crate) public_puts: faraday_kernel::WaitingSet<usize>,
    /// The names of those files, by the same place, until each is answered.
    #[lock(session)]
    pub(crate) public_asked: Vec<Text>,
    /// Two sticks are in.
    #[lock(session)]
    pub(crate) crowd: bool,
    /// The waiting stick the person pressed last: the next stick put in goes to it.
    #[lock(session)]
    pub(crate) want: Option<usize>,
    /// The stick asked whether to check later, while its dialog shows.
    #[lock(session)]
    pub(crate) later_ask: Option<usize>,
    /// The checked stick whose sheet is open at Bring in the sticks.
    #[lock(session)]
    pub(crate) stick_sheet: Option<usize>,
    /// The vault chip chosen on the Sticks and vaults card, to place: the vault, and the stick
    /// it was chosen on (none: the list of vaults on no stick).
    #[lock(session)]
    pub(crate) chip: Option<(usize, Option<usize>)>,
    /// The board of a wallet's plan card.
    #[lock(session)]
    pub(crate) board: crate::board_host::PlanBoard,
    /// The codex32 string the round's last **Copy the key** stopped on, offered to be typed in
    /// place. A secret.
    #[lock(typed)]
    pub(crate) wish: Option<Bytes>,
}

impl Live {
    /// What a card's entry leaves behind: the line over the card, the open question about a
    /// passphrase, the mismatch, the vault being unlocked, the stick being read, and the
    /// passphrase field open with what was typed in it.
    pub(crate) fn enter(&mut self) {
        self.open = None;
        self.problem = None;
        self.no_pass = None;
        self.not_it = None;
        self.unlocking = None;
        self.reading = None;
        self.opening = None;
        self.pass = None;
        self.vault_why = None;
    }
}

plain_at_lock!(
    Purpose, VaultRead, Pick, Problem, Target, Step, Sending, Taken
);
