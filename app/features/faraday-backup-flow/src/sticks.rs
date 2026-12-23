//! The sticks the flow asks for and what it keeps of each: a slot, what was read of the stick
//! bound to it, what was written, and why a stick is refused. None of it is secret: names, sizes,
//! SHA-256 of vault bytes, labels and serials.

use faraday_kernel::Public;
use faraday_kernel::vaults::{Need, Part};
use faraday_port::storage::StickMake;
use faraday_text::Text;

use crate::plan::Target;

/// How a vault is kept at a place's stick, decided at Bring in the sticks.
#[derive(Public, PartialEq, Eq)]
pub enum Pick {
    /// Written beside what the stick holds, under a free name.
    New,
    /// The copy of the vault the stick holds, which the write replaces.
    Over(Text),
}

/// How the person confirmed a stick's place.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Confirm {
    /// A tap: it reads differently from every stick already bound.
    Tap,
    /// A hold: it reads like a stick bound to another place.
    Hold,
}

/// One vault file a stick holds, as it was read.
#[derive(Public, PartialEq, Eq)]
pub struct VaultRead {
    /// Its name on the stick.
    pub name: Text,
    /// Its length.
    pub len: usize,
    /// SHA-256 of its bytes.
    pub sha: [u8; 32],
}

/// What Bring in the sticks kept of a stick.
#[derive(Public, PartialEq, Eq)]
pub struct Bound {
    /// Its volume label.
    pub label: Text,
    /// What the device reports of itself; not kept with the flow.
    pub make: StickMake,
    /// Its FAT volume serial.
    pub serial: Option<u32>,
    /// Its files, names and sizes, with those this flow has written to it since.
    pub listing: Vec<(Text, u64)>,
    /// The vault files among them.
    pub vaults: Vec<VaultRead>,
    /// Its free space, bytes, when the shell said.
    pub free: Option<u64>,
    /// When it was read, Unix seconds.
    pub at: Option<u64>,
    /// How its place was confirmed.
    pub confirm: Confirm,
    /// For each vault the stick keeps, how.
    pub picks: Vec<(usize, Pick)>,
    /// The vaults whose copy on this stick the person declined in favour of another copy of the
    /// same vault: the stick's copy is written over only after a hold.
    pub declined: Vec<usize>,
    /// The stick is the medium the machine started from: its slot is Stick 1, the Boot stick.
    pub boot: bool,
}

/// What a written stick holds.
#[derive(Public, PartialEq, Eq)]
pub struct Written {
    /// The stick's id when it was written (not kept across a lock: a stick put back is another
    /// id).
    pub stick: Text,
    /// The stick's label.
    pub label: Text,
    /// The stick's FAT volume serial: with the label and the files, what a wipe or a delete is
    /// matched on.
    pub serial: Option<u32>,
    /// When, Unix seconds.
    pub time: Option<u64>,
    /// Each file's name as written and its SHA-256.
    pub files: Vec<(Text, [u8; 32])>,
}

/// One stick the flow asks for, in order.
#[derive(Public, PartialEq, Eq)]
pub struct Slot {
    /// What it is for.
    pub target: Target,
    /// Other files it will hold, by Outbox name.
    pub files: Vec<Text>,
    /// What Bring in the sticks (or the write, for a stick named later) read.
    pub bound: Option<Bound>,
    /// Put off at Bring in the sticks: checked when written.
    pub later: bool,
    /// What was written to it, read back and matched.
    pub written: Option<Written>,
    /// **Use the boot stick** was chosen for it at Bring in the sticks: the boot stick's data
    /// partition is its stick, read and checked when it is written (`docs/STICK-SETUP.md` §3.3).
    pub boot: bool,
}

impl Slot {
    /// A slot for `target`, nothing read and nothing written.
    pub(crate) fn new(target: Target) -> Slot {
        Slot {
            target,
            files: Vec::new(),
            bound: None,
            later: false,
            written: None,
            boot: false,
        }
    }
}

/// What the key is known by once made: the public value, as hex, and the name it is shown under.
#[derive(Public, PartialEq, Eq)]
pub struct Subject {
    /// The public value, hex: the GPG primary key's fingerprint, the Secure Boot owner GUID.
    pub id: Text,
    /// The name the key is called.
    pub name: Text,
}

/// What a sealing of a vault was, which a stick is written with.
#[derive(Public, PartialEq, Eq)]
pub struct Sealed {
    /// The plan's vault.
    pub vault: usize,
    /// The Outbox file's name.
    pub name: Text,
    /// Its length.
    pub len: usize,
    /// SHA-256 of its bytes.
    pub sha: [u8; 32],
}

/// What is amiss with a file of a vault of a wallet's plan.
#[derive(Public, PartialEq, Eq)]
pub enum Lack {
    /// The plan puts this there and it is not in it.
    Need(Box<Need>),
    /// The plan puts this there and what is in it under its name may be another: it was locked
    /// with nothing to compare it with.
    Unknown(Box<Need>),
    /// It holds this, which only another vault of the plan is to hold or which was rotated away.
    Holds(Part),
}

/// Why a stick cannot be used, or is not the one wanted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// A `FARADAYBOOT` partition.
    Boot,
    /// Not a FAT32 stick, as Faraday reads sticks.
    NotFat,
    /// The stick cannot be read (its room could not be asked for).
    Unreadable,
    /// Cannot be written.
    ReadOnly,
    /// A vault file on it that the plan needs is not read: this computer has not the memory for
    /// it: the MiB it needs, and those free where the computer says.
    Memory(u32, Option<u32>),
    /// Too little room: needed and free, bytes.
    NoRoom(u64, u64),
    /// The plan gives an existing vault and the stick holds none.
    NoVault(usize),
    /// No file of this vault of a wallet's plan is as the plan has it, and what is amiss with the
    /// last one sealed, where that is known.
    NotWhole(usize, Option<Lack>),
    /// Two files of one vault: the vault, and the two names.
    TwoCopies(usize, Text, Text),
    /// Reads like the stick bound to this target.
    BoundTo(Target),
    /// Not the stick read for this target at Bring in the sticks.
    NotRead(Target),
    /// Holds the first copy of a vault the flow wrote.
    HasFirst,
    /// Holds a file the flow wrote for another stick.
    HasFilesOf(Target),
    /// The copy did not check.
    NotChecked,
    /// The plan keeps this file on the stick and the flow has none to write: the file, or the public
    /// files where none is named.
    Owes(Option<Text>),
    /// This file, which the stick is to carry, is no longer in the Outbox.
    FileGone(Text),
    /// The file of this name is not the one this backup was handed: a public file of other bytes, or a
    /// seed's file that holds no secret.
    Replaced(Text),
    /// The flow has nothing to write to the stick.
    Nothing,
    /// This file, written again once, still did not read back as it was meant.
    NoReadBack(Text),
    /// The person went back from the sheet that asks about this vault's name, which a file on
    /// the stick has: nothing was written.
    NameTaken(Text),
    /// Pulled before the copy was checked.
    Pulled,
    /// The stick carries the key's public files and would carry this secret file too.
    PublicSecret(Text),
}
