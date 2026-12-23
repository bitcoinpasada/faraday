use faraday_kernel::settings::Choice;
use faraday_kernel::{AnyChange, ChangeId, Message};
use faraday_port::storage::StickId;
use faraday_present::Pressed;

use crate::clock::Focus;
use crate::kept::ModeAsked;
use crate::rows::Part;

/// The messages of the settings page.
#[derive(Message)]
#[expect(
    clippy::large_enum_variant,
    reason = "the enum carries the domain's real types, which differ in size; a value is moved once"
)]
pub enum Msg {
    /// A press on the page.
    Press(Press),
    /// The boot stick's settings file, read: its bytes, or `None` when it could not be.
    Read(StickId, Option<Vec<u8>>),
    /// The stick visit wrote the settings file over the boot stick's: the boot stick holds the
    /// settings as they are (`main`'s `settings_on_stick_known`).
    OnStick,
    /// Run again ran the self-test, queued behind its `Out::SelfTest`: the snackbar says how it
    /// ended, so a press shows it did something even where the line above says what it said.
    SelfTested,
    /// A character typed in Set the time's fields (06 §4.3), as `Press::TimeKey` brings it.
    Typed(char),
    /// Backspace in Set the time's fields.
    Erase,
    /// Tab in Set the time's fields: the other field.
    Tab,
    /// Enter in Set the time's fields: Set, when a real date and time are typed.
    Enter,
    /// Escape on Set the time: the list of zones closes, else Back.
    Escape,
    /// An empty session moves (`Top::ModeMove`, 05 §1.1): this mode (`Mode::index`) is the one the
    /// next build starts in, with no Lock sheet.
    Moved(u8),
    /// A search found this card: Settings opens at it (a compact window opens it alone; from
    /// medium up the tile scrolls to it and focuses it).
    Found(Part),
    /// The answer to a change this owner was given.
    #[withheld]
    Given(ChangeId, AnyChange),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        use faraday_port::event::Key;
        match press {
            Press::TimeKey(t) => match t.key {
                Key::Char(c) => Msg::Typed(c),
                Key::Backspace => Msg::Erase,
                Key::Tab => Msg::Tab,
                Key::Enter => Msg::Enter,
                _ => Msg::Press(Press::TimeKey(t)),
            },
            press => Msg::Press(press),
        }
    }
}

pub use faraday_kernel::Top as Out;

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A row of the session pane, which the frame filled in: the session answers none, and so
    /// does the page.
    Session(faraday_present::SessionPress),
    /// A mode picked on the sheet; the lock's own question follows (`main`'s `mode_act`).
    Mode(ModeAsked),
    /// A mode picked on Settings' Mode card: the Lock sheet asks at once (`Mode`, then
    /// `ModeLock`).
    ModeAsk(ModeAsked),
    /// The mode change is not made: nothing is asked any more.
    ModeCancel,
    /// Lock and use the mode asked for: a lock that keeps nothing but the mode.
    ModeLock,
    /// A choice of the Settings page: appearance, idle times, scale, rotation, what is remembered.
    Choose(Choice),
    /// Open one of Settings' cards from the list of them on a compact window.
    OpenCard(Part),
    /// The compact list's Mode row: the mode sheet, the frame's (the product routes it).
    ModeSheet,
    /// Close the open card: the list again, where it was scrolled.
    CloseCard,
    /// Open Set the time from Settings.
    OpenSetTime,
    /// Set the time's Back: Settings again.
    SetTimeBack,
    /// Set: the time typed becomes the offset. Needs a zone and a real date and time.
    Set,
    /// Keep this time: the clock counts as checked, no offset.
    Keep,
    /// A field of Set the time takes the typing.
    Focus(Focus),
    /// A key typed in Set the time's date or time, from the route the runtime sends keys through
    /// (04 §12.6.7).
    TimeKey(faraday_port::event::Typed),
    /// Show or hide the list of zones.
    ZoneList(bool),
    /// Move the zone by this many minutes (a quarter hour either way).
    ZoneStep(i16),
    /// Choose the zone this many minutes east of UTC from the list.
    Zone(i16),
    /// Run the self-test again.
    SelfTest,
    /// Lock, which asks first where something would be lost: the power feature's (the product
    /// routes it).
    Lock,
    /// Power off or Quit: the power feature's Power sheet (the product routes it).
    PowerAsk,
    /// Remove every key, which asks first where a key would be lost: the power feature's (the
    /// product routes it).
    RemoveEvery,
}
