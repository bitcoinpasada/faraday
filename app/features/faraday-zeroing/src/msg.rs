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
    /// A press on one of the sheet's controls.
    Press(Press),
    /// Delete files, or the visit's notice of secret files, or the file menu's Delete, or the
    /// boot import's list: the sheet opens on `stick` with `chosen` ticked.
    Open {
        /// The stick the files are on.
        stick: StickId,
        /// The names of the files ticked.
        chosen: Vec<Text>,
    },
    /// The files the boot import still reads, as it tells them whenever they change.
    Reading(Vec<(StickId, Text)>),
    /// The stick's space, for the sheet that asked (`ticket`).
    Space {
        /// The ticket of the sheet that asked.
        ticket: u32,
        /// The stick's space, or why it is not known.
        room: Result<Room, Failure>,
    },
    /// A file's delete, answered; `ticket` is the sheet's that asked.
    Wiped {
        /// The ticket of the sheet that asked.
        ticket: u32,
        /// The stick the file was on.
        stick: StickId,
        /// The file's name.
        name: Text,
        /// What the delete did, or why it failed.
        done: Result<Wiped, Failure>,
    },
    /// The partition was made empty, for the zeroing that asked (`ticket`).
    Emptied {
        /// The ticket of the zeroing that asked.
        ticket: u32,
        /// Whether the partition was emptied.
        done: Result<(), Failure>,
    },
    /// A step of zeroing, answered, for the zeroing that asked (`ticket`).
    Step {
        /// The ticket of the zeroing that asked.
        ticket: u32,
        /// What the step did, or why it failed.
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
        /// The stick the file was on.
        stick: StickId,
        /// The stick's label when the delete was asked: with the serial, what the backup flow
        /// knows its copies by once the stick is gone.
        label: Text,
        /// The stick's volume serial when the delete was asked, if it has one.
        serial: Option<u32>,
        /// The file's name.
        name: Text,
        /// Whether its bytes were overwritten first.
        zeroed: bool,
    },
    /// The whole partition of `stick` was emptied, or may have been: the backup flow forgets the
    /// copies it wrote there, known by the label and the volume serial once the stick is gone.
    Emptied {
        /// The stick that was emptied.
        stick: StickId,
        /// The partition's label.
        label: Text,
        /// The volume serial, if it has one.
        serial: Option<u32>,
    },
    /// A line for the visit's log; `true` when it went well.
    Log(Said, bool),
}

/// What the feature tells in the visit's log.
#[derive(faraday_kernel::Public, PartialEq, Eq)]
pub enum Said {
    /// A file was deleted, by name.
    Deleted(Text),
    /// A file's name was removed and its bytes were not overwritten.
    NameOnly(Text),
    /// A file was not deleted, by name and why.
    NotDeleted(Text, Kind),
    /// The free space of the named stick was zeroed.
    FreeZeroed(Text),
    /// The named stick's partition was zeroed.
    PartitionZeroed(Text),
    /// The named stick's partition was overwritten in this many passes.
    PartitionPasses(Text, u8),
    /// Zeroing stopped after this many steps.
    Stopped(u32),
    /// Zeroing stopped after this many steps, and why.
    StoppedBy(u32, Why),
}

/// Why zeroing stopped.
#[derive(faraday_kernel::Public, PartialEq, Eq)]
pub enum Why {
    /// The stick went; the medium's noun names what was pulled.
    Pulled(Pulled),
    /// The zeroing failed for this reason.
    Failed(Kind),
}

/// The medium that was pulled: one variant for each `Medium`.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum Pulled {
    /// A USB stick.
    Stick,
    /// The SD card was pulled.
    SdCard,
    /// The desktop's own folder.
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
    /// This product does not carry it.
    Unsupported,
    /// Carried, but nothing here now.
    Unavailable,
    /// The target is busy.
    Busy,
    /// The disk process or a helper did not answer in time.
    Silent,
    /// The stick, the file or the device went.
    Gone,
    /// The value is larger than the target holds.
    TooLarge,
    /// The target has no room left.
    NoRoom,
    /// The target is read-only.
    ReadOnly,
    /// The target is not a FAT file system.
    NotFat,
    /// An answer from the disk process could not be read.
    Malformed,
    /// The clipboard held nothing usable.
    Empty,
    /// The person declined an elevation or a prompt.
    Declined,
    /// The adapter gave the wrong answer for the ask.
    Adapter,
    /// A failed write's temporary file, by name, could not be removed.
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
