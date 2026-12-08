use faraday_kernel::session::NoRandomness;
use faraday_kernel::{FileId, Message, Public};
use faraday_keys::Refusal as KeysRefusal;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::Pressed;

use crate::make::{Built, MakeRefusal};
use crate::state::Subject;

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
    /// The sheet over an open vault's Secure Boot record, as the record's page opens it. `waits`
    /// is whether the key waits for its backup.
    Open(Subject, bool),
    /// The backup flow's word: the key waits for its backup, or no longer does.
    Waits(bool),
    /// The sheet goes down (the page is left, or another record is chosen).
    Close,
    /// Make an owner's keys for the backup flow's Make. `by` is the flow's own mark, which the
    /// answer carries back. The owner is as typed.
    Make {
        /// The flow's own mark for the ask.
        by: u32,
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
    Made(u32, Box<Result<Built, MakeRefusal>>),
    /// The key waits for its backup: open its backup flow (`main`'s `flow_resume_selected`).
    BackUp,
    /// The time is not yet asked: open Set the time over the page, and the person presses again.
    SetTime,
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
    /// Back to the vault: the sheet goes down.
    Close,
}
