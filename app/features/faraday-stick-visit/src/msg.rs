use faraday_kernel::{FileId, Message, Public, ScanFor};
use faraday_port::Failure;
use faraday_port::bytes::Bytes;
use faraday_port::storage::{Codes, Sha256, StickId};
use faraday_present::Pressed;
use faraday_text::Text;

use crate::state::{Ask, Logged, Origin, Send, Sent};

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    Press(Press),
    /// A visit of the stick is asked for from a page: Files opens on it.
    Visit(Origin),
    /// The camera is on, or went off: sent by the page that holds it. A stick that arrived while
    /// it was on is taken when it goes off.
    Camera(bool),
    /// A stick file's bytes, or why not.
    #[withheld]
    Read {
        ask: Ask,
        bytes: Result<Bytes, Failure>,
    },
    /// A picture's bytes and the codes read in it, or why not.
    #[withheld]
    Codes {
        ask: Ask,
        codes: Result<Codes, Failure>,
    },
    /// The hash of a stick file, or `None` when it could not be read.
    Hashed {
        ask: Ask,
        sha: Option<Sha256>,
    },
    /// The bytes of a file this feature asked the session for.
    #[withheld]
    Took {
        send: Send,
        bytes: Option<Bytes>,
    },
    /// A write's answer.
    Wrote {
        sent: Sent,
        how: Wrote,
    },
    /// The take-away's Write: these are the files its flow offers now; of them the ticked ones
    /// are written, never the settings file, other chosen files or the Inbox's.
    TakeWrite(Vec<Text>),
    /// A file copied into the Inbox: the session's answer, carrying the batch that asked.
    Put {
        ask: Ask,
        /// The person ticked the file themselves.
        own: bool,
        /// The file's length, for marking it the same as the stick's.
        size: u64,
        kept: Option<Kept>,
    },
    /// An Outbox file's removal after it was written, or the Inbox's after a secret was
    /// refused: the owner's answer.
    Marked,
    /// A file was deleted from `stick` (zeroing's answer): it is no longer chosen to copy.
    Deleted {
        stick: StickId,
        name: Text,
    },
    /// Secret files left on `stick` (labelled `label`) by what was read from it: they join its
    /// notice, which says which secrets are still on it.
    Unprotected {
        stick: StickId,
        label: Text,
        names: Vec<Text>,
    },
    /// A line zeroing said of a delete or a zeroing, for the log.
    #[withheld]
    Said(Logged),
}

/// What the Inbox did with a file the visit put there.
#[derive(Public, PartialEq, Eq)]
pub struct Kept {
    pub file: FileId,
    /// The name it has in the Inbox: another when the Inbox held a different file of its name.
    pub name: Text,
    /// Not a file the Inbox listed already.
    pub new: bool,
}

/// What a write came to, as the person is told.
#[derive(Public, PartialEq, Eq)]
pub enum Wrote {
    /// Written under this name.
    As(Text),
    /// The name is taken on the stick by this file, whose hash is known when it could be read.
    Taken {
        on_stick: Text,
        sha: Sha256,
    },
    Failed(crate::state::Why),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Ask for a scan.
    Scan(ScanFor),
    /// Files opens on the stick's visit.
    Show,
    /// A stick arrived while the process holds something a lock loses: the Lock card is what
    /// Files draws, and Import is not offered.
    LockFirst,
    /// The last stick went: what was pressed with it in carries on.
    Pulled,
    /// Lock: the Lock card's and the Write out sheet's button. The parent asks the lock.
    Lock,
    /// Delete files: the Delete sheet opens on this stick, nothing ticked.
    DeleteFiles(StickId),
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A pill of Faraday Demo's strip.
    Pill(u8),
    /// Tick or untick the stick's file in this row.
    In(u16),
    /// Tick or untick the Outbox's file in this row.
    Out(u16),
    /// Copy the ticked stick files into the Inbox.
    Copy,
    /// Write the ticked files to the stick.
    Write,
    /// Already on the stick: Replace.
    Replace,
    /// Already on the stick: Keep both.
    KeepBoth,
    /// The name is taken: Overwrite, held.
    Overwrite,
    /// The name is taken: Beside.
    Beside,
    /// Cancel the sheet that asks.
    Cancel,
    /// Show this stick, by its place in the listing.
    Stick(u8),
    /// A small panel's tab: the stick's (true), or In Faraday's.
    Tab(bool),
    /// Select all of In Faraday, or unselect it when every one is selected.
    OutAll,
    /// Tick or untick the Inbox's file in this row.
    Inbox(u16),
    /// Unselect every file of the stick.
    InAll,
    /// Lock, from the Lock card or the Write out sheet.
    Lock,
    /// **Delete files** of the stick shown, drawn on its card while it is usable.
    DeleteFiles,
}
