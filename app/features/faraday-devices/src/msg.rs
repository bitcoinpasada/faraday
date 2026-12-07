use faraday_kernel::session::NoRandomness;
use faraday_kernel::{FrameSheet, Gate, Message};
use faraday_port::bytes::Bytes;
use faraday_port::devices::{Edid, UsbDevice};
use faraday_port::event::{DevicesFact, Watched};
use faraday_present::Pressed;
use faraday_text::Text;

use crate::inputs::Hit;

/// What the feature is told.
#[derive(Message)]
pub enum Msg {
    /// The press of a drawn hit on the page.
    Press(Press),
    /// A feature's press would show a secret: answered with `Out::Cleared` at once, or after
    /// the Devices sheet (06 §7).
    Reveal(Gate),
    /// The USB devices attached now.
    Usb(Vec<UsbDevice>),
    /// The screen's EDID as read now.
    Screen(Option<Edid>),
    /// The look at this source failed: what is there is not known until it is told.
    Unread(Watched),
    /// What was plugged in when the start window closed.
    BootUsb(Vec<Text>),
    /// A device the adapter holds back.
    NewInput {
        /// The device's id.
        id: u32,
        /// The device's name.
        name: Text,
        /// Whether it types.
        keyboard: bool,
        /// Whether it points.
        pointer: bool,
        /// Whether it is a touchscreen.
        touch: bool,
    },
    /// A key a held-back keyboard typed.
    #[withheld]
    Typed {
        /// The held-back keyboard's id.
        id: u32,
        /// The character typed.
        ch: char,
    },
    /// A held-back device pressed or touched. Where is the root's: it resolves the place
    /// against the frame's targets and sends `Hit` for a press that counts.
    Tapped {
        /// The held-back device's id.
        id: u32,
    },
    /// What a held-back device's press hit, once the root resolved it.
    Hit {
        /// The held-back device's id.
        id: u32,
        /// What the press hit.
        hit: Hit,
    },
    /// Whether the room the sheet has for its target holds the room the count of targets assumed
    /// ([`crate::assumed_room`]): a laid fact, a yes or no (04 V16). With `false`, or before any
    /// is sent, no target is drawn and the sheet says none fits.
    Room(bool),
    /// The last frame drew a target of the device whose sheet shows (`true`), or none (`false`):
    /// a laid fact, a yes or no (04 V16). A press beside counts only after a `true`.
    Aimed(bool),
    /// A held-back device acted.
    Used(u32),
    /// A held-back device was unplugged.
    Gone(u32),
    /// Whether trusted input can point, and whether it can type.
    Trust {
        /// Whether trusted input can point.
        pointer: bool,
        /// Whether trusted input can type.
        keyboard: bool,
    },
    /// The session's randomness for device `id`'s code and targets.
    #[withheld]
    Drawn {
        /// The device the randomness is for.
        id: u32,
        /// The random bytes, or the adapter's refusal.
        bytes: Result<Bytes, NoRandomness>,
    },
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

impl From<DevicesFact> for Msg {
    fn from(fact: DevicesFact) -> Msg {
        match fact {
            DevicesFact::Usb(d) => Msg::Usb(d),
            DevicesFact::Screen(e) => Msg::Screen(e),
            DevicesFact::Unread(w) => Msg::Unread(w),
            DevicesFact::BootUsb(n) => Msg::BootUsb(n),
            DevicesFact::NewInput {
                id,
                name,
                keyboard,
                pointer,
                touch,
            } => Msg::NewInput {
                id: id.0,
                name,
                keyboard,
                pointer,
                touch,
            },
            DevicesFact::Typed { id, ch } => Msg::Typed { id: id.0, ch },
            DevicesFact::Tapped { id, .. } => Msg::Tapped { id: id.0 },
            DevicesFact::Used { id } => Msg::Used(id.0),
            DevicesFact::Gone { id } => Msg::Gone(id.0),
            DevicesFact::Trust { pointer, keyboard } => Msg::Trust { pointer, keyboard },
        }
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// A frame sheet.
    Front(Option<FrameSheet>),
    /// A frame sheet of this feature is put away, by name: the stack may hold another over it.
    Away(FrameSheet),
    /// The press that would show a secret may go on (06 §7).
    Cleared(Gate),
    /// Something that can capture the screen arrived: every secret on show goes off it, as the
    /// idle warning's does.
    Hide,
    /// Power off (a virtual machine's sheet).
    PowerOff,
}

/// What a press on this feature's pages sends. No press is a target: a held device's press
/// arrives as a fact (`Msg::Hit`), never from a trusted device's hit.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Check again.
    Check,
    /// Continue anyway: the sheet asks.
    Continue,
    /// Hold to continue: lets every item through for this session.
    LetThrough,
    /// I understand.
    Understood,
    /// Cancel.
    Cancel,
    /// Power off.
    PowerOff,
    /// Ignore this device.
    Ignore(u32),
    /// Use this pointer.
    Use(u32),
    /// The × of the notice naming the keyboards held.
    CloseNotice,
    /// The × of the list of what was plugged in at start, or Back or Escape over it.
    CloseBootList,
}

/// What the feature tells the person in a toast.
#[derive(faraday_kernel::Public)]
pub enum Said {
    /// A pointer or touchscreen held until it is used.
    NewDeviceHeld(Text),
    /// A keyboard was let in: its name.
    KeyboardIn(Text),
    /// A pointer was let in: its name.
    PointerIn(Text),
    /// A keyboard and pointer was let in: its name.
    KeyboardPointerIn(Text),
    /// A touchscreen was let in: its name.
    TouchIn(Text),
    /// A keyboard kept out for the wrong code.
    WrongCode(Text),
    /// A pointer kept out for presses beside the target.
    WrongPresses(Text),
    /// A touchscreen kept out for taps beside the target.
    WrongTaps(Text),
    /// The door is closed: new devices of the kinds the session no longer asks about are
    /// ignored. `alone`: no input is trusted, so pointers are among them.
    Ignoring {
        /// Whether no input is trusted, so pointers are among those ignored.
        alone: bool,
    },
    /// Check again found them still attached.
    Still,
    /// The keyboards held, named by a notice that stays until a key is typed on a keyboard or its
    /// × is pressed (F202): it is shown by the frame, never as a toast.
    KeyboardsHeld(Vec<Text>),
}
