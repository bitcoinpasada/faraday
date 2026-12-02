use faraday_kernel::Message;
use faraday_port::Failure;
use faraday_port::storage::{Room, StickId, Wiped, Zeroing};
use faraday_port::values::Medium;
use faraday_present::Pressed;
use faraday_text::Text;

/// What the Delete sheet deletes.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum What {
    /// The files ticked.
    Files,
    /// Every part of the files partition no file uses.
    Free,
    /// Every file, then all of the files partition.
    Whole,
}

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    Press(Press),
    /// Delete files, or the visit's notice of secret files, or the file menu's Delete, or the
    /// boot import's list: the sheet opens on `stick` with `chosen` ticked.
    Open {
        stick: StickId,
        chosen: Vec<Text>,
    },
    /// The files the boot import still reads, as it tells them whenever they change.
    Reading(Vec<(StickId, Text)>),
    /// The stick's space, for the sheet that asked (`ticket`).
    Space {
        ticket: u32,
        room: Result<Room, Failure>,
    },
    /// A file's delete, answered; `ticket` is the sheet's that asked.
    Wiped {
        ticket: u32,
        stick: StickId,
        name: Text,
        done: Result<Wiped, Failure>,
    },
    /// The partition was made empty, for the zeroing that asked (`ticket`).
    Emptied {
        ticket: u32,
        done: Result<(), Failure>,
    },
    /// A step of zeroing, answered, for the zeroing that asked (`ticket`).
    Step {
        ticket: u32,
        done: Result<Zeroing, Failure>,
    },
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// A file was deleted from `stick`: the backup flow forgets its copies, the boot import drops
    /// the name, the visit clears its chosen entry and its notice of it. `zeroed` is whether its
    /// bytes were overwritten first.
    Deleted {
        stick: StickId,
        name: Text,
        zeroed: bool,
    },
    /// The whole partition of `stick` was emptied, or may have been: the backup flow forgets the
    /// copies it wrote there, known by the label and the volume serial once the stick is gone.
    Emptied {
        stick: StickId,
        label: Text,
        serial: Option<u32>,
    },
    /// A line for the visit's log; `true` when it went well.
    Log(Said, bool),
}

/// What the feature tells in the visit's log.
#[derive(faraday_kernel::Public, PartialEq, Eq)]
pub enum Said {
    Deleted(Text),
    NameOnly(Text),
    NotDeleted(Text, Kind),
    FreeZeroed(Text),
    PartitionZeroed(Text),
    PartitionPasses(Text, u8),
    Stopped(u32),
    StoppedBy(u32, Why),
}

/// Why zeroing stopped.
#[derive(faraday_kernel::Public, PartialEq, Eq)]
pub enum Why {
    /// The stick went; the medium's noun names what was pulled.
    Pulled(Pulled),
    Failed(Kind),
}

/// The medium that was pulled: one variant for each `Medium`.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum Pulled {
    Stick,
    SdCard,
    Desktop,
}

impl From<Medium> for Pulled {
    fn from(medium: Medium) -> Pulled {
        match medium {
            Medium::Stick => Pulled::Stick,
            Medium::SdCard => Pulled::SdCard,
            Medium::Desktop => Pulled::Desktop,
        }
    }
}

impl From<Pulled> for Medium {
    fn from(pulled: Pulled) -> Medium {
        match pulled {
            Pulled::Stick => Medium::Stick,
            Pulled::SdCard => Medium::SdCard,
            Pulled::Desktop => Medium::Desktop,
        }
    }
}

/// A failure, one variant for each `Failure` with what it holds (the port's own is not `Public`).
#[derive(faraday_kernel::Public, PartialEq, Eq)]
pub enum Kind {
    Unsupported,
    Unavailable,
    Busy,
    Silent,
    Gone,
    TooLarge,
    NoRoom,
    ReadOnly,
    NotFat,
    Malformed,
    Empty,
    Declined,
    Adapter,
    LeftBehind(Text),
    /// The operating system's code.
    Os(i32),
}

impl From<&Failure> for Kind {
    fn from(failure: &Failure) -> Kind {
        match failure {
            Failure::Unsupported => Kind::Unsupported,
            Failure::Unavailable => Kind::Unavailable,
            Failure::Busy => Kind::Busy,
            Failure::Silent => Kind::Silent,
            Failure::Gone => Kind::Gone,
            Failure::TooLarge => Kind::TooLarge,
            Failure::NoRoom => Kind::NoRoom,
            Failure::ReadOnly => Kind::ReadOnly,
            Failure::NotFat => Kind::NotFat,
            Failure::Malformed => Kind::Malformed,
            Failure::Empty => Kind::Empty,
            Failure::Declined => Kind::Declined,
            Failure::Adapter => Kind::Adapter,
            Failure::LeftBehind(name) => Kind::LeftBehind(name.clone()),
            Failure::Os(code) => Kind::Os(code.0),
        }
    }
}

impl Kind {
    /// The failure this is, to word it.
    #[must_use]
    pub fn failure(&self) -> Failure {
        match self {
            Kind::Unsupported => Failure::Unsupported,
            Kind::Unavailable => Failure::Unavailable,
            Kind::Busy => Failure::Busy,
            Kind::Silent => Failure::Silent,
            Kind::Gone => Failure::Gone,
            Kind::TooLarge => Failure::TooLarge,
            Kind::NoRoom => Failure::NoRoom,
            Kind::ReadOnly => Failure::ReadOnly,
            Kind::NotFat => Failure::NotFat,
            Kind::Malformed => Failure::Malformed,
            Kind::Empty => Failure::Empty,
            Kind::Declined => Failure::Declined,
            Kind::Adapter => Failure::Adapter,
            Kind::LeftBehind(name) => Failure::LeftBehind(name.clone()),
            Kind::Os(code) => Failure::Os(faraday_port::ask::OsError(*code)),
        }
    }
}

/// What a press on this feature's sheets sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The file at this place of the stick's listing, ticked or unticked.
    Pick(usize),
    /// Chosen files.
    Files,
    /// The free space.
    Free,
    /// The whole partition.
    Whole,
    /// One pass or two, for the whole partition.
    Passes(u8),
    /// The sheet's button, tapped.
    Go,
    /// The sheet's button, held.
    Held,
    /// Cancel.
    Cancel,
    /// Stop, while zeroing.
    Stop,
}
