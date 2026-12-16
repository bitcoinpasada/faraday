use faraday_kernel::session::NoRandomness;
use faraday_kernel::{FileId, Message, Public, Ticket};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;

use crate::make::{Built, MakeRefusal};
use crate::state::{Backup, Subject};

/// Which of an image's files a taking is of.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Part {
    /// The image file.
    Image,
    /// The checksums file.
    Sums,
    /// The signature file.
    Signature,
}

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the sheet's controls.
    Press(Press),
    /// The sheet over an open vault's Secure Boot record, as the record's page opens it, with
    /// how far the keys' backup is written where a backup flow made them.
    Open(Subject, Option<Backup>),
    /// The sheet goes down (the page is left, or another record is chosen).
    Close,
    /// The page under the sheet is left for another (Add randomness, Set the time, a stick's
    /// visit): the sheet goes off the screen with it, as it is.
    Away,
    /// The page under the sheet is shown again: the sheet is up again as it was left.
    Again,
    /// Make an owner's keys for the backup flow's Make. `by` is the flow's own mark, which the
    /// answer carries back. The owner is as typed.
    Make {
        /// The flow's own mark for the ask.
        by: Ticket,
        /// The owner as typed.
        owner: Text,
    },
    /// The session's randomness for a ticket's ask.
    #[withheld]
    Drew(u32, Result<Bytes, NoRandomness>),
    /// A file of the Inbox taken for a ticket's ask.
    #[withheld]
    Taken(u32, Part, Result<Bytes, KeysRefusal>),
    /// The keys made on the pool, for a ticket's ask.
    #[withheld]
    Made(u32, Box<Result<Built, MakeRefusal>>),
    /// A file put in the Outbox for a ticket's ask.
    #[withheld]
    Put(u32, Result<FileId, KeysRefusal>),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// The backup flow's Make came to this: the keys, or why none. Never printed.
    #[withheld]
    Made(Ticket, Box<Result<Built, MakeRefusal>>),
    /// The keys of this owner GUID wait for their backup: open the backup flow that made them
    /// (`main`'s `flow_resume_selected`).
    BackUp([u8; 16]),
    /// The time is not yet asked: open Set the time over the page, and the person presses again.
    SetTime,
    /// Add randomness was pressed: open its page, the sheet up again once the person is back.
    Randomness,
}

/// What a press on this feature's sheet sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Windows-compatible, or the owner's keys only.
    OwnOnly(bool),
    /// Hold for enrolment files.
    Enrol,
    /// Sign or check; the page's Back to the keys.
    Images,
    /// Sign an image of the Inbox: its release check, and the page to sign it.
    Pick(FileId),
    /// Hold to sign the image picked.
    Sign,
    /// Check an image's signature against this key.
    Check(FileId),
    /// The sign page's Back, to the images.
    Back,
    /// Back up first: the key's backup is not yet written.
    BackUp,
    /// Add randomness, on the row above a hold that draws the system's randomness.
    Randomness,
    /// Back to the vault: the sheet goes down.
    Close,
}
