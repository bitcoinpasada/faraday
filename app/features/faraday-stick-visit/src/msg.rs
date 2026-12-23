use faraday_kernel::{FileId, Message, Public, Ticket};
use faraday_port::Failure;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, Typed};
use faraday_port::storage::{Codes, NameRefused, Sha256, StickId, Unrenamed};
use faraday_present::Pressed;
use faraday_text::Text;

use crate::state::{Ask, Logged, Origin, Send, Sent};

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
    /// A visit of the stick is asked for from a page: Files opens on it.
    Visit(Origin),
    /// The page the visit left for Files is Add a key, whichever way the visit began (its Import a
    /// key file, or a stick that came in over it): Import brings a key file, which loads at the
    /// pull, until Files is left.
    ForKey,
    /// A press that makes or loads a key was made with a stick in: the Pull sheet asks for every
    /// stick to be pulled, and once none is in the press carries on (`Out::Resume`). Cancel gives
    /// it up (FLOWS, "A stick in the way of New key opens the Pull sheet").
    Pull,
    /// The camera is on, or went off: sent by the page that holds it. A stick that arrived while
    /// it was on is taken when it goes off.
    Camera(bool),
    /// A stick file's bytes, or why not.
    #[withheld]
    Read {
        /// What the read was asked for.
        ask: Ask,
        /// The file's bytes, or why they could not be read.
        bytes: Result<Bytes, Failure>,
    },
    /// A picture's bytes and the codes read in it, or why not.
    #[withheld]
    Codes {
        /// What the read was asked for.
        ask: Ask,
        /// The codes read in the picture, or why they could not be read.
        codes: Result<Codes, Failure>,
    },
    /// A key of the computer's keyboard while a stick file's new name is typed.
    #[withheld]
    Key(Key),
    /// The disk process answered a rename of a file on a stick.
    Renamed {
        /// The stick the file is on.
        stick: StickId,
        /// The file's name before.
        from: Text,
        /// The name asked.
        to: Text,
        /// Done, or why not.
        done: Result<(), Unrenamed>,
    },
    /// Files renamed a file For the stick: the write that takes it there says so.
    OutRenamed {
        /// Its name before.
        from: Text,
        /// Its name now.
        to: Text,
    },
    /// The disk process answered a naming of a stick.
    Named {
        /// The stick named.
        stick: StickId,
        /// The label asked, as FAT keeps it; empty for no name.
        label: Text,
        /// Done, or why not.
        done: Result<(), NameRefused>,
    },
    /// The disk process answered the hash the Details sheet asked under this ticket.
    Detailed {
        /// The ticket the hash was asked under.
        ticket: Ticket,
        /// The file's SHA-256, or why it was not read.
        sha: Result<Sha256, Failure>,
    },
    /// The hash of a stick file, or `None` when it could not be read.
    Hashed {
        /// What the hash was asked for.
        ask: Ask,
        /// The file's SHA-256, if it could be read.
        sha: Option<Sha256>,
    },
    /// The bytes of a file this feature asked the session for.
    #[withheld]
    Took {
        /// The file the bytes are of.
        send: Send,
        /// The file's bytes, if the owner still holds it.
        bytes: Option<Bytes>,
    },
    /// A write's answer.
    Wrote {
        /// The file written and the ask that wrote it.
        sent: Sent,
        /// What the write came to.
        how: Wrote,
    },
    /// The take-away's Write: these are the files its flow offers now; of them the ticked ones
    /// are written, never the settings file, other chosen files or the Inbox's.
    TakeWrite(Vec<Text>),
    /// Finish's Lock and write: these files of the Outbox are kept, by name and SHA-256, for the
    /// stick that is in, else for the one of identity `from`, and then the lock is asked. With
    /// neither, nothing is kept and the lock is asked all the same.
    LockWrite {
        /// The spend's results still in the Outbox.
        names: Vec<Text>,
        /// The stick the spend's PSBT came from.
        from: Option<Text>,
    },
    /// The sheet that asked for the lock went with no lock: the write kept for it is given up.
    NotLocked,
    /// A file copied into the Inbox: the session's answer, carrying the batch that asked.
    Put {
        /// The batch the copy belongs to.
        ask: Ask,
        /// The person ticked the file themselves.
        own: bool,
        /// Import and load asked for the file: it loads at the pull.
        load: bool,
        /// The file's length, for marking it the same as the stick's.
        size: u64,
        /// What was put: the stick's file, or what its picture's codes held.
        from: Putting,
        /// What the Inbox did with the file, if it took it.
        kept: Option<Kept>,
    },
    /// An Outbox file's removal after it was written, or the Inbox's after a secret was
    /// refused: the owner's answer.
    Marked,
    /// A file was deleted from `stick` (zeroing's answer): it is no longer chosen to copy.
    Deleted {
        /// The stick the file was on.
        stick: StickId,
        /// The file's name.
        name: Text,
    },
    /// Secret files left on `stick` (labelled `label`) by what was read from it: they join its
    /// notice, which says which secrets are still on it.
    Unprotected {
        /// The stick the files are on.
        stick: StickId,
        /// The stick's label.
        label: Text,
        /// The names of the secret files.
        names: Vec<Text>,
    },
    /// A line zeroing said of a delete or a zeroing, for the log.
    #[withheld]
    Said(Logged),
    /// The settings file's whole text, the parent's answer to `Out::Settings` (the settings owner
    /// holds it as a function of the person's choices): written to the stick the last Write asked
    /// for, once, and only while that Write waits for it.
    Settings(Text),
    /// The disk process answered the settings file's write.
    SettingsWritten {
        /// The write that asked: its ticket, the stick and the file's name.
        ask: Ask,
        /// The SHA-256 of the text sent.
        sha: Sha256,
        /// What the write came to.
        how: Wrote,
    },
    /// The last stick went and what its pull loaded is counted: "Stick removed", with the keys
    /// that loaded once it was out (`main`'s `sticks_changed_removed`). Sent by the parent, which
    /// holds the loads the pull let go on.
    Removed {
        /// The keys the pull loaded.
        keys: usize,
    },
}

/// What the visit put in the Inbox for a stick's file.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Putting {
    /// The file itself, as it came.
    File,
    /// A picture as it came, its codes read first: what they hold said whether it comes in.
    Picture,
    /// A picture's SeedQR, as its words.
    Words,
    /// What a picture's codes held, whole.
    Read,
}

/// What the Inbox did with a file the visit put there.
#[derive(Public, PartialEq, Eq)]
pub struct Kept {
    /// The file in the Inbox.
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
        /// The name of the file on the stick.
        on_stick: Text,
        /// That file's SHA-256, when it could be read.
        sha: Option<Sha256>,
    },
    /// The write failed for this reason.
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
    /// A file was written to the stick under this name: a file the boot import lists there by it
    /// is another now.
    Wrote(StickId, Text),
    /// Files opens on the stick's visit.
    Show,
    /// Files opens on the visit a page's button asked for: the parent goes back to that page,
    /// whichever it is, once the stick is pulled (`main`'s `VisitFrom`).
    Asked,
    /// A stick arrived while the process holds something a lock loses: the Lock card is what
    /// Files draws, and Import is not offered.
    LockFirst,
    /// The last stick went: what was pressed with it in carries on, and the Inbox files Import
    /// and load brought from it load now.
    Pulled {
        /// The files to load.
        load: Vec<FileId>,
        /// The visit was Add a key's: the first key that loads goes where Add a key's would.
        for_key: bool,
    },
    /// Lock: the Lock card's and the Write out sheet's button. The parent asks the lock.
    Lock,
    /// The Pull sheet stood when the last stick went: the press it waited for carries on, and the
    /// parent that kept it sends it again.
    Resume,
    /// The Pull sheet was cancelled: the press it waited for is given up, and the parent drops
    /// it.
    PullGivenUp,
    /// Import and sign: the one PSBT it copied is in the Inbox as this file, and the parent opens
    /// Sign a transaction's review on it (`main`'s `VisitCopyAndSign`).
    /// With it, the identity of the stick it came from, for the spend's Lock and write.
    Sign(FileId, Text),
    /// The end card's Sign another: Files, where the next transaction is.
    Files,
    /// The end card's Power off, asked first.
    PowerOff,
    /// The Inbox files Import and load brought, kept at the pull because the self-test had not
    /// passed: keys may load now, and the parent loads them as it loads what a pull hands on,
    /// with no "Stick removed" (the stick went before).
    Load(Vec<FileId>),
    /// Write with the settings file's row ticked: the parent answers with the settings file's
    /// text (`Msg::Settings`).
    Settings,
    /// The settings file was written over the boot stick's: the boot stick holds the settings as
    /// they are, so the settings owner's row for the file goes (`main`'s `settings_on_stick_known`).
    SettingsWritten,
    /// Delete files: the Delete sheet opens on this stick with these files ticked (none from
    /// the card's Delete files, the one file from its menu's Delete from the stick).
    DeleteFiles(StickId, Vec<Text>),
    /// The ⋮ of a file In Faraday: the parent opens that file's own menu.
    FileMenu(FileId),
    /// The button of a file In Faraday: the parent does what the file's own menu offers first.
    FileFirst(FileId),
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A pill of Faraday Demo's strip.
    Pill(u8),
    /// Tick or untick this file of this stick. A press that acts on a stick names it, and its
    /// file: another may be shown, or the listing be another, than when the press was drawn.
    In(StickId, Text),
    /// Tick or untick this file of the Outbox.
    Out(FileId),
    /// Copy the ticked files of this stick into the Inbox.
    Copy(StickId),
    /// Import and load: copy the ticked stick files into the Inbox, and load the keys and wallets
    /// among them once the stick is pulled (`main`'s `VisitCopyAndLoad`). With one PSBT alone
    /// ticked it is Import and sign: that file is copied and its review opens once the Inbox
    /// holds it (`main`'s `VisitCopyAndSign`, drawn in Import and load's place).
    CopyLoad(StickId),
    /// Write the ticked files to this stick.
    Write(StickId),
    /// Already on the stick: Replace, on the stick the sheet asks about.
    Replace(StickId),
    /// Already on the stick: Keep both, on the stick the sheet asks about.
    KeepBoth(StickId),
    /// The name is taken on this stick: Overwrite with this file, held.
    Overwrite(StickId, FileId),
    /// The name is taken on this stick: this file Beside.
    Beside(StickId, FileId),
    /// Cancel the sheet that asks.
    Cancel,
    /// Load a picture's code as a key: it comes in as its words.
    LoadText,
    /// Leave a picture's code as a file: nothing is loaded.
    LeaveText,
    /// Show this stick.
    Stick(StickId),
    /// Select all of In Faraday, or unselect it when every one is selected.
    OutAll,
    /// Tick or untick the settings file's row, which stands while a choice differs from the boot
    /// stick's file: Write then writes the settings file too (`main`'s `VisitSettings`).
    Settings,
    /// Tick or untick this file of the Inbox.
    Inbox(FileId),
    /// Unselect every file of this stick.
    InAll(StickId),
    /// Lock, from the Lock card, the Write out sheet or the end card.
    Lock,
    /// The end card's Sign another.
    SignAnother,
    /// The end card's Power off.
    PowerOff,
    /// **Delete files** of this stick, drawn on its card while it is usable.
    DeleteFiles(StickId),
    /// **Delete unprotected secrets** of this stick, under the notice that names them: the Delete
    /// sheet with those files ticked.
    DeleteUnprotected(StickId),
    /// The ⋮ of a file In Faraday (F54): that file's menu, which the parent holds.
    FileMenu(FileId),
    /// The button of a file In Faraday, which the parent fills in ([`crate::Model::fill_buttons`]).
    FileFirst(FileId),
    /// The ⋮ of this stick's file in this row, with the file's name (F54; F328 point 9: a ⋮ whose
    /// place the listing has since given another file opens nothing).
    Menu(StickId, u16, Text),
    /// The menu's **Delete from the stick**: the Delete sheet with that file alone ticked.
    DeleteOne,
    /// The menu's **Rename**: the popup opens on the file's name before its extension.
    Rename,
    /// The Rename popup's field, pressed.
    RenameField,
    /// A press on the Rename popup's name: the caret goes where it landed (the text-field part's
    /// own press).
    RenameName(faraday_text_field::Press),
    /// A key typed while the Rename popup is up.
    RenameKey(Typed),
    /// The Rename popup's **Rename**: the disk process is asked to rename the file.
    RenameGo,
    /// **Rename stick**: the popup for this stick's own name opens.
    StickName(StickId),
    /// The stick name popup's field, pressed.
    StickNameField,
    /// A key typed while the stick name popup is up.
    StickNameKey(Typed),
    /// The stick name popup's **Rename**: the disk process is asked to name the stick.
    StickNameGo,
    /// The menu's **Details**: the file's size and SHA-256, hashed by the disk process.
    Details,
}
