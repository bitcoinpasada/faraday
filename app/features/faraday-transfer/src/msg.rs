use faraday_kernel::{Message, Plain, Ticket};
use faraday_port::Failure;
use faraday_port::bytes::Bytes;
use faraday_port::event::Typed;
use faraday_present::Pressed;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::state::Taken;

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
    /// The Send text field's own message: a press on it, a key or what the last frame drew.
    /// Withheld: it carries typed text.
    #[withheld]
    Field(faraday_text_field::Msg),
    /// A key typed in the Send text field, as its route sends it. Withheld: it is typed text.
    #[withheld]
    Typed(Typed),
    /// The clipboard's text, asked for by Paste, with the ask's ticket. Withheld: it is what the
    /// person copied.
    #[withheld]
    Pasted(Ticket, Result<SecretText, Failure>),
    /// The computer's answer to Open folder: whether the folder opened.
    Opened(bool),
    /// The computer's answer to the read of the file at this path for Send: its bytes, or why not.
    /// Withheld: a file may hold a secret.
    #[withheld]
    Read(Text, Result<Bytes, Failure>),
    /// A file dropped on the window, by its path and size: Send shows it as codes.
    Dropped(Text, u64),
    /// One whole file Receive's scan read, its parts together. Withheld: it may hold a secret.
    #[withheld]
    Received(faraday_scan_part::Whole),
    /// The computer's answer to the save of this file: where it went, or why not.
    Saved(Taken, Result<Text, Failure>),
    /// The hold to save the received secret was held to its end: the file is saved.
    Held,
    /// The received secret's sheet was put away without the hold: the file is dropped, wiped.
    Declined,
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        match press {
            Press::Field(p) => Msg::Field(faraday_text_field::Msg::Press(p)),
            Press::Typing(typed) => Msg::Typed(typed),
            other => Msg::Press(other),
        }
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// The file read for Send, to show as codes on the Qr sheet: its name, what the codes hold,
    /// and whether whoever scans them can use it. Withheld: it may be a secret.
    #[withheld]
    Show {
        /// The file's name, the sheet's title.
        name: Text,
        /// What the codes hold.
        source: faraday_qr::send::Source,
        /// The file holds a secret.
        secret: bool,
    },
    /// The text of Send text, to show as codes on the Qr sheet. Withheld: it is what the person
    /// typed.
    #[withheld]
    ShowText(Text),
    /// Receive: the camera reads the device's codes until Cancel.
    Receive,
    /// Receive says under the camera's picture what it did with the file it took.
    Said(faraday_scan_part::Receive),
    /// A received file holds a secret: it waits for **Hold to save without encryption**.
    Hold(Plain),
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The Send text field's box: typing goes to it.
    Field(faraday_text_field::Press),
    /// A key typed in the Send text field, as the field's route sends it.
    Typing(Typed),
    /// Paste: the clipboard's text goes into the field.
    Paste,
    /// Clear: the text goes, and its code with it.
    Clear,
    /// Show as QR: the text as codes on the Qr sheet.
    Show,
    /// Open folder: the Downloads folder Send lists, on the computer.
    OpenFolder,
    /// The nth file of the Downloads list is shown as codes.
    Send(usize),
    /// Receive: the camera reads the device's codes and each whole file is saved in Downloads.
    Receive,
}
