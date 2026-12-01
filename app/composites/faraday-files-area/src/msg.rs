use faraday_kernel::{FileId, Gate, Message, ScanFor, Ticket};
use faraday_port::event::Key;
use faraday_present::Pressed;
use faraday_text::Text;

#[derive(Message)]
pub enum Msg {
    BootImport(faraday_boot_import::Msg),
    StickVisit(faraday_stick_visit::Msg),
    Zeroing(faraday_zeroing::Msg),
    /// A press on a child's page or the Files page, as it is drawn: `From<Press>` makes the
    /// message the press means.
    Press(Press),
    /// A press on the Files page itself.
    File(FilesPress),
    /// A key of the computer's keyboard while a new name is typed.
    #[withheld]
    Key(Key),
    /// The session answered the rename the ticket asked: done, or why not in the words a screen
    /// shows. An answer of another ticket, or for a sheet no longer open, is dropped.
    Renamed(Ticket, Result<(), Text>),
    /// The session answered a remove: why not, in words, when it did not.
    Removed(Result<(), Text>),
}

impl From<Press> for Msg {
    /// A child whose page presses nothing has no press to route (`match p {}`).
    fn from(press: Press) -> Msg {
        match press {
            Press::Files(p) => Msg::File(p),
            Press::BootImport(p) => Msg::BootImport(p.into()),
            Press::StickVisit(p) => Msg::StickVisit(p.into()),
            Press::Zeroing(p) => Msg::Zeroing(p.into()),
        }
    }
}

/// What the composite tells its parent.
#[derive(Message)]
pub enum Out {
    Scan(ScanFor),
    Reveal(Gate),
}

/// What a press on a child's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    Files(FilesPress),
    BootImport(faraday_boot_import::Press),
    StickVisit(faraday_stick_visit::Press),
    Zeroing(faraday_zeroing::Press),
}

/// What a press on the Files page itself sends: a file is named by its handle, never by its place
/// in a list (`main`'s menu acted on a place and refused when the file there was another).
#[derive(Clone, PartialEq, Pressed)]
pub enum FilesPress {
    /// A file row's menu opened.
    Menu(FileId),
    /// The menu, the Rename popup or the Details sheet closed with nothing done.
    Close,
    /// **Rename**, of a file waiting for the stick.
    Rename(FileId),
    /// The Rename popup's field, pressed.
    Field,
    /// The Rename popup's **Rename**.
    RenameGo,
    /// **Details**.
    Details(FileId),
    /// **Remove**: the file leaves its list.
    Remove(FileId),
}
