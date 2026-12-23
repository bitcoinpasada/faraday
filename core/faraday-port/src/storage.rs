//! The storage family's value types and asks (02 §3.5, §4.1, §4.2).

use alloc::vec::Vec;

use faraday_text::Text;

use crate::ask::{Answer, Ask, Failure, request};
use crate::bytes::Bytes;

/// The adapter's name for a stick, as `StickInfo::id` gives it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StickId(pub Text);

/// A SHA-256 hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sha256(pub [u8; 32]);

/// What a stick's device reports of itself; `None` where the adapter does not know.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StickMake {
    /// The device's maker.
    pub maker: Option<Text>,
    /// The device's model name.
    pub model: Option<Text>,
    /// The size in bytes.
    pub size: Option<u64>,
}

/// A stick the adapter lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StickInfo {
    /// Where the adapter finds it; the app hands this back unchanged.
    pub id: StickId,
    /// The name a person knows it by: its volume label.
    pub label: Text,
    /// Whether it is the medium the machine booted from.
    pub boot: bool,
    /// Its FAT volume serial number, when the adapter can read one.
    pub serial: Option<u32>,
    /// The files at its top level, with their sizes.
    pub files: Vec<(Text, u64)>,
    /// The files among them that are vaults by their contents.
    pub vaults: Vec<Text>,
    /// What the stick's device reports of itself.
    pub make: StickMake,
}

/// Which medium the machine booted from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BootMedium {
    #[default]
    /// The medium is known.
    Known,
    /// Two media could be the boot one.
    Two,
    /// No boot medium was found.
    NotFound,
}

/// What a write does when the name is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnTaken {
    /// Ask the person.
    Ask,
    /// Write beside it under another name.
    Beside,
    /// Write over it; the hash is the file's now.
    Over(Sha256),
}

/// Why a rename was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unrenamed {
    /// The name is taken.
    Taken,
    /// The new name is another vault's.
    SameVault,
    /// The rename failed.
    Failed(Failure),
}

/// Why naming a stick was refused: a label FAT cannot hold, or a failure (a folder stick's
/// is `Unsupported`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameRefused {
    /// The label is not one FAT can hold.
    Invalid,
    /// Naming failed.
    Failed(Failure),
}

/// What the app asks of the storage adapter.
pub enum StorageAsk {
    /// Read a file.
    Read {
        /// The stick the request is for.
        stick: StickId,
        /// The file's name.
        name: Text,
    },
    /// The codes in a picture on a stick; the adapter decodes it.
    ReadCodes {
        /// The stick the request is for.
        stick: StickId,
        /// The file's name.
        name: Text,
    },
    /// Write a file.
    Write {
        /// The stick the request is for.
        stick: StickId,
        /// The file's name.
        name: Text,
        /// The file's contents.
        bytes: Bytes,
        /// Every copy of this vault the session has seen.
        copies: Vec<Sha256>,
        /// The person chose to replace.
        replace: bool,
        /// The file was renamed first.
        renamed: bool,
        /// What to do when the name is taken.
        on_taken: OnTaken,
    },
    /// Wipe a file.
    Wipe {
        /// The stick the request is for.
        stick: StickId,
        /// The file's name.
        name: Text,
    },
    /// Ask a stick's free space.
    Space {
        /// The stick the request is for.
        stick: StickId,
    },
    /// Zero a stick's free space from a step.
    ZeroFree {
        /// The stick the request is for.
        stick: StickId,
        /// The first unit to zero.
        from: u32,
    },
    /// Make a stick's files empty.
    MakeEmpty {
        /// The stick the request is for.
        stick: StickId,
    },
    /// Rename a file.
    Rename {
        /// The stick the request is for.
        stick: StickId,
        /// The file's current name.
        from: Text,
        /// The file's new name.
        to: Text,
        /// The hashes of the copies of each vault the stick holds.
        vaults: Vec<Vec<Sha256>>,
    },
    /// Name a stick.
    Name {
        /// The stick the request is for.
        stick: StickId,
        /// The label to give the stick.
        label: Text,
    },
    /// Hash a file.
    Hash {
        /// The stick the request is for.
        stick: StickId,
        /// The file's name.
        name: Text,
    },
}

/// The storage adapter's answer to a `StorageAsk`.
pub enum StorageAnswer {
    /// The file's contents, or why not.
    Read(Result<Bytes, Failure>),
    /// The picture's bytes and each code's payload.
    Codes(Result<Codes, Failure>),
    /// Whether the file was written.
    Written(Result<Written, Failure>),
    /// Whether the file was wiped.
    Wiped(Result<Wiped, Failure>),
    /// Free and size; 0 and 0 for a folder.
    Space(Result<Room, Failure>),
    /// The step of zeroing.
    Zeroing(Result<Zeroing, Failure>),
    /// Whether the stick was emptied.
    Emptied(Result<(), Failure>),
    /// Whether the file was renamed.
    Renamed(Result<(), Unrenamed>),
    /// Whether the stick was named.
    Named(Result<(), NameRefused>),
    /// The file's SHA-256, or why not.
    Hashed(Result<Sha256, Failure>),
}

/// A picture's bytes and each code read in it.
pub struct Codes {
    /// The picture's bytes.
    pub picture: Bytes,
    /// The payload of each code read.
    pub codes: Vec<Bytes>,
}

/// How a write ended.
pub enum Written {
    /// The file was written, under this name.
    Wrote {
        /// The name the file was written under.
        wrote_as: Text,
    },
    /// The name is taken by another file.
    NameTaken {
        /// The name of the file on the stick.
        on_stick: Text,
        /// The file's hash; none where the file could not be read, or is over the read limit.
        sha: Option<Sha256>,
    },
}

/// How a wipe ended.
pub enum Wiped {
    /// The file's bytes were zeroed.
    Zeroed,
    /// Only the name was removed.
    NameOnly,
}

/// A stick's free space and size, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    /// Free bytes.
    pub free: u64,
    /// Total bytes.
    pub size: u64,
}

/// One step of zeroing a stick's free space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zeroing {
    /// The next step.
    pub next: u32,
    /// The number of steps.
    pub total: u32,
    /// Whether the zeroing is done.
    pub done: bool,
}

/// What one process leaves the next across a lock: named files in the app's own format, stored
/// unread, each written whole in the order given.
pub struct Carry {
    /// Files for the next process's inbox.
    pub inbox: Files,
    /// Files for the next process's outbox.
    pub outbox: Files,
    /// Settings, the signed-amount memory, the mode, the input counts, ...
    pub kept: Files,
}

/// Named files held as their stored bytes.
pub type Files = Vec<(Text, Bytes)>;

/// `StorageAsk::Read`'s own type.
pub struct Read {
    /// The stick the request is for.
    pub stick: StickId,
    /// The file's name.
    pub name: Text,
}
request!(Read => Result<Bytes, Failure>;
    into a => Ask::Storage(StorageAsk::Read { stick: a.stick, name: a.name });
    take r @ Answer::Storage(StorageAnswer::Read(r)),
    fault Err(Failure::Adapter));

/// `StorageAsk::ReadCodes`'s own type.
pub struct ReadCodes {
    /// The stick the request is for.
    pub stick: StickId,
    /// The file's name.
    pub name: Text,
}
request!(ReadCodes => Result<Codes, Failure>;
    into a => Ask::Storage(StorageAsk::ReadCodes { stick: a.stick, name: a.name });
    take r @ Answer::Storage(StorageAnswer::Codes(r)),
    fault Err(Failure::Adapter));

/// `StorageAsk::Write`'s own type.
pub struct Write {
    /// The stick the request is for.
    pub stick: StickId,
    /// The file's name.
    pub name: Text,
    /// The file's contents.
    pub bytes: Bytes,
    /// The hashes of copies the file may stand for.
    pub copies: Vec<Sha256>,
    /// The person chose to replace.
    pub replace: bool,
    /// The file was renamed first.
    pub renamed: bool,
    /// What to do when the name is taken.
    pub on_taken: OnTaken,
}
request!(Write => Result<Written, Failure>;
    into a => Ask::Storage(StorageAsk::Write { stick: a.stick, name: a.name, bytes: a.bytes, copies: a.copies, replace: a.replace, renamed: a.renamed, on_taken: a.on_taken });
    take r @ Answer::Storage(StorageAnswer::Written(r)),
    fault Err(Failure::Adapter));

/// `StorageAsk::Wipe`'s own type.
pub struct Wipe {
    /// The stick the request is for.
    pub stick: StickId,
    /// The file's name.
    pub name: Text,
}
request!(Wipe => Result<Wiped, Failure>;
    into a => Ask::Storage(StorageAsk::Wipe { stick: a.stick, name: a.name });
    take r @ Answer::Storage(StorageAnswer::Wiped(r)),
    fault Err(Failure::Adapter));

/// `StorageAsk::Space`'s own type.
pub struct Space {
    /// The stick the request is for.
    pub stick: StickId,
}
request!(Space => Result<Room, Failure>;
    into a => Ask::Storage(StorageAsk::Space { stick: a.stick });
    take r @ Answer::Storage(StorageAnswer::Space(r)),
    fault Err(Failure::Adapter));

/// `StorageAsk::ZeroFree`'s own type.
pub struct ZeroFree {
    /// The stick the request is for.
    pub stick: StickId,
    /// The first unit to zero.
    pub from: u32,
}
request!(ZeroFree => Result<Zeroing, Failure>;
    into a => Ask::Storage(StorageAsk::ZeroFree { stick: a.stick, from: a.from });
    take r @ Answer::Storage(StorageAnswer::Zeroing(r)),
    fault Err(Failure::Adapter));

/// `StorageAsk::MakeEmpty`'s own type.
pub struct MakeEmpty {
    /// The stick the request is for.
    pub stick: StickId,
}
request!(MakeEmpty => Result<(), Failure>;
    into a => Ask::Storage(StorageAsk::MakeEmpty { stick: a.stick });
    take r @ Answer::Storage(StorageAnswer::Emptied(r)),
    fault Err(Failure::Adapter));

/// `StorageAsk::Rename`'s own type.
pub struct Rename {
    /// The stick the request is for.
    pub stick: StickId,
    /// The file's current name.
    pub from: Text,
    /// The file's new name.
    pub to: Text,
    /// The hashes of the copies of each vault the stick holds.
    pub vaults: Vec<Vec<Sha256>>,
}
request!(Rename => Result<(), Unrenamed>;
    into a => Ask::Storage(StorageAsk::Rename { stick: a.stick, from: a.from, to: a.to, vaults: a.vaults });
    take r @ Answer::Storage(StorageAnswer::Renamed(r)),
    fault Err(Unrenamed::Failed(Failure::Adapter)));

/// `StorageAsk::Name`'s own type.
pub struct Name {
    /// The stick the request is for.
    pub stick: StickId,
    /// The label to give the stick.
    pub label: Text,
}
request!(Name => Result<(), NameRefused>;
    into a => Ask::Storage(StorageAsk::Name { stick: a.stick, label: a.label });
    take r @ Answer::Storage(StorageAnswer::Named(r)),
    fault Err(NameRefused::Failed(Failure::Adapter)));

/// `StorageAsk::Hash`'s own type.
pub struct Hash {
    /// The stick the request is for.
    pub stick: StickId,
    /// The file's name.
    pub name: Text,
}
request!(Hash => Result<Sha256, Failure>;
    into a => Ask::Storage(StorageAsk::Hash { stick: a.stick, name: a.name });
    take r @ Answer::Storage(StorageAnswer::Hashed(r)),
    fault Err(Failure::Adapter));
