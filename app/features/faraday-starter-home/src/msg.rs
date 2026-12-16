use faraday_kernel::{Message, Public};
use faraday_port::Text;
use faraday_present::Pressed;

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the page's controls.
    Press(Press),
    /// BitLocker is on on the system drive as Windows reads it (§6.2): the BitLocker row's state,
    /// which the Start feature reads and the composite passes on.
    BitLockerOn(bool),
    /// The computer check asked again was answered.
    CheckedAgain,
    /// The person confirmed on the Start page that they have the rescue disk or password.
    Rescued,
    /// An item of concern let through until the app is closed (§3.1a), by id: the composite
    /// passes on Start's let-through, so Home's holds read as Start's do.
    LetThrough(Text),
    /// The Faraday stick's boot partition against the release, as Make's stick card judges it
    /// (§10.4): the composite passes it on, and Make a Faraday stick's row says it.
    Boot(Option<crate::checks::BootLine>),
    /// The restart from the stick did not happen: the card offers the firmware restart.
    StickRestartFailed,
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// Where a restart button goes (§3.1, §7.3).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum RestartTo {
    /// The firmware's settings.
    Firmware,
    /// The attached Faraday stick.
    Stick,
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Open Make a Faraday stick (§3.2).
    Make,
    /// Open Start this computer from the stick (§3.4).
    Start,
    /// Open Start this computer from the stick at its step back to Secure Boot on (§3.4, step 4).
    SecureBootBack,
    /// Ask to restart: the Start feature's sheet asks once first.
    Restart(RestartTo),
    /// Open Appearance.
    Appearance,
    /// Open About.
    About,
    /// Update the installed Faraday (§3.5).
    Update,
    /// Remove the Faraday stick boot entry (§3.1c).
    RemoveEntry,
    /// Open Faraday Demo in this window (F126).
    Demo,
    /// Continue anyway on this item of concern: the Let through sheet asks once (§3.1a).
    LetThroughAsk(Text),
    /// Open the start guide of this id (`screens-that-record`).
    Guide(Text),
    /// The person confirmed on Home that they have the rescue disk or password: the Start page
    /// is told.
    Rescued,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The This computer card's one primary button.
    Card,
    /// A row of the checklist.
    Item(Item),
    /// I have its rescue disk or password (§6.4).
    Rescue,
    /// The Appearance row of the Settings group.
    Appearance,
    /// The About row of the Settings group.
    About,
    /// Update, on the Update the installed Faraday card.
    Update,
    /// Remove the boot entry, on its card.
    RemoveEntry,
    /// Open Faraday Demo, on its card.
    Demo,
    /// Continue anyway, on the line of a TV or a KVM switch that holds the restart (§3.1a).
    ContinueAnyway(Text),
    /// Check again, under what holds the restart: the computer is checked again.
    CheckAgain,
    /// The link to the guide of screens and devices that can record.
    Guide(Text),
}

/// A checklist item, as its row's press names it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Item {
    /// Make a Faraday stick.
    MakeStick,
    /// Start this computer from the stick.
    Start,
    /// Turn Secure Boot back on.
    SecureBootOn,
}
