//! Events in: `Event` and every unasked fact (02 §3).

use alloc::vec::Vec;
use core::fmt;

use faraday_text::Text;

use crate::ask::{Answer, AskId};
use crate::bytes::Bytes;
use crate::camera::{self, CameraFrame, CameraInfo, QrSeen};
use crate::devices::{Edid, InputId, UsbDevice};
use crate::storage::{BootMedium, Carry, StickId, StickInfo};
use crate::system::{Computer, Concern, DevImage, Disk, Installed, WriteStage};
use crate::values::{Display, Medium, Point};

/// `Event` and `Answer` are neither `Clone` nor `Public` (02 §6).
#[expect(
    clippy::large_enum_variant,
    reason = "the port's enums carry the domain's real types, which differ in size; a value is moved once through the queue"
)]
pub enum Event {
    /// First, exactly once per process. Nothing else comes before it.
    Start(Start),
    /// The display changed: a resize, a turn, a preview size, a new screen.
    Display(Display),
    /// Monotonic and wall time, at each tick.
    Time(Time),
    /// The person's input.
    Input(Input),
    /// What the adapter knows of sticks.
    Sticks(SticksFact),
    /// What the adapter knows of devices.
    Devices(DevicesFact),
    /// What the camera reports.
    Camera(CameraFact),
    /// What the desktop computer reports.
    Host(HostFact),
    /// What the Starter's operating system reports.
    System(SystemFact),
    /// The person closed the window (desktop roots only).
    CloseAsked,
    /// The answer to an ask, under the ask's id.
    Answer(AskId, Answer),
}

/// The variant names of an `Event`, which the runtime logs (P15).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EventKind {
    /// Start event.
    Start,
    /// Display event.
    Display,
    /// Time event.
    Time,
    /// Input event.
    Input,
    /// Sticks event.
    Sticks,
    /// Devices event.
    Devices,
    /// Camera event.
    Camera,
    /// Host event.
    Host,
    /// System event.
    System,
    /// Close-asked event.
    CloseAsked,
    /// Answer event.
    Answer,
}

impl Event {
    /// The kind of this event, without its payload.
    pub fn kind(&self) -> EventKind {
        match self {
            Event::Start(_) => EventKind::Start,
            Event::Display(_) => EventKind::Display,
            Event::Time(_) => EventKind::Time,
            Event::Input(_) => EventKind::Input,
            Event::Sticks(_) => EventKind::Sticks,
            Event::Devices(_) => EventKind::Devices,
            Event::Camera(_) => EventKind::Camera,
            Event::Host(_) => EventKind::Host,
            Event::System(_) => EventKind::System,
            Event::CloseAsked => EventKind::CloseAsked,
            Event::Answer(..) => EventKind::Answer,
        }
    }
}

impl fmt::Debug for Event {
    /// The kind, and an answer's id and kind. Never the payload: a typed key is part of a
    /// passphrase (P15, P16).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Event::Answer(id, answer) => write!(f, "Event::Answer({id:?}, {answer:?})"),
            other => write!(f, "Event::{:?}", other.kind()),
        }
    }
}

/// What the adapter knows when the process starts.
pub struct Start {
    /// The display at start.
    pub display: Display,
    /// The removable medium the app runs from.
    pub medium: Medium,
    /// What the adapters carry.
    pub abilities: Abilities,
    /// The computer's make and size.
    pub machine: Machine,
    /// The clocks at start.
    pub time: Time,
    /// What the previous process kept for this one; moved in, once.
    pub carried: Option<Carry>,
    /// The Starter's own settings text, stored unread.
    pub settings: Option<Text>,
    /// The computer's light or dark scheme, where the adapter reads one.
    pub scheme: Option<Scheme>,
    /// The stick adapter's read of the kernel's mount list: the device's root is mounted
    /// read-only. `None` off the device.
    pub root_read_only: Option<bool>,
}

/// What this product's adapters carry. The app offers a control only where its effect is
/// carried (a Paste button only with a clipboard).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Abilities {
    /// Reading the clipboard.
    pub clipboard: bool,
    /// Printing a PDF.
    pub print: bool,
    /// Downloads, a dropped file, saving a received file.
    pub host_files: bool,
    /// Opening a folder, a file or the one fixed address.
    pub opens: bool,
    /// Whether a camera can be opened.
    pub camera: bool,
    /// False for folders standing for sticks.
    pub names_sticks: bool,
    /// The device: new input devices wait (F153).
    pub holds_back_input: bool,
    /// Restarting the computer.
    pub restart_computer: bool,
    /// Moving the window by its own regions.
    pub moves_window: bool,
    /// The Starter's operating-system asks.
    pub system: bool,
    /// The device: a lock ends the process.
    pub lock_ends_process: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// What the computer says it is.
pub struct Machine {
    /// The computer's maker.
    pub maker: Option<Text>,
    /// The product name.
    pub product: Option<Text>,
    /// The product family.
    pub family: Option<Text>,
    /// The chassis type from the firmware.
    pub chassis: Option<u8>,
    /// The CPU's hypervisor flag.
    pub hypervisor: bool,
    /// The first 128 bytes, as read.
    pub screen: Option<Edid>,
    /// From the firmware's boot parameters.
    pub secure_boot: SecureBootAtStart,
    /// Memory in MiB.
    pub memory_total_mib: Option<u32>,
    /// The CPU core count.
    pub cores: u16,
}

/// Whether the stick started with Secure Boot on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SecureBootAtStart {
    #[default]
    /// The firmware does not say.
    Unknown,
    /// Secure Boot was off.
    Off,
    /// Secure Boot was on.
    On,
}

/// The computer's light or dark scheme. `Start::scheme` is `None` where the setting says
/// neither or cannot be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    /// The light scheme.
    Light,
    /// The dark scheme.
    Dark,
}

/// `now_ms` is monotonic from the adapter's start; `unix_secs` is the computer's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Time {
    /// Milliseconds since the adapter started.
    pub now_ms: u64,
    /// The computer's clock in Unix seconds.
    pub unix_secs: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// What the person does at the device.
pub enum Input {
    /// A finger, or the left button.
    Touch {
        /// Where the contact is.
        at: Point,
        /// Which part of the contact this is.
        phase: TouchPhase,
    },
    /// `None`: the pointer left.
    Hover(Option<Point>),
    /// A trackpad, in whole pixels; `dx` is the sideways part, 0 where the device has none.
    Scroll {
        /// Where the pointer is.
        at: Point,
        /// How many pixels it scrolled sideways.
        dx: i16,
        /// How many pixels it scrolled.
        dy: i16,
    },
    /// A trackpad scroll ended.
    ScrollEnd {
        /// Where the pointer is.
        at: Point,
    },
    /// 48 px a notch; `dx` is the sideways part (Shift with the wheel, a tilt wheel), 0 where
    /// the device has none.
    Wheel {
        /// Where the pointer is.
        at: Point,
        /// How many pixels the wheel scrolled sideways.
        dx: i16,
        /// How many pixels the wheel scrolled.
        dy: i16,
    },
    /// A key went down.
    Key(Key),
    /// A key came up.
    KeyUp(Key),
    /// The shift key changed.
    Shift {
        /// Whether shift is held.
        held: bool,
    },
    /// The back button.
    Back,
    /// The forward button.
    Forward,
    /// The window gained or lost focus.
    Focus(bool),
}

/// Phase of a touch (or mouse) contact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    /// The contact began.
    Down,
    /// The contact moved.
    Move,
    /// The contact ended.
    Up,
}

/// Where a typed key came from: the person's keyboard, or the on-screen keyboard. The route from
/// the root to the focused field sets it from the real source; no page does (04 §12.6.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyBy {
    /// A key of a keyboard the device holds.
    Hardware,
    /// A key of the on-screen keyboard.
    Screen,
}

/// A key on its way to the focused field, with where it came from. It can be a secret's
/// character, so its `Debug` shows nothing of it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Typed {
    /// The key.
    pub key: Key,
    /// Where it came from.
    pub by: KeyBy,
}

impl core::fmt::Debug for Typed {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Typed(..)")
    }
}

/// A physical keyboard key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// A typed character.
    Char(char),
    /// The Backspace key: deletes before the cursor.
    Backspace,
    /// The Delete key: deletes at the cursor.
    Delete,
    /// The Enter key: confirms or breaks the line.
    Enter,
    /// The Escape key: cancels or goes back.
    Escape,
    /// Up arrow.
    Up,
    /// Down arrow.
    Down,
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// The Tab key: moves focus to the next control.
    Tab,
    /// Shift and Tab.
    BackTab,
    /// The Home key: moves to the start.
    Home,
    /// The End key: moves to the end.
    End,
    /// The Page Up key: moves a page up.
    PageUp,
    /// The Page Down key: moves a page down.
    PageDown,
    /// The select-all shortcut.
    SelectAll,
    /// The paste shortcut.
    Paste,
    /// The help key (F1): opens the guide where the person is, as the ? on the bar does.
    Help,
}

/// What the adapter knows of sticks.
pub enum SticksFact {
    /// The kernel shows storage attached, listed or not.
    Attached(bool),
    /// Every stick present now, on start and on every change.
    Listed(Vec<StickInfo>),
    /// A stick the backup flow cannot use: not FAT32 as Faraday reads it, or read-only.
    Problem {
        /// The stick with the problem.
        stick: StickId,
        /// Whether the problem is that it is read-only.
        read_only: bool,
    },
    /// The medium the device booted from.
    BootMedium(BootMedium),
}

/// What the device check's watch looks at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Watched {
    /// The USB devices attached (`DevicesFact::Usb`).
    Usb,
    /// The screen's EDID (`DevicesFact::Screen`).
    Screen,
}

/// What the adapter knows of devices.
pub enum DevicesFact {
    /// The device check's view, while the app watches.
    Usb(Vec<UsbDevice>),
    /// The screen's EDID, if it could be read.
    Screen(Option<Edid>),
    /// The look at this source failed and the adapter cannot say what is there: the device
    /// check holds a "could not be checked" item until a `Usb` or `Screen` tells the source.
    /// Sent once per run of failed looks.
    Unread(Watched),
    /// The USB devices present when the start window closed.
    BootUsb(Vec<Text>),
    /// A new input device is waiting to be let in.
    NewInput {
        /// The device.
        id: InputId,
        /// The device's name.
        name: Text,
        /// Whether it is a keyboard.
        keyboard: bool,
        /// Whether it is a pointer.
        pointer: bool,
        /// Whether it is a touch device.
        touch: bool,
    },
    /// A held keyboard typed.
    Typed {
        /// The device.
        id: InputId,
        /// The character it typed.
        ch: char,
    },
    /// A held pointer tapped.
    Tapped {
        /// The device.
        id: InputId,
        /// Where it tapped.
        at: Point,
    },
    /// A held device was used.
    Used {
        /// The device.
        id: InputId,
    },
    /// A held device went away.
    Gone {
        /// The device.
        id: InputId,
    },
    /// The devices the person trusts.
    Trust {
        /// Whether a pointer is trusted.
        pointer: bool,
        /// Whether a keyboard is trusted.
        keyboard: bool,
    },
}

/// What the camera reports.
pub enum CameraFact {
    /// The cameras this adapter can open; sent before every answer to `camera::On`, and when
    /// the list changes.
    Listed(Vec<CameraInfo>),
    /// A running stream's frame, for the preview and New key's noise.
    /// A frame of a running stream.
    Frame {
        /// The camera stream this belongs to.
        stream: AskId,
        /// The frame the stream produced.
        frame: CameraFrame,
    },
    /// A code the adapter's scanner read in this stream.
    /// A code the scanner read.
    Code {
        /// The camera stream this belongs to.
        stream: AskId,
        /// The code's payload.
        bytes: Bytes,
    },
    /// What one scan pass saw.
    /// What a scan pass saw.
    Seen {
        /// The camera stream this belongs to.
        stream: AskId,
        /// What the pass saw.
        seen: QrSeen,
    },
    /// The stream ended without being asked to.
    /// The stream ended.
    Ended {
        /// The camera stream this belongs to.
        stream: AskId,
        /// Why it ended.
        why: camera::Failure,
    },
}

/// The desktop computer's facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostFact {
    /// Sent on change; the adapter rescans every 700 ms.
    Downloads {
        /// The Downloads folder.
        dir: Text,
        /// Its files by name and size.
        files: Vec<(Text, u64)>,
    },
    /// Whether a file hovers over the window.
    Hovered(bool),
    /// A file was dropped on the window.
    Dropped {
        /// The dropped file's path.
        path: Text,
        /// The dropped file's size in bytes.
        size: u64,
    },
    /// Whether a wireless display (Miracast) shows the screen; sent on change. The Starter
    /// holds its restart from the stick while it does (`docs/STARTER.md` §3.4).
    WirelessDisplay(bool),
    /// Whether the computer is used through a remote session (Windows' `SM_REMOTESESSION`);
    /// sent on change. The Starter holds its restart from the stick while it is.
    RemoteSession(bool),
}

/// The Starter's operating system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SystemFact {
    /// The computer's make and state.
    Computer(Computer),
    /// The disks the computer shows.
    Disks(Vec<Disk>),
    /// No tool to write a stick is available.
    NoWriter,
    /// The installed system, if one is found.
    Installed(Option<Installed>),
    /// The development image's state.
    DevImage(DevImage),
    /// The images the system asks for.
    ImagesWanted(Vec<Text>),
    /// Every 3 s.
    Concerns(Vec<Concern>),
    /// The other disk encryption found.
    OtherEncryption(Option<Text>),
    /// Whether the boot entry is present.
    BootEntry(bool),
    /// Of a stick being written.
    WriteProgress {
        /// The ask the write belongs to.
        ask: AskId,
        /// The stage the write is in.
        stage: WriteStage,
        /// Bytes written so far.
        done: u64,
        /// Bytes to write.
        total: u64,
    },
}
