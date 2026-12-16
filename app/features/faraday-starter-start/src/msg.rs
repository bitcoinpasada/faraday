use faraday_kernel::{FrameSheet, Message, Public};
use faraday_port::Text;
use faraday_port::ask::Failure;
use faraday_port::system::{BitLocker, Reason, RecoveryKey};
use faraday_present::Pressed;

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
    /// What the window's adapter reports the screen is shared with.
    Shared {
        /// A wireless display shows the screen.
        wireless_display: bool,
        /// A remote session shows the screen.
        remote_session: bool,
    },
    /// Home's restart, or the page's: the Restart sheet asks once where the restart goes.
    Ask(RestartTo),
    /// Home's Continue anyway on an item of concern, or the page's: the Let through sheet asks
    /// once, naming the item (§3.1a).
    AskLetThrough(Text),
    /// The computer check asked again was answered.
    CheckedAgain,
    /// The Start page is shown: BitLocker is read again (§6.2).
    Opened,
    /// BitLocker on the system drive as Windows reads it.
    #[withheld]
    BitLocker(Option<BitLocker>),
    /// The BitLocker step ended: whether it was done, and the drive then, none where it could not
    /// be read.
    #[withheld]
    BitLockerDone(Result<(), Reason>, Option<BitLocker>),
    /// The system drive's recovery keys, for the sheet, or why they were not read.
    #[withheld]
    RecoveryKey(Result<Vec<RecoveryKey>, Reason>),
    /// The notes sheet was opened to print, or was not, and whether it carries the recovery key.
    #[withheld]
    Printed(bool, Result<Text, Failure>),
    /// The person confirmed on Home that they have the other encryption product's rescue disk or
    /// password: the page asks no more.
    Rescued,
    /// The restart's answer, for the restart it was asked of.
    #[withheld]
    Restarted(RestartTo, Result<(), Reason>),
}

/// Where a restart goes (§3.1, §7.3).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum RestartTo {
    /// The firmware's settings.
    Firmware,
    /// The attached Faraday stick.
    Stick,
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// A TV or KVM switch let through until the app is closed, by id: Home is told too.
    LetThrough(Text),
    /// The restart from the stick did not happen: Home offers its other way.
    RestartFailed,
    /// The Restart sheet comes up, or with `None` is put away (06 §4.4).
    Front(Option<FrameSheet>),
    /// A sheet goes away whatever is over it: the Let through sheet, when its item is gone, and
    /// the Restart sheet, when something holds the restart.
    TakeOut(FrameSheet),
    /// BitLocker is on, as last read: Home's check row and its holds read it.
    BitLockerOn(bool),
    /// Open the start guide of this id (`screens-that-record`, `boot-entry`).
    Guide(Text),
    /// The person confirmed on this page that they have the rescue disk or password: Home is told.
    Rescued,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Restart to choose a device, on the page: the Restart sheet asks first.
    Restart,
    /// Restart into the BIOS, the page's first step: the Restart sheet asks first.
    RestartFirmware,
    /// Print the sheet to take to the computer.
    Print,
    /// Include the BitLocker recovery key on the sheet, on or off.
    IncludeKey,
    /// Temporarily suspend BitLocker (§6.2).
    Suspend,
    /// Resume BitLocker.
    Resume,
    /// I have its rescue disk or password (§6.4).
    Rescue,
    /// Restart, on the sheet: the restart is asked of the computer.
    RestartNow,
    /// Cancel, on the sheet: it goes away and nothing restarts.
    CancelRestart,
    /// Read the holds again, dropping Continue anyway.
    CheckAgain,
    /// Let a wireless display or a remote session through: the one Continue anyway left.
    ContinueAnyway,
    /// Continue anyway, on a TV or KVM switch's line: the Let through sheet asks once.
    LetThroughAsk(Text),
    /// Hold to continue, on the Let through sheet: the item is let through until the app closes.
    LetThrough,
    /// Cancel, on the Let through sheet.
    CancelLetThrough,
    /// A link to a start guide, by its id.
    Guide(Text),
}
